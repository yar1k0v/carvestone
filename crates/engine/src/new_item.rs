//! `stone new`: build the file text, then allocate the number and create the file under one lock.

use carvestone_core::{DocKind, IdScheme, ItemId, ItemType, NumberedKind, STORE_FORMAT, sections, set_section};
use carvestone_store::store::item_from_document;
use carvestone_store::{Config, Document, FrontmatterError, StoreError};

use crate::create::{NewItem, Written, now, stamp_by, stamp_value};
use crate::fields::{SetCtx, SetValue, add_links, apply_set, apply_value};
use crate::index_file;
use crate::repo::{EngineError, Repo};
use crate::resolve::Snapshot;

const TYPE_NAMES: &str =
    "document, doc, plan, task, milestone, decision, reference, system, container, component, attribute, template";

/// How a new item is written: its `type:` line and, for a document, its kind.
struct Shape {
    ty: ItemType,
    /// The `type:` value: the type name, or the kind for a document in a store older than format 3.
    type_name: &'static str,
    /// The kind a document carries; `None` for other types.
    kind: Option<DocKind>,
    /// The `kind:` value to write; `None` where the `type:` line already says it.
    kind_line: Option<String>,
}

/// The shape of a new item of `label` (a type name, or doc, plan or reference). A document gets
/// `type: document` and its `kind` in a format-3 store and the old `type: <kind>` in an older one,
/// so `stone new` never raises a store's format by itself; `stone migrate` does.
fn shape_of(config: &Config, req: &NewItem) -> Result<Shape, EngineError> {
    let (ty, label_kind) = ItemType::from_label(&req.type_name)
        .ok_or_else(|| EngineError::Invalid(format!("unknown type `{}`; one of {TYPE_NAMES}", req.type_name)))?;
    if ty != ItemType::Document {
        return Ok(Shape {
            ty,
            type_name: ty.as_str(),
            kind: None,
            kind_line: None,
        });
    }
    let set_kind = req.set.iter().rev().find_map(|(key, value)| match value {
        SetValue::Text(text) if key == "kind" => Some(text.trim().to_string()),
        _ => None,
    });
    let kind_text = set_kind.unwrap_or_else(|| label_kind.unwrap_or(DocKind::Doc).as_str().to_string());
    let kind = DocKind::of(Some(&kind_text));
    if config.format >= STORE_FORMAT {
        return Ok(Shape {
            ty,
            type_name: ty.as_str(),
            kind: Some(kind),
            kind_line: Some(kind_text),
        });
    }
    if DocKind::from_name(&kind_text).is_none() {
        return Err(EngineError::Invalid(format!(
            "kind `{kind_text}` needs store format {STORE_FORMAT}, and this store is format {}; run `stone migrate` first",
            config.format
        )));
    }
    Ok(Shape {
        ty,
        type_name: kind.as_str(),
        kind: Some(kind),
        kind_line: None,
    })
}

/// Where the new file goes: a slug id is known now, a numbered id only under the lock.
enum Target {
    Slug(ItemId),
    Numbered(NumberedKind),
}

fn numbered_kind(ty: ItemType) -> Option<NumberedKind> {
    match ty {
        ItemType::Task => Some(NumberedKind::Task),
        ItemType::Milestone => Some(NumberedKind::Milestone),
        ItemType::Decision => Some(NumberedKind::Decision),
        _ => None,
    }
}

/// Section headings a new item of this type starts with.
fn template(ty: ItemType) -> &'static [&'static str] {
    match ty {
        ItemType::Task => &["Description", "Acceptance criteria"],
        ItemType::Decision => &["Context", "Decision", "Consequences"],
        ItemType::System | ItemType::Container | ItemType::Component => &["Responsibilities", "Interfaces", "Gotchas"],
        _ => &[],
    }
}

/// Names the front matter fields of a source file that the new item does not keep.
fn left_out_warning(req: &NewItem) -> Option<String> {
    if req.left_out.is_empty() {
        return None;
    }
    Some(format!(
        "left out front matter fields: {}; a file keeps only title, description, tags, links and stale_after, so set the others with --set",
        req.left_out.join(", ")
    ))
}

/// File-name slug of a title: lowercase ASCII letters and digits, any other character separates words.
pub(crate) fn ascii_slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

fn slug_of(ty: ItemType, req: &NewItem) -> Result<String, EngineError> {
    let Some(slug) = &req.slug else {
        let slug = ascii_slug(&req.title);
        if slug.is_empty() {
            return Err(EngineError::Invalid(
                "the title has no ASCII letters or digits; pass --slug".into(),
            ));
        }
        return Ok(slug);
    };
    let segments: Vec<&str> = slug.split('/').collect();
    let valid = (segments.len() == 1 || ty.folder() == "arch")
        && segments.iter().all(|s| {
            !s.is_empty()
                && *s != "."
                && *s != ".."
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        });
    if valid {
        Ok(slug.clone())
    } else {
        Err(EngineError::Invalid(format!(
            "slug `{slug}` is not valid: use ASCII letters, digits, `.`, `_` and `-` (and `/` for arch items)"
        )))
    }
}

/// What a document takes from the template it is made from.
struct FromTemplate {
    /// The template's name, its slug: the document's `template` field.
    name: String,
    /// The template's body: the sections the document starts with.
    body: String,
    /// The template's default `attributes`, each `name=value`.
    attributes: Vec<String>,
}

/// The template a new item names in `template` (from `--template`), matched by slug or title
/// ignoring case; `None` when it names none. Only a document is made from a template.
fn template_of(snapshot: &Snapshot, ty: ItemType, req: &NewItem) -> Result<Option<FromTemplate>, EngineError> {
    let Some(wanted) = req.set.iter().rev().find_map(|(key, value)| match value {
        SetValue::Text(text) if key == "template" => Some(text.trim().to_string()),
        _ => None,
    }) else {
        return Ok(None);
    };
    if ty != ItemType::Document {
        return Err(EngineError::Invalid(format!(
            "only a document is made from a template; a {} starts from its own sections",
            ty.as_str()
        )));
    }
    let templates: Vec<(&str, &carvestone_core::Item)> = snapshot
        .entries
        .iter()
        .filter_map(|entry| {
            let item = entry.item.as_ref()?;
            (item.item_type() == Some(ItemType::Template))
                .then(|| (entry.id.as_str().rsplit('/').next().unwrap_or_default(), item))
        })
        .collect();
    let found = templates.iter().find(|(name, item)| {
        name.eq_ignore_ascii_case(&wanted)
            || item
                .fields
                .title
                .as_deref()
                .is_some_and(|title| title.trim().eq_ignore_ascii_case(&wanted))
    });
    let Some((name, item)) = found else {
        let known: Vec<&str> = templates.iter().map(|(name, _)| *name).collect();
        return Err(EngineError::Invalid(if known.is_empty() {
            format!("no template `{wanted}`; this store has none, make one with `stone new template`")
        } else {
            format!("no template `{wanted}`; use one of: {}", known.join(", "))
        }));
    };
    Ok(Some(FromTemplate {
        name: name.to_string(),
        body: item.body.clone(),
        attributes: item.fields.attributes.clone(),
    }))
}

fn build_text(
    snapshot: &Snapshot,
    config: &Config,
    shape: &Shape,
    req: &NewItem,
    by: &str,
    from: Option<&FromTemplate>,
) -> Result<String, EngineError> {
    let ty = shape.ty;
    let mut text = format!("---\ntype: {}\n---\n", shape.type_name);
    for heading in template(ty) {
        text.push_str(&format!("\n## {heading}\n"));
    }
    let mut doc = Document::parse(&text)?;
    if let Some(from) = from {
        doc.body = if from.body.starts_with('\n') || from.body.starts_with("\r\n") {
            from.body.clone()
        } else {
            format!("\n{}", from.body)
        };
    }
    if let Some(kind) = &shape.kind_line {
        doc.set("kind", serde_norway::Value::String(kind.clone()))?;
    }
    let ctx = SetCtx {
        snapshot,
        config,
        ty,
        kind: shape.kind,
    };
    apply_set(&ctx, &mut doc, "title", req.title.trim())?;
    // An attribute or a template has no workflow, so it gets no status.
    if !matches!(ty, ItemType::Attribute | ItemType::Template) {
        let status = if ty == ItemType::Task {
            "todo".to_string()
        } else {
            config
                .statuses_for(ty, shape.kind)
                .into_iter()
                .next()
                .ok_or_else(|| EngineError::Invalid(format!("no statuses are configured for a {}", ty.as_str())))?
        };
        apply_set(&ctx, &mut doc, "status", &status)?;
    }
    let created = now();
    apply_set(&ctx, &mut doc, "created", &created)?;
    doc.set("generated", stamp_value(by, &created))?;
    if let Some(from) = from {
        doc.set("template", serde_norway::Value::String(from.name.clone()))?;
        if !from.attributes.is_empty() {
            apply_value(&ctx, &mut doc, "attributes", &SetValue::List(from.attributes.clone()))?;
        }
    }
    // The `type:` line of an older store already names the kind.
    let kind_in_type = shape.kind.is_some() && shape.kind_line.is_none();
    // The template's own name is written above, as its slug.
    let skip = |key: &str| (kind_in_type && key == "kind") || (from.is_some() && key == "template");
    for (key, value) in req.set.iter().filter(|(key, _)| !skip(key)) {
        apply_value(&ctx, &mut doc, key, value)?;
    }
    add_links(&snapshot.scheme, &mut doc, &req.links)?;
    if let Some(body) = &req.body {
        doc.body = if body.starts_with('\n') || body.starts_with("\r\n") {
            body.clone()
        } else {
            format!("\n{body}")
        };
    }
    for (name, section) in &req.sections {
        doc.body = set_section(&doc.body, name, section);
        if !doc.body.starts_with('\n') {
            doc.body.insert(0, '\n');
        }
    }
    Ok(doc.to_text())
}

impl NewItem {
    /// A request built from a whole markdown file: the title is the front matter `title`, else
    /// the first `# ` heading, else `stem`; `description`, `tags` and `links` come along (links as
    /// written); `stale_after` comes along too; the body is kept as written. A front matter field
    /// whose value does not reach the request (another key, or a value of the wrong shape) is
    /// named in `left_out`; `type` never is, because the command names the type. With no usable
    /// ASCII title the slug falls back to `stem`.
    pub fn from_markdown(type_name: &str, text: &str, stem: &str) -> Result<NewItem, EngineError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (front, body) = match Document::parse(text) {
            Ok(doc) => {
                let body = doc.body.clone();
                (Some(doc), body)
            }
            Err(FrontmatterError::Missing) => (None, text.to_string()),
            Err(e) => return Err(e.into()),
        };
        let field = |key: &str| {
            front
                .as_ref()
                .and_then(|d| d.get_str(key))
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        // The body's own scanner knows which `#` lines sit inside a code fence.
        let heading = sections(&body, 1)
            .into_iter()
            .find(|s| s.level == 1 && !s.title.is_empty())
            .map(|s| s.title);
        let own_title = field("title");
        let description = field("description");
        let stale_after = field("stale_after");
        let tags = front.as_ref().and_then(|d| d.get_list("tags"));
        let links = front.as_ref().and_then(|d| d.get_list("links"));
        let left_out = front
            .as_ref()
            .map(|d| {
                d.fields()
                    .keys()
                    .filter_map(|key| {
                        let name = match key.as_str() {
                            Some("type") => return None,
                            Some("title") if own_title.is_some() => return None,
                            Some("description") if description.is_some() => return None,
                            Some("stale_after") if stale_after.is_some() => return None,
                            Some("tags") if tags.is_some() => return None,
                            Some("links") if links.is_some() => return None,
                            Some(name) => name.to_string(),
                            // A key that is not text is named as the file wrote it.
                            None => serde_norway::to_string(key)
                                .map(|yaml| yaml.trim().to_string())
                                .unwrap_or_else(|_| "a key that is not text".to_string()),
                        };
                        Some(name)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let title = own_title.or(heading).unwrap_or_else(|| stem.trim().to_string());
        let mut set = Vec::new();
        if let Some(description) = description {
            set.push(("description".to_string(), SetValue::Text(description)));
        }
        if let Some(stale_after) = stale_after {
            set.push(("stale_after".to_string(), SetValue::Text(stale_after)));
        }
        let tags = tags.unwrap_or_default();
        if !tags.is_empty() {
            set.push(("tags".to_string(), SetValue::List(tags)));
        }
        let slug = ascii_slug(&title)
            .is_empty()
            .then(|| ascii_slug(stem))
            .filter(|s| !s.is_empty());
        Ok(NewItem {
            type_name: type_name.to_string(),
            title,
            slug,
            set,
            sections: Vec::new(),
            body: Some(body),
            links: links.unwrap_or_default(),
            left_out,
        })
    }
}

/// The id and path a numbered item would get, with `<next>` where the number goes: a dry run must not take the lock the number needs.
fn next_label(scheme: &IdScheme, kind: NumberedKind) -> (String, String) {
    let sample = scheme.numbered_id(kind, 1);
    let with_next = |s: &str| {
        s.strip_suffix('1')
            .map(|stem| format!("{stem}<next>"))
            .unwrap_or_else(|| s.to_string())
    };
    let short = scheme.short(&sample).unwrap_or_else(|| sample.to_string());
    (with_next(&short), format!("stone/{}.md", with_next(sample.as_str())))
}

impl Repo {
    pub fn create(&self, req: &NewItem, dry_run: bool) -> Result<Written, EngineError> {
        let shape = shape_of(&self.store.config, req)?;
        let ty = shape.ty;
        if ty == ItemType::Memory {
            return Err(EngineError::Invalid(
                "memories are written by stone remember, not stone new".into(),
            ));
        }
        // An older stone cannot read an attribute or a template item, so it needs a migrated store.
        if matches!(ty, ItemType::Attribute | ItemType::Template) && self.store.config.format < STORE_FORMAT {
            return Err(EngineError::Invalid(format!(
                "a {} needs store format {STORE_FORMAT}, and this store is format {}; run `stone migrate` first",
                ty.as_str(),
                self.store.config.format
            )));
        }
        if req.title.trim().is_empty() {
            return Err(EngineError::Invalid("a title is required; pass --title".into()));
        }
        if req.body.is_some() && !template(ty).is_empty() {
            return Err(EngineError::Invalid(format!(
                "a whole file can only become a doc, plan or reference; a {} starts from its own sections",
                ty.as_str()
            )));
        }
        let target = match numbered_kind(ty) {
            Some(kind) => {
                if req.slug.is_some() {
                    return Err(EngineError::Invalid(
                        "--slug is for docs, plans, refs and arch items; numbered items get the next number".into(),
                    ));
                }
                Target::Numbered(kind)
            }
            None => {
                let folder = shape.kind.map_or(ty.folder(), DocKind::folder);
                Target::Slug(ItemId::from_path(&format!("{folder}/{}", slug_of(ty, req)?)))
            }
        };
        let by = stamp_by(self)?;
        // Read before the lock and used only to validate relations: it never decides an id or the text of the file.
        let snapshot = self.snapshot()?;
        let from = template_of(&snapshot, ty, req)?;
        let text = build_text(&snapshot, &self.store.config, &shape, req, &by, from.as_ref())?;
        let scheme = self.store.config.scheme();

        if dry_run {
            let (id, path) = match &target {
                Target::Slug(id) => {
                    if snapshot
                        .entries
                        .iter()
                        .any(|e| e.id.as_str().eq_ignore_ascii_case(id.as_str()))
                    {
                        return Err(StoreError::Exists(id.to_string()).into());
                    }
                    (id.to_string(), format!("stone/{id}.md"))
                }
                Target::Numbered(kind) => next_label(&scheme, *kind),
            };
            return Ok(Written {
                id,
                path,
                changed: true,
                text,
                warnings: left_out_warning(req).into_iter().collect(),
            });
        }

        // One lock for the whole allocate-then-create: a second writer waits here and then sees this file.
        let lock = self.store.lock()?;
        let (id, mut warnings): (ItemId, Vec<String>) = match &target {
            Target::Slug(id) => {
                // The same whole-id, any-case check as the dry run: the store only compares the last path segment.
                if self
                    .snapshot()?
                    .entries
                    .iter()
                    .any(|e| e.id.as_str().eq_ignore_ascii_case(id.as_str()))
                {
                    return Err(StoreError::Exists(id.to_string()).into());
                }
                (id.clone(), Vec::new())
            }
            Target::Numbered(kind) => {
                let allocation = self.store.next_number(&lock, *kind)?;
                (
                    scheme.numbered_id(*kind, allocation.number),
                    allocation.warning.into_iter().collect(),
                )
            }
        };
        self.store.create(&lock, &id, &text)?;
        if let Ok(doc) = Document::parse(&text) {
            let item = item_from_document(id.clone(), &doc);
            self.sync_index(&lock, |index| index_file::put(index, &scheme, &id, &item))?;
        }
        drop(lock);
        warnings.extend(left_out_warning(req));
        Ok(Written {
            id: scheme.short(&id).unwrap_or_else(|| id.to_string()),
            path: format!("stone/{id}.md"),
            changed: true,
            text,
            warnings,
        })
    }
}
