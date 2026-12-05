use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub const START_ID: &str = "start";
pub const DEFAULT_QUESTION: &str = "How do I disable retries for a workflow?";
pub const NODE_W: f32 = 216.0;
pub const NODE_H: f32 = 72.0;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Start,
    Triage,
    Agent,
    Conditional,
    Approval,
    Retrieval,
    Mcp,
    Files,
    Terminal,
    Skill,
    Python,
    Subgraph,
    End,
}

impl Kind {
    pub const ORCHESTRATION: [Self; 5] = [
        Self::Agent,
        Self::Conditional,
        Self::Subgraph,
        Self::Approval,
        Self::End,
    ];
    pub const RESOURCES: [Self; 6] = [
        Self::Python,
        Self::Mcp,
        Self::Files,
        Self::Terminal,
        Self::Skill,
        Self::Retrieval,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Triage => "Triage agent",
            Self::Agent => "Agent",
            Self::Conditional => "Conditional route",
            Self::Approval => "Human approval",
            Self::Retrieval => "Retrieval (RAG)",
            Self::Mcp => "MCP tool",
            Self::Files => "Workspace files",
            Self::Terminal => "Terminal",
            Self::Skill => "Skill",
            Self::Python => "Python tool",
            Self::Subgraph => "Subgraph",
            Self::End => "End",
        }
    }

    pub fn ports(self) -> &'static [&'static str] {
        match self {
            Self::End => &[],
            Self::Triage => &["docs", "repo"],
            Self::Conditional => &["true", "false"],
            Self::Approval => &["approved", "denied"],
            _ => &["next"],
        }
    }

    pub fn allows_python(self) -> bool {
        !matches!(
            self,
            Self::Start | Self::End | Self::Approval | Self::Subgraph
        )
    }

    pub fn uses_model(self) -> bool {
        matches!(self, Self::Agent | Self::Triage)
    }

    pub fn config(self) -> Option<(&'static str, &'static str, &'static str)> {
        Some(match self {
            Self::Start | Self::End => return None,
            Self::Triage => (
                "Repository keywords",
                "retry,retries,repository,code",
                "A matching question goes to the repo route.",
            ),
            Self::Agent => (
                "Model",
                "gpt-4.1-mini",
                "Use an OpenAI model ID or local:extract for an offline answer.",
            ),
            Self::Conditional => (
                "Phrase to match",
                "documentation",
                "Looks for this phrase anywhere in the run brief and ignores letter case.",
            ),
            Self::Approval => (
                "Approval prompt",
                "Allow this workflow to continue?",
                "The run pauses here until you choose.",
            ),
            Self::Retrieval => (
                "Document directory",
                "fixture",
                "Use fixture or a directory relative to the run's workspace.",
            ),
            Self::Mcp => (
                "MCP endpoint",
                "fixture:repo.search",
                "When reached, this node asks for approval and sends the tool name and arguments to the server. The built-in fixture runs locally.",
            ),
            Self::Files => (
                "Relative file path",
                "README.md",
                "Reads a text file inside the run's workspace.",
            ),
            Self::Terminal => (
                "Command preset",
                "git status",
                "Available presets are pwd, ls, and git status.",
            ),
            Self::Skill => (
                "Relative skill path",
                "SKILL.md",
                "Loads a workspace Markdown file as agent instructions.",
            ),
            Self::Python => (
                "Operation",
                "summarize",
                "Available operations are summarize, uppercase, and count words.",
            ),
            Self::Subgraph => (
                "Relative workflow path",
                "workflow.json",
                "Runs a separate exported workflow within this workspace.",
            ),
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelProvider {
    Offline,
    #[serde(rename = "openai")]
    OpenAi,
    Ollama,
    Compatible,
}

impl ModelProvider {
    pub const ALL: [Self; 4] = [Self::OpenAi, Self::Ollama, Self::Compatible, Self::Offline];

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Ollama => "Ollama",
            Self::Compatible => "Compatible API",
            Self::Offline => "Offline",
        }
    }
}

pub const OLLAMA_URL: &str = "http://127.0.0.1:11434/v1";
pub const MAX_PYTHON_BYTES: usize = 16_384;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModelConnection {
    pub provider: ModelProvider,
    #[serde(default)]
    pub base_url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Node {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub argument: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelConnection>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub python: String,
}

impl Node {
    fn new(id: String, kind: Kind, x: f32, y: f32) -> Self {
        Self {
            id,
            kind,
            title: kind.label().into(),
            x,
            y,
            argument: kind.config().map(|c| c.1).unwrap_or("").into(),
            instructions: match kind {
                Kind::Agent => {
                    "Answer the question using the available context. Cite sources when present."
                        .into()
                }
                Kind::Mcp => "repo.search".into(),
                _ => String::new(),
            },
            model: None,
            python: String::new(),
        }
    }

    pub fn provider(&self) -> ModelProvider {
        self.model
            .as_ref()
            .map(|model| model.provider)
            .unwrap_or_else(|| {
                if self.kind == Kind::Triage || self.argument == "local:extract" {
                    ModelProvider::Offline
                } else {
                    ModelProvider::OpenAi
                }
            })
    }

    pub fn model_id(&self) -> &str {
        self.model
            .as_ref()
            .map(|m| m.model_id.as_str())
            .filter(|id| !id.is_empty())
            .unwrap_or(if self.kind == Kind::Agent {
                &self.argument
            } else {
                ""
            })
            .trim_start_matches("openai:")
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Edge {
    pub from: String,
    pub port: String,
    pub to: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Workflow {
    pub schema_version: u8,
    pub id: String,
    pub title: String,
    pub revision: u32,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

impl Workflow {
    pub fn template(support: bool) -> Self {
        let mut flow = Self {
            schema_version: 1,
            id: Uuid::new_v4().to_string(),
            title: if support {
                "Support triage"
            } else {
                "Question and answer"
            }
            .into(),
            revision: 0,
            nodes: vec![Node::new(START_ID.into(), Kind::Start, 350., 47.)],
            edges: Vec::new(),
        };
        let mut put = |id: &str, kind, title: &str, x, y, argument: &str| {
            let mut node = Node::new(id.into(), kind, x, y);
            node.title = title.into();
            node.argument = argument.into();
            flow.nodes.push(node);
        };
        if support {
            put(
                "triage",
                Kind::Triage,
                "Triage agent",
                350.,
                150.,
                "retry,retries,repository,code",
            );
            put(
                "docs",
                Kind::Retrieval,
                "Retrieve docs",
                100.,
                303.,
                "fixture",
            );
            put(
                "approval",
                Kind::Approval,
                "Human approval",
                610.,
                303.,
                "Allow read-only repository search?",
            );
            put(
                "repo",
                Kind::Mcp,
                "Search repository",
                610.,
                437.,
                "fixture:repo.search",
            );
            put(
                "answer",
                Kind::Agent,
                "Draft answer",
                350.,
                571.,
                "local:extract",
            );
            put("end", Kind::End, "End", 350., 683., "");
            flow.edges = [
                (START_ID, "next", "triage"),
                ("triage", "docs", "docs"),
                ("triage", "repo", "approval"),
                ("docs", "next", "answer"),
                ("approval", "approved", "repo"),
                ("approval", "denied", "answer"),
                ("repo", "next", "answer"),
                ("answer", "next", "end"),
            ]
            .into_iter()
            .map(|(from, port, to)| Edge {
                from: from.into(),
                port: port.into(),
                to: to.into(),
            })
            .collect();
        } else {
            put(
                "answer",
                Kind::Agent,
                "Draft answer",
                350.,
                235.,
                "local:extract",
            );
            put("end", Kind::End, "End", 350., 423., "");
            flow.edges = [
                Edge {
                    from: START_ID.into(),
                    port: "next".into(),
                    to: "answer".into(),
                },
                Edge {
                    from: "answer".into(),
                    port: "next".into(),
                    to: "end".into(),
                },
            ]
            .into();
        }
        flow
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn add(&mut self, kind: Kind, x: f32, y: f32) -> Result<String> {
        ensure!(
            kind != Kind::Start,
            "Each workflow already has a Start node."
        );
        ensure!(
            self.nodes.len() < 250,
            "This workflow has reached the 250-node limit."
        );
        let id = format!("node_{}", Uuid::new_v4().simple());
        self.nodes.push(Node::new(
            id.clone(),
            kind,
            x.clamp(-100000., 100000.),
            y.clamp(-100000., 100000.),
        ));
        Ok(id)
    }

    pub fn remove(&mut self, id: &str) -> Result<()> {
        let node = self
            .node(id)
            .ok_or_else(|| anyhow::anyhow!("Node no longer exists."))?;
        ensure!(
            id != START_ID && node.kind != Kind::Start,
            "Start cannot be removed."
        );
        self.nodes.retain(|node| node.id != id);
        self.edges.retain(|edge| edge.from != id && edge.to != id);
        Ok(())
    }

    pub fn connect(&mut self, from: &str, port: &str, to: &str) -> Result<()> {
        ensure!(to != START_ID, "Start has no input port.");
        ensure!(
            self.node(to).is_some(),
            "The destination node no longer exists."
        );
        ensure!(
            self.node(from)
                .is_some_and(|node| node.kind.ports().contains(&port)),
            "Select a valid output port."
        );
        let edge = Edge {
            from: from.into(),
            port: port.into(),
            to: to.into(),
        };
        self.edges.retain(|e| e.from != from || e.port != port);
        self.edges.push(edge);
        Ok(())
    }

    pub fn validate_structure(&self) -> Result<()> {
        ensure!(self.schema_version == 1, "Unsupported workflow format.");
        ensure!(!self.title.trim().is_empty(), "Name the workflow first.");
        ensure!(
            self.nodes.len() <= 250,
            "This workflow exceeds the 250-node limit."
        );
        let start = self
            .nodes
            .iter()
            .filter(|node| node.kind == Kind::Start || node.id == START_ID)
            .collect::<Vec<_>>();
        ensure!(
            start.len() == 1 && start[0].id == START_ID && start[0].kind == Kind::Start,
            "The workflow must have exactly one Start node."
        );
        let mut by_id = HashMap::new();
        for node in &self.nodes {
            ensure!(
                !node.id.is_empty()
                    && node.id.len() <= 70
                    && node
                        .id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_'),
                "Invalid node ID."
            );
            ensure!(
                node.x.is_finite()
                    && node.y.is_finite()
                    && node.x.abs() <= 100000.
                    && node.y.abs() <= 100000.,
                "Invalid position for {}.",
                node.title
            );
            ensure!(
                by_id.insert(node.id.as_str(), node).is_none(),
                "Duplicate node ID."
            );
            ensure!(
                node.python.is_empty()
                    || (node.kind.allows_python() && node.python.len() <= MAX_PYTHON_BYTES),
                "Invalid Python script on {}.",
                node.title
            );
        }
        let mut outputs = HashSet::new();
        for edge in &self.edges {
            let Some(source) = by_id.get(edge.from.as_str()) else {
                bail!("A connection has a missing source.");
            };
            ensure!(
                source.kind.ports().contains(&edge.port.as_str()),
                "Invalid output on {}.",
                source.title
            );
            ensure!(
                edge.to != START_ID && by_id.contains_key(edge.to.as_str()),
                "A connection has an invalid target."
            );
            ensure!(
                outputs.insert((&edge.from, &edge.port)),
                "Each output port can have one connection."
            );
        }
        Ok(())
    }

    pub fn validate_run(&self) -> Result<()> {
        self.validate_structure()?;
        let mut reachable = HashSet::new();
        let mut pending = vec![START_ID];
        while let Some(id) = pending.pop() {
            if !reachable.insert(id) {
                continue;
            }
            let node = self.node(id).expect("validated node");
            if node.kind == Kind::Triage && node.provider() != ModelProvider::Offline {
                ensure!(
                    !node.model_id().trim().is_empty(),
                    "{} needs a model ID.",
                    node.title
                );
            } else if node.kind.config().is_some() {
                ensure!(
                    !node.argument.trim().is_empty(),
                    "{} needs a setting.",
                    node.title
                );
            }
            for port in node.kind.ports() {
                let Some(edge) = self.edges.iter().find(|e| e.from == id && e.port == *port) else {
                    bail!("Connect the {} output on {}.", port, node.title);
                };
                pending.push(&edge.to);
            }
        }
        ensure!(
            self.nodes
                .iter()
                .any(|n| n.kind == Kind::End && reachable.contains(n.id.as_str())),
            "Connect Start to a reachable End."
        );
        ensure!(
            reachable.len() == self.nodes.len(),
            "Connect every node to Start or remove the unused nodes."
        );
        let mut can_finish = self
            .nodes
            .iter()
            .filter(|n| n.kind == Kind::End)
            .map(|n| n.id.as_str())
            .collect::<HashSet<_>>();
        loop {
            let previous = can_finish.len();
            for edge in &self.edges {
                if can_finish.contains(edge.to.as_str()) {
                    can_finish.insert(&edge.from);
                }
            }
            if can_finish.len() == previous {
                break;
            }
        }
        ensure!(
            can_finish.len() == self.nodes.len(),
            "Every reachable node needs a path to End."
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_is_required_and_immutable() {
        let mut flow = Workflow::template(true);
        assert!(flow.remove(START_ID).is_err());
        assert!(flow.add(Kind::Start, 0., 0.).is_err());
        assert!(flow.connect("repo", "next", START_ID).is_err());
        flow.nodes.retain(|n| n.kind != Kind::Start);
        assert!(flow.validate_structure().is_err());
    }

    #[test]
    fn templates_are_runnable_and_incomplete_drafts_are_saveable() {
        let mut flow = Workflow::template(true);
        flow.validate_run().unwrap();
        Workflow::template(false).validate_run().unwrap();
        flow.remove("docs").unwrap();
        flow.validate_structure().unwrap();
        assert!(
            flow.validate_run()
                .unwrap_err()
                .to_string()
                .contains("docs")
        );
    }

    #[test]
    fn closed_cycles_cannot_hide_behind_a_branch() {
        let mut flow = Workflow::template(true);
        flow.connect("docs", "next", "docs").unwrap();
        assert!(flow.validate_run().is_err());
    }
}
