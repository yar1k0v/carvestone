//! Markdown front matter, [[links]], headings, and values printed the way the Python prototype
//! printed them (the text of context, find and check is read by agents).

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

/// One front matter value: a scalar or a list.
#[derive(Debug, Clone)]
pub enum Fm {
    Str(String),
    List(Vec<String>),
}

pub type Front = HashMap<String, Fm>;

static MENTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)").expect("regex"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^(#{1,3}) +(.+)$").expect("regex"));
static TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^# +(.+)$").expect("regex"));
static NOT_ANCHOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9а-яё]+").expect("regex"));
static NOT_SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("regex"));

const QUOTES: [char; 2] = ['\'', '"'];

/// Text as Python reads it in text mode: \r\n and a lone \r both become \n.
pub fn normalise(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text.into_owned()
    }
}

/// The first n characters.
pub fn cut(text: &str, n: usize) -> &str {
    text.char_indices().nth(n).map_or(text, |(i, _)| &text[..i])
}

/// Splits a document into its front matter and its body. No front matter: everything is body.
pub fn front(text: &str) -> (Front, &str) {
    let mut d = Front::new();
    let Some(rest) = text.strip_prefix("---\n") else {
        return (d, text);
    };
    let Some(end) = rest.find("\n---") else {
        return (d, text);
    };
    let body = &rest[end + 4..];
    let body = body.strip_prefix('\n').unwrap_or(body);
    let lines: Vec<&str> = rest[..end].split('\n').collect();
    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        while j < lines.len() && (lines[j].starts_with([' ', '\t']) || lines[j].starts_with("- ")) {
            j += 1;
        }
        if let Some((key, value)) = key_line(lines[i]) {
            let v = value.trim();
            let parsed = if v.starts_with('[') && !v.starts_with("[[") {
                Fm::List(
                    v.trim_matches(['[', ']'])
                        .split(',')
                        .filter(|x| !x.trim().is_empty())
                        .map(unquote)
                        .collect(),
                )
            } else if !v.is_empty() {
                Fm::Str(v.trim_matches(QUOTES).to_string())
            } else {
                Fm::List(lines[i + 1..j].iter().filter_map(|l| list_item(l)).collect())
            };
            d.insert(key.to_string(), parsed);
        }
        i = j;
    }
    (d, body)
}

fn key_line(line: &str) -> Option<(&str, &str)> {
    let end = line.find(|c: char| !(c.is_ascii_alphabetic() || c == '_'))?;
    (end > 0 && line[end..].starts_with(':')).then(|| (&line[..end], &line[end + 1..]))
}

fn unquote(x: &str) -> String {
    x.trim().trim_matches(QUOTES).to_string()
}

fn list_item(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix('-')?;
    rest.starts_with(char::is_whitespace).then(|| unquote(rest))
}

/// A front matter value as text. A list prints as Python prints a list, as the prototype stored it.
pub fn fm_str(d: &Front, key: &str) -> String {
    match d.get(key) {
        None => String::new(),
        Some(Fm::Str(s)) => s.clone(),
        Some(Fm::List(l)) => format!("[{}]", l.iter().map(|s| py_quote(s)).collect::<Vec<_>>().join(", ")),
    }
}

/// The first of the keys that holds a value.
pub fn fm_first(d: &Front, keys: &[&str]) -> String {
    let key = keys.iter().find(|k| !fm_list(d, k).is_empty()).or(keys.last());
    key.map(|k| fm_str(d, k)).unwrap_or_default()
}

pub fn fm_list(d: &Front, key: &str) -> Vec<String> {
    match d.get(key) {
        Some(Fm::Str(s)) if !s.is_empty() => vec![s.clone()],
        Some(Fm::List(l)) => l.clone(),
        _ => Vec::new(),
    }
}

/// The note a front matter value links to: "[[delivery/tasks/SHOP-1|label]]" gives delivery/tasks/SHOP-1.
pub fn link_target(value: &str) -> Option<String> {
    let m = MENTION
        .captures(value)
        .filter(|c| c.get(0).is_some_and(|m| m.start() == 0))?;
    let target = m[1].trim();
    (!target.is_empty()).then(|| target.to_string())
}

/// Every distinct [[link]] target in a text, as written. A link inside a code span or a fenced block is
/// an example, not a link, and is left out.
pub fn mentions(body: &str) -> Vec<&str> {
    let mut seen = Vec::new();
    for (_, piece) in pieces(body).into_iter().filter(|(code, _)| !code) {
        for c in MENTION.captures_iter(piece) {
            let raw = c.get(1).map_or("", |m| m.as_str());
            if !seen.contains(&raw) {
                seen.push(raw);
            }
        }
    }
    seen
}

/// A markdown text cut into code (true: a line of a fenced block, an inline code span) and the rest.
/// The pieces, joined, are the text.
pub fn pieces(body: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut fence: Option<char> = None;
    for line in body.split_inclusive('\n') {
        let start = line.trim_start();
        let mark = start.chars().next().filter(|c| {
            let three: String = std::iter::repeat_n(*c, 3).collect();
            matches!(c, '`' | '~') && start.starts_with(&three)
        });
        if let Some(mark) = mark {
            // A fence closes only with the character that opened it.
            match fence {
                None => fence = Some(mark),
                Some(open) if open == mark => fence = None,
                Some(_) => {}
            }
            out.push((true, line));
        } else if fence.is_some() {
            out.push((true, line));
        } else {
            let mut at = 0;
            for (from, to) in code_spans(line) {
                out.push((false, &line[at..from]));
                out.push((true, &line[from..to]));
                at = to;
            }
            out.push((false, &line[at..]));
        }
    }
    out
}

/// The inline code spans of one line, as byte ranges: a run of backticks, some text, the same run again.
fn code_spans(line: &str) -> Vec<(usize, usize)> {
    let bytes = line.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < bytes.len() {
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let run = bytes[i..].iter().take_while(|b| **b == b'`').count();
        // The longest opening run that has a closing run of the same length wins.
        let end = (1..=run).rev().find_map(|k| {
            let rest = &line[i + k..];
            rest.find(&line[i..i + k])
                .filter(|off| *off > 0)
                .map(|off| i + k + off + k)
        });
        match end {
            Some(end) => {
                out.push((i, end));
                i = end;
            }
            None => i += 1,
        }
    }
    out
}

/// The first level-one heading of a document.
pub fn first_title(text: &str) -> Option<String> {
    TITLE.captures(text).map(|c| c[1].trim().to_string())
}

/// One heading of level 1 to 3 with the text under it. Level 0 is the text before the first heading.
pub struct Heading {
    pub anchor: String,
    pub heading: String,
    pub level: i64,
    pub text: String,
}

pub fn headings(body: &str) -> Vec<Heading> {
    let mut out = Vec::new();
    let marks: Vec<_> = HEADING.captures_iter(body).collect();
    let first = marks.first().and_then(|c| c.get(0)).map_or(body.len(), |m| m.start());
    let pre = body[..first].trim();
    if !pre.is_empty() {
        out.push(Heading {
            anchor: String::new(),
            heading: "(top)".into(),
            level: 0,
            text: cut(pre, 8000).to_string(),
        });
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (k, c) in marks.iter().enumerate() {
        let heading = c[2].trim();
        let mut anchor = NOT_ANCHOR
            .replace_all(&heading.to_lowercase(), "-")
            .trim_matches('-')
            .to_string();
        if anchor.is_empty() {
            anchor = "section".into();
        }
        let n = seen.entry(anchor.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            anchor = format!("{anchor}-{n}");
        }
        let start = c.get(0).map_or(0, |m| m.end());
        let end = marks
            .get(k + 1)
            .and_then(|c| c.get(0))
            .map_or(body.len(), |m| m.start());
        let text = body[start..end].trim();
        if !text.is_empty() {
            out.push(Heading {
                anchor,
                heading: heading.to_string(),
                level: c[1].len() as i64,
                text: cut(text, 8000).to_string(),
            });
        }
    }
    out
}

/// A file name part made of a title: lower case letters and digits joined by dashes.
pub fn slug(title: &str) -> String {
    let s = NOT_SLUG
        .replace_all(&title.to_lowercase(), "-")
        .trim_matches('-')
        .to_string();
    let s = cut(&s, 60);
    if s.is_empty() { "memory".into() } else { s.to_string() }
}

/// Shell-style match where * and ? also match a slash, as Python's fnmatchcase does.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let mut re = String::from("(?s)^");
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' => re.push_str(".*"),
            '?' => re.push('.'),
            '[' => match chars[i + 1..].iter().skip(1).position(|c| *c == ']') {
                Some(off) => {
                    let inner: String = chars[i + 1..i + 2 + off].iter().collect();
                    let (neg, set) = inner.strip_prefix('!').map_or((false, inner.as_str()), |s| (true, s));
                    re.push('[');
                    if neg {
                        re.push('^');
                    }
                    re.push_str(&set.replace('\\', r"\\").replace('[', r"\[").replace('^', r"\^"));
                    re.push(']');
                    i += 2 + off;
                }
                None => re.push_str(r"\["),
            },
            c => re.push_str(&regex::escape(c.encode_utf8(&mut [0; 4]))),
        }
        i += 1;
    }
    re.push('$');
    Regex::new(&re).is_ok_and(|r| r.is_match(text))
}

/// A string as Python's repr prints it.
pub fn py_quote(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// A number as Python prints a float: 12.0, not 12.
pub fn py_float(f: f64) -> String {
    let s = f.to_string();
    if f.is_finite() && !s.contains(['.', 'e']) {
        format!("{s}.0")
    } else {
        s
    }
}

/// A JSON value as Python's repr prints the loaded value.
pub fn py_json(v: &serde_json::Value) -> String {
    use serde_json::Value as J;
    match v {
        J::Null => "None".into(),
        J::Bool(b) => {
            if *b {
                "True".into()
            } else {
                "False".into()
            }
        }
        J::Number(n) => n
            .as_i64()
            .map_or_else(|| py_float(n.as_f64().unwrap_or(0.0)), |i| i.to_string()),
        J::String(s) => py_quote(s),
        J::Array(a) => format!("[{}]", a.iter().map(py_json).collect::<Vec<_>>().join(", ")),
        J::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{}: {}", py_quote(k), py_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The extension of a file name with its dot, as Python's splitext gives it: ".gitignore" has none.
pub fn extension(name: &str) -> &str {
    let lead = name.len() - name.trim_start_matches('.').len();
    name[lead..].rfind('.').map_or("", |i| &name[lead + i..])
}

/// JSON indented by one space, the form the prototype wrote map.json and last-sync.json in.
pub fn json_text(value: &impl serde::Serialize) -> anyhow::Result<String> {
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "));
    value.serialize(&mut ser)?;
    Ok(String::from_utf8(out)?)
}
