use crate::model::Workflow;
use anyhow::{Result, ensure};
use chrono::Local;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Event {
    pub kind: String,
    pub node: Option<String>,
    pub message: String,
    #[serde(default)]
    pub data: Value,
}

impl Event {
    pub fn new(kind: &str, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            node: None,
            message: message.into(),
            data: Value::Null,
        }
    }

    pub fn status(&self) -> Option<&str> {
        match self.kind.as_str() {
            "approval_required" => Some("waiting"),
            "completed" => Some("completed"),
            "failed" => Some("failed"),
            "cancelled" => Some("cancelled"),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Run {
    pub id: String,
    pub snapshot: Workflow,
    pub question: String,
    pub workspace: PathBuf,
    pub status: String,
    pub created: String,
    pub events: Vec<Event>,
}

pub struct Store {
    conn: Connection,
    pub dir: PathBuf,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let conn = Connection::open(dir.join("builder.sqlite3"))?;
        conn.busy_timeout(Duration::from_secs(4))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS workflows (
                id TEXT PRIMARY KEY, revision INTEGER NOT NULL, spec TEXT NOT NULL, updated TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS runs (
                id TEXT PRIMARY KEY, workflow_id TEXT NOT NULL, spec TEXT NOT NULL, question TEXT NOT NULL,
                workspace TEXT NOT NULL, status TEXT NOT NULL, created TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS run_events (
                id INTEGER PRIMARY KEY, run_id TEXT NOT NULL REFERENCES runs(id), event TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS run_events_run_id ON run_events(run_id, id);",
        )?;
        Ok(Self {
            conn,
            dir: dir.to_path_buf(),
        })
    }

    pub fn workflows(&self) -> Result<Vec<Workflow>> {
        let mut query = self
            .conn
            .prepare("SELECT spec FROM workflows ORDER BY updated DESC, id")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|r| {
            let spec: Workflow = serde_json::from_str(&r?)?;
            spec.validate_structure()?;
            Ok(spec)
        })
        .collect()
    }

    pub fn save(&self, flow: &mut Workflow) -> Result<()> {
        flow.validate_structure()?;
        let previous = flow.revision;
        let mut snapshot = flow.clone();
        snapshot.revision = previous
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("Workflow revision limit reached."))?;
        let encoded = serde_json::to_string(&snapshot)?;
        let now = Local::now().to_rfc3339();
        let count = if previous == 0 {
            self.conn.execute(
                "INSERT INTO workflows(id,revision,spec,updated) VALUES(?1,?2,?3,?4)",
                params![snapshot.id, snapshot.revision, encoded, now],
            )?
        } else {
            self.conn.execute(
                "UPDATE workflows SET revision=?2,spec=?3,updated=?4 WHERE id=?1 AND revision=?5",
                params![snapshot.id, snapshot.revision, encoded, now, previous],
            )?
        };
        ensure!(
            count == 1,
            "Another window updated this workflow. Reopen it before editing."
        );
        flow.revision = snapshot.revision;
        Ok(())
    }

    pub fn create_run(
        &self,
        snapshot: &Workflow,
        question: String,
        workspace: PathBuf,
    ) -> Result<Run> {
        snapshot.validate_run()?;
        let id = Uuid::new_v4().to_string();
        let created = Local::now().format("%b %d · %H:%M:%S").to_string();
        self.conn.execute(
            "INSERT INTO runs VALUES(?1,?2,?3,?4,?5,'running',?6)",
            params![
                id,
                snapshot.id,
                serde_json::to_string(snapshot)?,
                question,
                workspace.to_string_lossy(),
                created
            ],
        )?;
        Ok(Run {
            id,
            snapshot: snapshot.clone(),
            question,
            workspace,
            status: "running".into(),
            created,
            events: Vec::new(),
        })
    }

    pub fn resume(&self, id: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE runs SET status='running' WHERE id=?1 AND status='waiting'",
            [id],
        )?;
        ensure!(changed == 1, "This run is no longer waiting for approval.");
        Ok(())
    }

    pub fn append(&mut self, id: &str, event: &Event) -> Result<()> {
        let transaction = self.conn.transaction()?;
        transaction.execute(
            "INSERT INTO run_events(run_id,event) VALUES(?1,?2)",
            params![id, serde_json::to_string(event)?],
        )?;
        if let Some(status) = event.status() {
            transaction.execute("UPDATE runs SET status=?2 WHERE id=?1", params![id, status])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn runs(&self, flow: &str) -> Result<Vec<Run>> {
        let mut q=self.conn.prepare("SELECT id,spec,question,workspace,status,created FROM runs WHERE workflow_id=?1 ORDER BY rowid DESC LIMIT 50")?;
        let rows = q.query_map([flow], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get(2)?,
                r.get::<_, String>(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?;
        rows.map(|row| {
            let (id, spec, question, workspace, status, created) = row?;
            let mut q = self
                .conn
                .prepare("SELECT event FROM run_events WHERE run_id=?1 ORDER BY id")?;
            let events = q
                .query_map([&id], |r| r.get::<_, String>(0))?
                .map(|row| Ok(serde_json::from_str(&row?)?))
                .collect::<Result<Vec<Event>>>()?;
            Ok(Run {
                id,
                snapshot: serde_json::from_str(&spec)?,
                question,
                workspace: workspace.into(),
                status,
                created,
                events,
            })
        })
        .collect()
    }

    pub fn recover_interrupted(&mut self) -> Result<()> {
        let ids = {
            let mut q = self
                .conn
                .prepare("SELECT id FROM runs WHERE status='running'")?;
            q.query_map([], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        for id in ids {
            self.append(
                &id,
                &Event::new("failed", "The app closed before the run finished."),
            )?;
        }
        Ok(())
    }
}
