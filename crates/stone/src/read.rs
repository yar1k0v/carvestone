//! context, find and check: read the graph and print text for an agent.
//! The statements and the printed lines are the prototype's (aconnect/.relate/kb.py), unchanged.

use anyhow::{Context, Result};

use crate::graph::{Graph, Row, s};
use crate::product::Product;
use crate::sync::fresh;
use crate::text;

fn block(
    g: &mut Graph,
    title: &str,
    statement: &str,
    param: (&str, &str),
    line: impl Fn(&Row) -> String,
) -> Result<()> {
    let rows = g.query(statement, [(param.0, s(param.1))])?;
    if !rows.is_empty() {
        say!("\n## {title}");
        for r in rows.iter() {
            say!("- {}", line(&r));
        }
    }
    Ok(())
}

/// Everything one task needs: documents, components, folders, commits and, unless brief, its text.
pub fn context(p: &Product, key: &str, brief: bool) -> Result<u8> {
    fresh(p)?;
    let g = &mut Graph::open(&p.graph)?;
    let k = ("k", key);
    let task = g.query(
        "MATCH (t:Task {key:$k}) RETURN t.title AS title, t.status AS status, t.tracker AS tracker, t.url AS url, t.path AS path, t.priority AS priority, t.assignee AS assignee",
        [("k", s(key))],
    )?;
    let Some(t) = task.iter().next() else {
        say!("no task with key {key}");
        return Ok(1);
    };
    say!("# {key}  {}", t.text("title"));
    let url = if t.has("url") {
        format!(" | {}", t.text("url"))
    } else {
        String::new()
    };
    say!(
        "status: {} | tracker: {} | file: {}{url}",
        t.text("status"),
        t.text("tracker"),
        t.text("path")
    );
    block(
        g,
        "Documents",
        "MATCH (t:Task {key:$k})-[r]-(d:Item) WHERE NOT d:Task AND NOT d:Arch AND NOT d:Memory AND type(r) <> 'MENTIONS' RETURN DISTINCT labels(d)[2] AS kind, d.path AS path, d.title AS title, d.status AS status, type(r) AS rel ORDER BY kind, path",
        k,
        |r| {
            format!(
                "{}: {}  ({}; {}) {}",
                r.text("kind"),
                r.text("title"),
                r.text("rel"),
                r.text("status"),
                r.text("path")
            )
        },
    )?;
    block(
        g,
        "Documents that mention it",
        "MATCH (t:Task {key:$k})-[:MENTIONS]-(d:File) WHERE NOT d:Task RETURN DISTINCT CASE WHEN d:Item THEN labels(d)[2] ELSE 'RepoDoc' END AS kind, d.path AS path, d.title AS title ORDER BY kind, path LIMIT 20",
        k,
        |r| format!("{}: {}  {}", r.text("kind"), r.text("title"), r.text("path")),
    )?;
    block(
        g,
        "Components and their folders",
        "MATCH (t:Task {key:$k})-[:ABOUT_COMPONENT|LINKS_TO]->(a:Arch) OPTIONAL MATCH (a)-[:COVERS]->(f:Folder) OPTIONAL MATCH (a)-[:ENTRY]->(e:File) RETURN a.title AS title, a.path AS path, collect(DISTINCT f.path) AS folders, collect(DISTINCT e.path) AS entry",
        k,
        |r| {
            let folders = Some(r.list("folders").join(", "))
                .filter(|f| !f.is_empty())
                .unwrap_or_else(|| "-".into());
            let entry = if r.has("entry") {
                format!(" | entry: {}", r.list("entry").join(", "))
            } else {
                String::new()
            };
            format!("{}  {} | folders: {folders}{entry}", r.text("title"), r.text("path"))
        },
    )?;
    let dependency = |r: &Row| format!("{} [{}] {}", r.text("key"), r.text("status"), r.text("title"));
    block(
        g,
        "Needs first",
        "MATCH (t:Task {key:$k})-[:DEPENDS_ON]->(d:Task) RETURN d.key AS key, d.title AS title, d.status AS status ORDER BY key",
        k,
        dependency,
    )?;
    block(
        g,
        "Needed by",
        "MATCH (t:Task {key:$k})<-[:DEPENDS_ON]-(d:Task) RETURN d.key AS key, d.title AS title, d.status AS status ORDER BY key",
        k,
        dependency,
    )?;
    block(
        g,
        "Tracked as / related tasks",
        "MATCH (t:Task {key:$k})-[r:TRACKED_AS|LINKS_TO|PART_OF]-(d:Task) RETURN DISTINCT d.key AS key, d.title AS title, d.status AS status, type(r) AS rel ORDER BY key",
        k,
        |r| {
            format!(
                "{} [{}] {} ({})",
                r.text("key"),
                r.text("status"),
                r.text("title"),
                r.text("rel")
            )
        },
    )?;
    block(
        g,
        "Commits that name this task or its Jira issue",
        "MATCH (t:Task {key:$k}) OPTIONAL MATCH (t)-[:TRACKED_AS]-(j:Task) WITH t, collect(j) AS js WITH [t] + js AS ts UNWIND ts AS x MATCH (x)<-[:REFS]-(c:Commit) WITH DISTINCT c RETURN c.repo AS repo, substring(c.sha,0,8) AS sha, toString(c.authored_at) AS at, c.subject AS subject, c.files_changed AS n ORDER BY c.authored_at DESC LIMIT 20",
        k,
        |r| {
            format!(
                "{} {} {} ({} files) {}",
                r.text("repo"),
                r.text("sha"),
                text::cut(&r.text("at"), 10),
                r.text("n"),
                r.text("subject")
            )
        },
    )?;
    block(
        g,
        "Files those commits changed (most often first)",
        "MATCH (t:Task {key:$k}) OPTIONAL MATCH (t)-[:TRACKED_AS]-(j:Task) WITH t, collect(j) AS js WITH [t] + js AS ts UNWIND ts AS x MATCH (x)<-[:REFS]-(c:Commit) WITH DISTINCT c MATCH (c)-[:TOUCHED]->(f:File) WHERE c.files_changed <= 60 RETURN f.path AS path, count(c) AS n, f.exists AS e ORDER BY n DESC, path LIMIT 25",
        k,
        |r| {
            format!(
                "{} ({}){}",
                r.text("path"),
                r.text("n"),
                if r.has("e") { "" } else { " [gone]" }
            )
        },
    )?;
    block(
        g,
        "Memories",
        "MATCH (m:Memory)-[:ABOUT|MENTIONS|LINKS_TO]-(t:Task {key:$k}) RETURN DISTINCT m.title AS title, m.path AS path ORDER BY path",
        k,
        |r| format!("{}  {}", r.text("title"), r.text("path")),
    )?;
    if !brief {
        // The task's own text, so one call is enough to start.
        let path = t.text("path");
        let file = format!("{}/{path}", p.root);
        let note = text::normalise(&std::fs::read(&file).with_context(|| format!("cannot read {file}"))?);
        let body = text::front(&note).1.trim();
        if !body.is_empty() {
            let shown = text::cut(body, 8000);
            let rest = if shown.len() < body.len() {
                format!("\n... (cut; the rest is in {path})")
            } else {
                String::new()
            };
            say!("\n## Text of the task\n{shown}{rest}");
        }
    }
    Ok(0)
}

/// Searches documents by section, then tasks, decisions, plans and memories, then commit messages.
pub fn find(p: &Product, words: &str) -> Result<u8> {
    fresh(p)?;
    let g = &mut Graph::open(&p.graph)?;
    // The words are a query in the syntax of the full-text index, where quotes and brackets have a meaning.
    search(g, words).map_err(|e| {
        let reason = e.root_cause();
        anyhow::anyhow!("cannot search for {words:?}: {reason}. Use plain words, or close every quote and bracket")
    })
}

fn search(g: &mut Graph, words: &str) -> Result<u8> {
    let q = ("q", words);
    block(
        g,
        "Documents (by section)",
        "CALL db.index.fulltext.queryNodes('section_text', $q) YIELD node, score MATCH (d:File)-[:HAS_SECTION]->(node) RETURN d.path AS path, d.title AS title, node.heading AS heading, round(score*100)/100 AS score ORDER BY score DESC LIMIT 10",
        q,
        |r| {
            format!(
                "{}  {} # {}  ({})",
                r.text("score"),
                r.text("path"),
                r.text("heading"),
                r.text("title")
            )
        },
    )?;
    block(
        g,
        "Tasks, decisions, memories",
        "CALL db.index.fulltext.queryNodes('item_text', $q) YIELD node, score WHERE node:Task OR node:Decision OR node:Memory OR node:Plan RETURN labels(node)[2] AS kind, node.path AS path, node.title AS title, node.status AS status, round(score*100)/100 AS score ORDER BY score DESC LIMIT 10",
        q,
        |r| {
            format!(
                "{}  {} [{}] {}  {}",
                r.text("score"),
                r.text("kind"),
                r.text("status"),
                r.text("title"),
                r.text("path")
            )
        },
    )?;
    block(
        g,
        "Commits",
        "CALL db.index.fulltext.queryNodes('commit_subject', $q) YIELD node, score RETURN node.repo AS repo, substring(node.sha,0,8) AS sha, node.subject AS subject, round(score*100)/100 AS score ORDER BY score DESC LIMIT 8",
        q,
        |r| {
            format!(
                "{}  {} {} {}",
                r.text("score"),
                r.text("repo"),
                r.text("sha"),
                r.text("subject")
            )
        },
    )?;
    Ok(0)
}

/// Broken or missing links between tasks, documents and commits.
pub fn check(p: &Product) -> Result<u8> {
    fresh(p)?;
    let unreadable = || format!("cannot read {}; run stone sync to write it again", p.report.display());
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&p.report).with_context(unreadable)?).with_context(unreadable)?;
    let g = &mut Graph::open(&p.graph)?;
    say!("# Link health");
    let (total, named) = (
        report["commits_total"].as_i64().unwrap_or(0),
        report["commits_naming_a_task"].as_i64().unwrap_or(0),
    );
    let percent = (100.0 * named as f64 / total.max(1) as f64).round_ties_even();
    say!("- commits that name a task: {named} of {total} ({percent}%)");
    let recent = g.query(
        "MATCH (c:Commit) WHERE c.authored_at >= datetime() - duration('P90D') OPTIONAL MATCH (c)-[:REFS]->(t:Task) WITH c.repo AS repo, c, count(t) AS n RETURN repo, count(c) AS commits, sum(CASE WHEN n>0 THEN 1 ELSE 0 END) AS named ORDER BY commits DESC",
        [],
    )?;
    for r in recent.iter() {
        say!(
            "  - last 90 days, {}: {} of {}",
            r.text("repo"),
            r.int("named"),
            r.int("commits")
        );
    }
    say!(
        "- tasks: {}; with at least one commit: {}",
        g.count("MATCH (t:Task) RETURN count(t) AS n")?,
        g.count("MATCH (t:Task) WHERE EXISTS { (t)<-[:REFS]-(:Commit) } RETURN count(t) AS n")?
    );
    say!(
        "- tasks marked done with no commit: {}",
        g.count("MATCH (t:Task) WHERE toLower(t.status) IN ['done','closed','resolved'] AND NOT EXISTS { (t)<-[:REFS]-(:Commit) } RETURN count(t) AS n")?
    );
    say!(
        "- tasks linked to no document, plan, decision or component: {}",
        g.count("MATCH (t:Task) WHERE NOT EXISTS { (t)-[]-(d:Item) WHERE NOT d:Task AND NOT d:Milestone } RETURN count(t) AS n")?
    );
    say!(
        "- documents (Doc) no task points at: {} of {}",
        g.count("MATCH (d:Doc) WHERE NOT EXISTS { (d)-[]-(:Task) } RETURN count(d) AS n")?,
        g.count("MATCH (d:Doc) RETURN count(d) AS n")?
    );
    say!(
        "- links to notes that do not exist: {} {}",
        report["dangling_links"],
        text::py_json(&report["dangling_top"])
    );
    say!(
        "- task keys in commit messages with no task: {}",
        text::py_json(&report["task_keys_in_commits_without_a_task"])
    );
    for warning in report["warnings"].as_array().into_iter().flatten() {
        say!("- warning: {}", warning.as_str().unwrap_or_default());
    }
    Ok(0)
}
