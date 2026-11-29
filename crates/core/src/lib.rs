//! carvestone-core: the domain model shared by every interface (CLI, MCP, HTTP).
//!
//! Nothing here touches the filesystem or the index; `carvestone-store` and
//! `carvestone-index` depend on this crate, never the other way round.

pub mod error;
pub mod id;
pub mod item;
pub mod paragraph;
pub mod section;

pub use error::{Error, Result};
pub use id::{DocKind, IdScheme, ItemId, ItemType, NumberedKind, Ref};
pub use item::{
    Actor, CONTAINER_KINDS, Fields, Item, LEVELS, LIST_KEYS, MEMORY_CATEGORIES, MEMORY_KINDS, SCALAR_KEYS,
    STORE_FORMAT, SYSTEM_KINDS, Stamp, Trust, format_of, trust,
};
pub use paragraph::{
    ParaAnchor, Paragraph, anchor_comment, new_anchor, para_anchors, paragraphs, set_anchor, strip_anchors,
};
pub use section::{
    C4Box, C4Rel, Checkbox, Diagram, Fact, Link, Section, USES_MAX_WORDS, UsesBullet, blocks, body_links, c4_parts,
    check_box, checkboxes, code_span_ranges, diagrams, doc_facts, eol, first_paragraph, lines, links, md_links,
    plain_text, remove_section, section_text, sections, set_section, slug, uses_bullets, wiki_links,
};
