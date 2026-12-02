//! The relate store, in process: build it, open it for reading, run a statement.
//! Values always travel as parameters. Labels and relationship types come from map.json and
//! are checked to be plain names before they are written into a statement.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use relate::{Connection, Database, DurabilityMode, OpenMode, OpenOptions, PreviewFeatures, Value};

use crate::product::is_name;
use crate::text;

/// Rows sent to the store in one statement.
const BATCH: usize = 10_000;

pub struct Graph {
    // The connection goes first: it must be dropped before the database.
    conn: Connection,
    db: Database,
}

/// One result row, read by column name.
pub struct Row<'a> {
    columns: &'a [String],
    values: &'a [Value],
}

pub struct Rows {
    columns: Vec<String>,
    rows: Vec<Vec<Value>>,
}

impl Rows {
    pub fn iter(&self) -> impl Iterator<Item = Row<'_>> {
        self.rows.iter().map(|values| Row {
            columns: &self.columns,
            values,
        })
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

impl Row<'_> {
    pub fn get(&self, column: &str) -> &Value {
        let i = self.columns.iter().position(|c| c == column);
        i.and_then(|i| self.values.get(i)).unwrap_or(&Value::Null)
    }
    /// The value as the prototype printed it: a missing value is None, 12.0 keeps its ".0".
    pub fn text(&self, column: &str) -> String {
        show(self.get(column))
    }
    /// False for a missing value, an empty text, an empty list, false and zero.
    pub fn has(&self, column: &str) -> bool {
        match self.get(column) {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(i) => *i != 0,
            Value::String(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            _ => true,
        }
    }
    pub fn int(&self, column: &str) -> i64 {
        self.get(column).as_int().unwrap_or(0)
    }
    pub fn list(&self, column: &str) -> Vec<String> {
        match self.get(column) {
            Value::List(l) => l.iter().map(show).collect(),
            _ => Vec::new(),
        }
    }
}

fn show(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => text::py_float(*f),
        Value::String(s) => s.to_string(),
        other => other.to_string(),
    }
}

pub fn s(v: &str) -> Value {
    Value::String(v.into())
}

/// A row for UNWIND. Empty texts and nulls are left out, so the property is not stored.
pub fn row<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let keep = |v: &Value| !matches!(v, Value::Null) && v.as_string() != Some("");
    Value::Map(Arc::new(
        pairs
            .into_iter()
            .filter(|(_, v)| keep(v))
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    ))
}

fn uri(path: &Path) -> Result<&str> {
    path.to_str()
        .with_context(|| format!("the graph path {} is not valid UTF-8", path.display()))
}

impl Graph {
    /// A new, empty store. Durable at the checkpoint that save() makes, not at every statement.
    pub fn create(path: &Path) -> Result<Self> {
        let options = OpenOptions {
            preview: PreviewFeatures::parse_named("stone", "ontology")?,
            durability_mode: Some(DurabilityMode::Snapshot),
            checkpoint_interval: Some(std::time::Duration::ZERO),
            ..OpenOptions::default()
        };
        Self::open_with(path, options)
    }

    /// An existing store, read only. Other readers can have it open at the same time.
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with(path, OpenOptions::with_mode(OpenMode::ReadOnly))
    }

    fn open_with(path: &Path, options: OpenOptions) -> Result<Self> {
        let db = Database::open_with(uri(path)?, options)
            .with_context(|| format!("cannot open the graph at {}", path.display()))?;
        Ok(Self {
            conn: db.connect()?,
            db,
        })
    }

    pub fn query<const N: usize>(&mut self, statement: &str, params: [(&str, Value); N]) -> Result<Rows> {
        let params: BTreeMap<String, Value> = params.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let r = self
            .conn
            .query_with_params(statement, params)
            .with_context(|| format!("statement failed: {statement}"))?;
        Ok(Rows {
            columns: r.header.columns,
            rows: r.rows,
        })
    }

    /// The single number a counting statement returns.
    pub fn count(&mut self, statement: &str) -> Result<i64> {
        Ok(self.query(statement, [])?.iter().next().map_or(0, |r| r.int("n")))
    }

    /// Runs "UNWIND $rows AS r ..." over the rows, in batches, as one transaction.
    fn unwind(&mut self, statement: &str, rows: Vec<Value>) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        self.conn.begin()?;
        let mut rows = rows.into_iter().peekable();
        while rows.peek().is_some() {
            let batch: Vec<Value> = rows.by_ref().take(BATCH).collect();
            self.query(statement, [("rows", Value::List(batch.into()))])?;
        }
        self.conn.commit()?;
        Ok(())
    }

    /// Creates one node per row with the given labels; the row is the node's properties.
    pub fn nodes(&mut self, labels: &[String], rows: Vec<Value>) -> Result<()> {
        self.unwind(
            &format!("UNWIND $rows AS r CREATE (n{}) SET n = r", label_list(labels)?),
            rows,
        )
    }

    /// Creates one commit per row. The date arrives as text and is stored as a date and time with its zone.
    pub fn commits(&mut self, rows: Vec<Value>) -> Result<()> {
        let statement = "UNWIND $rows AS r CREATE (n:Commit {sha: r.sha, repo: r.repo, subject: r.subject, body: r.body, \
                         authored_at: datetime(r.authored_at), files_changed: r.files_changed})";
        self.unwind(statement, rows)
    }

    /// Creates one relationship per row, from the node whose key is r.a to the node whose key is r.b.
    /// A row whose start or end does not exist creates nothing. props are copied from the row.
    pub fn links(
        &mut self,
        kind: &str,
        from: (&str, &str),
        to: (&str, &str),
        props: &[&str],
        rows: Vec<Value>,
    ) -> Result<()> {
        if !is_name(kind) {
            bail!("{kind:?} is not a plain relationship name");
        }
        let props = props
            .iter()
            .map(|p| format!("{p}: r.{p}"))
            .collect::<Vec<_>>()
            .join(", ");
        let props = if props.is_empty() {
            props
        } else {
            format!(" {{{props}}}")
        };
        let statement = format!(
            "UNWIND $rows AS r MATCH (a:{} {{{}: r.a}}) MATCH (b:{} {{{}: r.b}}) CREATE (a)-[:{kind}{props}]->(b)",
            from.0, from.1, to.0, to.1
        );
        self.unwind(&statement, rows)
    }

    pub fn set_ontology(&mut self, document: &str) -> Result<()> {
        self.query("CALL db.ontology.set($o)", [("o", s(document))]).map(|_| ())
    }

    /// Writes the snapshot and closes the store, so the folder can be moved.
    pub fn save(self) -> Result<()> {
        let Self { conn, db } = self;
        drop(conn);
        db.checkpoint()?;
        Ok(())
    }
}

fn label_list(labels: &[String]) -> Result<String> {
    if let Some(bad) = labels.iter().find(|l| !is_name(l)) {
        bail!("{bad:?} is not a plain label name");
    }
    Ok(labels.iter().map(|l| format!(":{l}")).collect())
}
