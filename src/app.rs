use crate::code::CodePreview;
use gpui::{AppContext, Context, Entity, PathPromptOptions, Pixels, Point, Subscription, Window};
use gpui_component::input::{InputEvent, InputState, TabSize};
use langgraph_builder::{
    model::{
        DEFAULT_QUESTION, Kind, MAX_PYTHON_BYTES, ModelConnection, ModelProvider, NODE_H, NODE_W,
        Node, OLLAMA_URL, Workflow,
    },
    runtime,
    store::{Event, Run, Store},
};
use std::{
    collections::HashMap,
    env, fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use uuid::Uuid;

pub const CANVAS_TOP: f32 = 48.;
pub const TAB_CLEARANCE: f32 = 64.;
pub const INSPECTOR_W: f32 = 304.;

pub fn library_height(canvas_height: f32) -> f32 {
    (canvas_height - 112.).clamp(160., 550.)
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum View {
    Projects,
    Builder,
    Runs,
    Python,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Dialog {
    NewProject,
    RenameProject,
    Model,
    PythonNode,
    Run,
}

#[derive(Clone)]
pub struct NewNode(pub Kind);

pub struct NodeMove {
    pub id: String,
    original: (f32, f32),
    pointer: Point<Pixels>,
    pub preview: Option<(f32, f32)>,
}

impl NodeMove {
    fn update(&mut self, pointer: Point<Pixels>, zoom: f32) -> bool {
        let delta = pointer - self.pointer;
        let (x, y) = (f32::from(delta.x), f32::from(delta.y));
        if self.preview.is_none() && x.hypot(y) < 3. {
            return false;
        }
        let position = (
            (self.original.0 + x / zoom).clamp(-100000., 100000.),
            (self.original.1 + y / zoom).clamp(-100000., 100000.),
        );
        let changed = self.preview != Some(position);
        self.preview = Some(position);
        changed
    }
}

pub struct Fields {
    pub search: Entity<InputState>,
    pub title: Entity<InputState>,
    pub setting: Entity<InputState>,
    pub instructions: Entity<InputState>,
    pub question: Entity<InputState>,
    pub api_key: Entity<InputState>,
    pub model_name: Entity<InputState>,
    pub model_url: Entity<InputState>,
    pub model_limit: Entity<InputState>,
    pub compatible_key: Entity<InputState>,
    pub python: Entity<InputState>,
    pub workflow_name: Entity<InputState>,
}

pub struct Studio {
    pub store: Store,
    pub workflow: Workflow,
    pub workflows: Vec<Workflow>,
    pub runs: Vec<Run>,
    pub view: View,
    pub dialog: Option<Dialog>,
    pub selected: Option<String>,
    pub selected_run: Option<String>,
    pub selected_event: Option<usize>,
    pub fields: Fields,
    pub model_provider: ModelProvider,
    pub model_options: Vec<String>,
    pub probing: bool,
    compatible_keys: HashMap<String, String>,
    pub library_open: bool,
    pub inspector_open: bool,
    pub connection: Option<(String, String)>,
    pub workspace: PathBuf,
    pub active: Option<(String, Arc<AtomicBool>)>,
    pub file: &'static str,
    pub code_previews: HashMap<&'static str, Option<Arc<CodePreview>>>,
    code_revision: Option<(String, u32)>,
    pub notice: Option<(String, bool)>,
    pub hand_tool: bool,
    pub zoom: f32,
    pub camera: (f32, f32),
    pub pan_start: Option<(f32, f32, f32, f32)>,
    pub node_move: Option<NodeMove>,
    pub lock: Option<fs::File>,
    _search_subscription: Subscription,
}

impl Studio {
    pub fn new(
        store: Store,
        workflows: Vec<Workflow>,
        workspace: PathBuf,
        lock: fs::File,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let workflow = workflows[0].clone();
        let selected = workflow
            .node("triage")
            .or_else(|| workflow.node("answer"))
            .or_else(|| workflow.nodes.first());
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a node"));
        let search_subscription = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(selected.map(|n| n.title.clone()).unwrap_or_default())
        });
        let setting = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(selected.map(|n| n.argument.clone()).unwrap_or_default())
        });
        let instructions = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line(true)
                .rows(4)
                .default_value(selected.map(|n| n.instructions.clone()).unwrap_or_default())
        });
        let question = cx.new(|cx| {
            InputState::new(window, cx)
                .multi_line(true)
                .rows(3)
                .default_value(DEFAULT_QUESTION)
        });
        let api_key = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("API key or OPENAI_API_KEY")
        });
        let model_name = cx.new(|cx| InputState::new(window, cx).placeholder("Model ID"));
        let model_url = cx.new(|cx| InputState::new(window, cx).placeholder("https://host/v1"));
        let model_limit = cx.new(|cx| InputState::new(window, cx).placeholder("Default"));
        let compatible_key = cx.new(|cx| InputState::new(window, cx).masked(true));
        let python = cx.new(|cx| {
            InputState::new(window, cx)
                .code_editor("python")
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .rows(15)
        });
        let workflow_name =
            cx.new(|cx| InputState::new(window, cx).default_value(workflow.title.clone()));
        let runs = store.runs(&workflow.id).unwrap_or_default();
        let mut state = Self {
            store,
            selected: selected.map(|n| n.id.clone()),
            workflow,
            workflows,
            runs,
            view: View::Projects,
            dialog: None,
            selected_run: None,
            selected_event: None,
            fields: Fields {
                search,
                title,
                setting,
                instructions,
                question,
                api_key,
                model_name,
                model_url,
                model_limit,
                compatible_key,
                python,
                workflow_name,
            },
            model_provider: ModelProvider::OpenAi,
            model_options: Vec::new(),
            probing: false,
            compatible_keys: HashMap::new(),
            library_open: false,
            inspector_open: true,
            connection: None,
            workspace,
            active: None,
            file: "graph.py",
            code_previews: HashMap::new(),
            code_revision: None,
            notice: None,
            hand_tool: false,
            zoom: 1.,
            camera: (0., 0.),
            pan_start: None,
            node_move: None,
            lock: Some(lock),
            _search_subscription: search_subscription,
        };
        state.selected_run = state.runs.first().map(|r| r.id.clone());
        state.fit(window);
        state
    }

    pub fn toast(&mut self, message: impl Into<String>, error: bool, cx: &mut Context<Self>) {
        self.notice = Some((message.into(), error));
        cx.notify();
    }

    pub fn save(&mut self, mut candidate: Workflow, cx: &mut Context<Self>) -> bool {
        match self.store.save(&mut candidate) {
            Ok(()) => {
                self.workflow = candidate;
                if let Some(index) = self
                    .workflows
                    .iter()
                    .position(|flow| flow.id == self.workflow.id)
                {
                    self.workflows.remove(index);
                }
                self.workflows.insert(0, self.workflow.clone());
                if self.view == View::Python && self.file == "workflow.json" {
                    self.select_code_file(self.file, cx);
                } else {
                    cx.notify();
                }
                true
            }
            Err(error) => {
                self.toast(error.to_string(), true, cx);
                false
            }
        }
    }

    pub fn select(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(node) = self.workflow.node(id).cloned() {
            if self.selected.as_deref() != Some(id) {
                self.fields
                    .title
                    .update(cx, |input, cx| input.set_value(node.title, window, cx));
                self.fields
                    .setting
                    .update(cx, |input, cx| input.set_value(node.argument, window, cx));
                self.fields.instructions.update(cx, |input, cx| {
                    input.set_value(node.instructions, window, cx)
                });
                self.selected = Some(node.id);
            }
            self.inspector_open = true;
            cx.notify();
        }
    }

    pub fn node_clicked(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((from, port)) = self.connection.take() {
            let mut next = self.workflow.clone();
            match next.connect(&from, &port, id) {
                Ok(()) => {
                    self.save(next, cx);
                }
                Err(error) => self.toast(error.to_string(), true, cx),
            }
        }
        self.select(id, window, cx);
    }

    pub fn choose_port(&mut self, id: &str, port: &str, cx: &mut Context<Self>) {
        if self
            .connection
            .as_ref()
            .is_some_and(|(from, name)| from == id && name == port)
        {
            self.connection = None;
        } else {
            self.connection = Some((id.to_owned(), port.to_owned()));
        }
        cx.notify();
    }

    pub fn remove_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = &self.selected else { return };
        let mut next = self.workflow.clone();
        match next.remove(id) {
            Ok(()) => {
                if self.save(next, cx) {
                    self.connection = None;
                    self.select("start", window, cx);
                }
            }
            Err(error) => self.toast(error.to_string(), true, cx),
        }
    }

    pub fn disconnect(&mut self, id: &str, port: &str, cx: &mut Context<Self>) {
        let mut next = self.workflow.clone();
        next.edges
            .retain(|edge| edge.from != id || edge.port != port);
        self.save(next, cx);
    }

    pub fn apply_fields(&mut self, cx: &mut Context<Self>) {
        let Some(id) = &self.selected else { return };
        let mut next = self.workflow.clone();
        let Some(node) = next.node_mut(id) else {
            return;
        };
        if node.kind == Kind::Start {
            return;
        }
        let title = self.fields.title.read(cx).value().trim().to_owned();
        if title.is_empty() {
            self.toast("Give the node a name.", true, cx);
            return;
        }
        node.title = title;
        if node.kind != Kind::Agent {
            node.argument = self.fields.setting.read(cx).value().trim().to_owned();
        }
        node.instructions = self.fields.instructions.read(cx).value().trim().to_owned();
        if self.save(next, cx) {
            self.toast("Node settings saved.", false, cx);
        }
    }

    fn selected_node(&self) -> Option<&Node> {
        self.workflow.node(self.selected.as_deref()?)
    }

    pub fn open_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(node) = self.selected_node().filter(|node| node.kind.uses_model()) else {
            return;
        };
        let provider = node.provider();
        let model = node.model_id().to_owned();
        let limit = node
            .model
            .as_ref()
            .and_then(|model| model.max_output_tokens)
            .map(|limit| limit.to_string())
            .unwrap_or_default();
        let url = node
            .model
            .as_ref()
            .map(|c| c.base_url.clone())
            .unwrap_or_default();
        self.model_provider = provider;
        self.model_options.clear();
        self.fields
            .model_name
            .update(cx, |input, cx| input.set_value(model, window, cx));
        self.fields
            .model_url
            .update(cx, |input, cx| input.set_value(url, window, cx));
        self.fields
            .model_limit
            .update(cx, |input, cx| input.set_value(limit, window, cx));
        self.fields
            .compatible_key
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.dialog = Some(Dialog::Model);
        self.notice = None;
        cx.notify();
    }

    pub fn choose_model_provider(
        &mut self,
        provider: ModelProvider,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model_provider == provider {
            return;
        }
        let (name, url, limit) = match self
            .selected_node()
            .filter(|node| node.provider() == provider)
        {
            Some(node) => (
                node.model_id().to_owned(),
                node.model
                    .as_ref()
                    .map(|c| c.base_url.clone())
                    .unwrap_or_default(),
                node.model
                    .as_ref()
                    .and_then(|c| c.max_output_tokens)
                    .map(|limit| limit.to_string())
                    .unwrap_or_default(),
            ),
            None => match provider {
                ModelProvider::OpenAi => ("gpt-4.1-mini".into(), String::new(), String::new()),
                ModelProvider::Ollama => (
                    String::new(),
                    OLLAMA_URL.into(),
                    if self.selected_node().is_some_and(|n| n.kind == Kind::Triage) {
                        "32".into()
                    } else {
                        "256".into()
                    },
                ),
                _ => (String::new(), String::new(), String::new()),
            },
        };
        self.model_provider = provider;
        self.model_options.clear();
        self.notice = None;
        self.fields
            .model_name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        self.fields
            .model_url
            .update(cx, |input, cx| input.set_value(url, window, cx));
        self.fields
            .model_limit
            .update(cx, |input, cx| input.set_value(limit, window, cx));
        self.fields
            .compatible_key
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn model_draft(&self, discover: bool, cx: &Context<Self>) -> anyhow::Result<Node> {
        let mut node = self
            .selected_node()
            .filter(|node| node.kind.uses_model())
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Select an Agent or Triage node."))?;
        let provider = self.model_provider;
        let argument = self.fields.model_name.read(cx).value().trim().to_owned();
        let mut base_url = self
            .fields
            .model_url
            .read(cx)
            .value()
            .trim()
            .trim_end_matches('/')
            .to_owned();
        match provider {
            ModelProvider::Offline | ModelProvider::OpenAi => base_url.clear(),
            ModelProvider::Ollama if base_url.is_empty() => base_url = OLLAMA_URL.to_owned(),
            _ => {}
        }
        if matches!(provider, ModelProvider::Compatible | ModelProvider::Ollama) {
            let url = url::Url::parse(&base_url).map_err(|_| {
                anyhow::anyhow!("Enter an API base URL, including /v1 where required.")
            })?;
            let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
            anyhow::ensure!(
                url.host_str().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none()
                    && url.port() != Some(0)
                    && (url.scheme() == "https" || (url.scheme() == "http" && loopback))
                    && (provider != ModelProvider::Ollama || loopback),
                "Use HTTPS or loopback HTTP without embedded credentials, and a loopback URL for Ollama."
            );
            base_url = url.as_str().trim_end_matches('/').to_owned();
        }
        anyhow::ensure!(
            discover || provider == ModelProvider::Offline || !argument.is_empty(),
            "Enter a model ID or select one from the list."
        );
        let mut model_id = String::new();
        if node.kind == Kind::Agent {
            node.argument = if provider == ModelProvider::Offline {
                "local:extract".into()
            } else {
                argument
            };
        } else if provider != ModelProvider::Offline {
            model_id = argument;
        }
        let limit = self.fields.model_limit.read(cx).value();
        let max_output_tokens =
            if !discover && provider != ModelProvider::Offline && !limit.trim().is_empty() {
                Some(
                    limit
                        .trim()
                        .parse::<u32>()
                        .ok()
                        .filter(|limit| (1..=16_384).contains(limit))
                        .ok_or_else(|| {
                            anyhow::anyhow!("Use a maximum output between 1 and 16,384 tokens.")
                        })?,
                )
            } else {
                None
            };
        node.model = Some(ModelConnection {
            provider,
            base_url,
            model_id,
            max_output_tokens,
        });
        Ok(node)
    }

    fn credentials(&self, cx: &Context<Self>) -> runtime::Credentials {
        let key = self.fields.api_key.read(cx).value();
        let key = key.trim();
        runtime::Credentials {
            openai: (!key.is_empty()).then(|| key.to_owned()),
            compatible: self.compatible_keys.clone(),
        }
    }

    fn draft_credentials(&self, node: &Node, cx: &Context<Self>) -> runtime::Credentials {
        let mut credentials = self.credentials(cx);
        let key = self.fields.compatible_key.read(cx).value();
        if let Some(connection) = &node.model
            && connection.provider == ModelProvider::Compatible
            && !key.trim().is_empty()
        {
            credentials
                .compatible
                .insert(connection.base_url.clone(), key.trim().to_owned());
        }
        credentials
    }

    pub fn save_model(&mut self, cx: &mut Context<Self>) {
        match self.model_draft(false, cx) {
            Ok(node) => {
                let credentials = self.draft_credentials(&node, cx);
                let mut next = self.workflow.clone();
                let Some(target) = next.node_mut(&node.id) else {
                    return;
                };
                *target = node;
                if self.save(next, cx) {
                    self.compatible_keys = credentials.compatible;
                    self.dialog = None;
                    self.toast("Model settings saved.", false, cx);
                }
            }
            Err(error) => self.toast(error.to_string(), true, cx),
        }
    }

    pub fn test_model(&mut self, discover: bool, cx: &mut Context<Self>) {
        match self.model_draft(discover, cx) {
            Ok(node) => {
                let credentials = self.draft_credentials(&node, cx);
                self.probe(node, discover, credentials, cx);
            }
            Err(error) => self.toast(error.to_string(), true, cx),
        }
    }

    pub fn test_mcp(&mut self, cx: &mut Context<Self>) {
        let Some(mut node) = self
            .selected_node()
            .filter(|node| node.kind == Kind::Mcp)
            .cloned()
        else {
            return;
        };
        node.argument = self.fields.setting.read(cx).value().trim().to_owned();
        node.instructions = self.fields.instructions.read(cx).value().trim().to_owned();
        self.probe(node, false, runtime::Credentials::default(), cx);
    }

    pub fn open_python(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(node) = self
            .selected_node()
            .filter(|node| node.kind.allows_python())
        else {
            return;
        };
        let source = if !node.python.is_empty() {
            node.python.clone()
        } else if node.kind == Kind::Python {
            let expression = match node.argument.as_str() {
                "uppercase" => "text.upper()[:12000]",
                "count words" => "f\"{len(text.split())} words\"",
                _ => "\" \".join(text.split()[:75])",
            };
            format!(
                "def run(state):\n    text = \"\\n\".join(state.get(\"context\", [])) or state.get(\"question\", \"\")\n    return {{\"answer\": {expression}}}\n"
            )
        } else {
            "def run(state):\n    # Return only the fields you want to change.\n    return {}\n"
                .into()
        };
        self.fields
            .python
            .update(cx, |input, cx| input.set_value(source, window, cx));
        self.dialog = Some(Dialog::PythonNode);
        self.notice = None;
        cx.notify();
    }

    pub fn test_python(&mut self, cx: &mut Context<Self>) {
        let Some(mut node) = self.selected_node().cloned() else {
            return;
        };
        let source = self.fields.python.read(cx).value().to_string();
        if source.trim().is_empty() || source.len() > MAX_PYTHON_BYTES {
            self.toast("Enter Python code up to 16 KiB.", true, cx);
            return;
        }
        node.kind = Kind::Python;
        node.python = source;
        self.probe(node, false, runtime::Credentials::default(), cx);
    }

    pub fn save_python(&mut self, clear: bool, cx: &mut Context<Self>) {
        let mut next = self.workflow.clone();
        let Some(node) = self.selected.as_ref().and_then(|id| next.node_mut(id)) else {
            return;
        };
        if !node.kind.allows_python() {
            return;
        }
        let source = self.fields.python.read(cx).value().to_string();
        node.python = if clear || source.trim().is_empty() {
            String::new()
        } else {
            source
        };
        if self.save(next, cx) {
            self.dialog = None;
            self.toast("Node Python saved.", false, cx);
        }
    }

    fn probe(
        &mut self,
        node: Node,
        discover: bool,
        credentials: runtime::Credentials,
        cx: &mut Context<Self>,
    ) {
        if self.probing {
            return;
        }
        self.probing = true;
        self.notice = None;
        let worker = runtime::probe(node, discover, self.store.dir.clone(), credentials);
        cx.spawn(async move |this, cx| {
            let terminal = loop {
                match worker.events.recv().await {
                    Ok(event) if event.status().is_some() => break Some(event),
                    Ok(_) => {}
                    Err(_) => break None,
                }
            };
            let _ = this.update(cx, |app, cx| {
                app.probing = false;
                if let Some(result) = terminal {
                    if discover
                        && app.dialog == Some(Dialog::Model)
                        && app.model_provider == ModelProvider::Ollama
                    {
                        app.model_options = serde_json::from_value(result.data).unwrap_or_default();
                    }
                    app.toast(result.message, result.kind != "completed", cx);
                } else {
                    app.toast("The connection check did not return a result.", true, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn add_at(
        &mut self,
        kind: Kind,
        x: f32,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.workflow.clone();
        match next.add(kind, x, y) {
            Ok(id) => {
                if self.save(next, cx) {
                    self.library_open = false;
                    self.select(&id, window, cx);
                }
            }
            Err(error) => self.toast(error.to_string(), true, cx),
        }
    }

    pub fn begin_node_move(&mut self, id: &str, pointer: Point<Pixels>) {
        if let Some(node) = self.workflow.node(id) {
            self.node_move = Some(NodeMove {
                id: node.id.clone(),
                original: (node.x, node.y),
                pointer,
                preview: None,
            });
        }
    }

    pub fn move_node(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(drag) = &mut self.node_move
            && drag.update(pointer, self.zoom)
        {
            cx.notify();
        }
    }

    pub fn finish_node_move(
        &mut self,
        pointer: Point<Pixels>,
        inside_canvas: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut drag) = self.node_move.take() else {
            return;
        };
        if inside_canvas {
            drag.update(pointer, self.zoom);
            if let Some((x, y)) = drag.preview
                && (x, y) != drag.original
            {
                let mut next = self.workflow.clone();
                if let Some(node) = next.node_mut(&drag.id) {
                    (node.x, node.y) = (x, y);
                    self.save(next, cx);
                }
            }
            self.select(&drag.id, window, cx);
        }
        cx.notify();
    }

    pub fn drop_node(&mut self, drag: &NewNode, window: &mut Window, cx: &mut Context<Self>) {
        let pos = window.mouse_position();
        let x = f32::from(pos.x);
        let y = f32::from(pos.y) - CANVAS_TOP;
        let height = self.canvas_size(window).1;
        if self.library_open
            && (20. ..266.).contains(&x)
            && (height - 85. - library_height(height)..height - 85.).contains(&y)
        {
            return;
        }
        let x = (x - self.camera.0) / self.zoom - NODE_W / 2.;
        let y = (y - self.camera.1) / self.zoom - NODE_H / 2.;
        self.add_at(drag.0, x, y, window, cx);
    }

    pub fn canvas_size(&self, window: &Window) -> (f32, f32) {
        let size = window.viewport_size();
        (
            (f32::from(size.width) - if self.inspector_open { INSPECTOR_W } else { 0. }).max(320.),
            (f32::from(size.height) - CANVAS_TOP).max(320.),
        )
    }

    pub fn fit(&mut self, window: &Window) {
        let (width, height) = self.canvas_size(window);
        let left = self
            .workflow
            .nodes
            .iter()
            .map(|n| n.x)
            .fold(f32::INFINITY, f32::min);
        let top = self
            .workflow
            .nodes
            .iter()
            .map(|n| n.y)
            .fold(f32::INFINITY, f32::min);
        let right = self
            .workflow
            .nodes
            .iter()
            .map(|n| n.x + NODE_W)
            .fold(f32::NEG_INFINITY, f32::max);
        let bottom = self
            .workflow
            .nodes
            .iter()
            .map(|n| n.y + NODE_H)
            .fold(f32::NEG_INFINITY, f32::max);
        let bottom_clearance = 58.;
        self.zoom = ((width - 130.) / (right - left))
            .min((height - TAB_CLEARANCE - bottom_clearance) / (bottom - top))
            .clamp(0.22, 1.25);
        self.camera = (
            (width - (right - left) * self.zoom) / 2. - left * self.zoom,
            (height - (bottom - top) * self.zoom + TAB_CLEARANCE - bottom_clearance) / 2.
                - top * self.zoom,
        );
    }

    pub fn zoom_at(&mut self, new: f32, x: f32, y: f32, cx: &mut Context<Self>) {
        let old = self.zoom;
        self.zoom = new.clamp(0.18, 2.4);
        let factor = self.zoom / old;
        self.camera.0 = x - (x - self.camera.0) * factor;
        self.camera.1 = y - (y - self.camera.1) * factor;
        cx.notify();
    }

    pub fn new_workflow(&mut self, support: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.active.is_some() {
            self.toast("Stop the active run before switching workflows.", true, cx);
            return;
        }
        self.add_workflow(Workflow::template(support), window, cx);
    }

    fn add_workflow(
        &mut self,
        mut flow: Workflow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.store.save(&mut flow) {
            Ok(()) => {
                self.workflows.insert(0, flow.clone());
                self.open_workflow(&flow.id, window, cx);
                true
            }
            Err(error) => {
                self.toast(error.to_string(), true, cx);
                false
            }
        }
    }

    pub fn import_workflow(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.active.is_some() {
            self.toast("Stop the active run before importing a workflow.", true, cx);
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import a workflow JSON file or ZIP".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    let Some(path) = paths.into_iter().next() else {
                        return;
                    };
                    cx.background_executor()
                        .spawn(async move { runtime::import_workflow(&path) })
                        .await
                }
                Ok(Err(error)) => Err(error),
                _ => return,
            };
            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |app, cx| match result {
                    Ok(mut flow) if app.active.is_none() => {
                        let title = flow.title.clone();
                        let mut suffix = 1;
                        while app.workflows.iter().any(|saved| saved.title == flow.title) {
                            flow.title = if suffix == 1 {
                                format!("{title} (imported)")
                            } else {
                                format!("{title} (imported {suffix})")
                            };
                            suffix += 1;
                        }
                        flow.id = Uuid::new_v4().to_string();
                        flow.revision = 0;
                        if app.add_workflow(flow, window, cx) {
                            app.toast(
                                "Imported as a new project. Choose its workspace in Run setup.",
                                false,
                                cx,
                            );
                        }
                    }
                    Ok(_) => {
                        app.toast("Stop the active run before importing a workflow.", true, cx)
                    }
                    Err(error) => app.toast(format!("Import failed. {error:#}"), true, cx),
                });
            });
        })
        .detach();
    }

    pub fn open_workflow(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.active.is_some() && self.workflow.id != id {
            self.toast("Stop the active run before switching workflows.", true, cx);
            return;
        }
        if let Some(flow) = self.workflows.iter().find(|flow| flow.id == id).cloned() {
            self.workflow = flow;
            self.runs = self.store.runs(id).unwrap_or_default();
            self.selected_run = self.runs.first().map(|r| r.id.clone());
            self.selected_event = None;
            self.selected = None;
            self.connection = None;
            self.node_move = None;
            self.pan_start = None;
            self.dialog = None;
            self.view = View::Builder;
            self.library_open = false;
            self.notice = None;
            self.fields.workflow_name.update(cx, |input, cx| {
                input.set_value(self.workflow.title.clone(), window, cx)
            });
            let selected = if self.workflow.node("triage").is_some() {
                "triage"
            } else {
                "start"
            };
            self.select(selected, window, cx);
            self.fit(window);
            cx.notify();
        }
    }

    pub fn rename_workflow(&mut self, cx: &mut Context<Self>) {
        let mut next = self.workflow.clone();
        next.title = self.fields.workflow_name.read(cx).value().trim().to_owned();
        if self.save(next, cx) {
            self.dialog = None;
            cx.notify();
        }
    }

    pub fn select_workspace(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose workspace".into()),
        });
        cx.spawn(async move |this, cx| match picker.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |app, cx| {
                        app.workspace = path;
                        cx.notify();
                    });
                }
            }
            Ok(Err(error)) => {
                let _ = this.update(cx, |app, cx| app.toast(error.to_string(), true, cx));
            }
            _ => {}
        })
        .detach();
    }

    pub fn open_run(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        match self.workflow.validate_run() {
            Ok(()) => {
                self.dialog = Some(Dialog::Run);
                cx.notify();
            }
            Err(error) => self.toast(error.to_string(), true, cx),
        }
    }

    pub fn start_run(&mut self, cx: &mut Context<Self>) {
        if self.active.is_some() {
            self.toast("A workflow is already running.", true, cx);
            return;
        }
        let question = self.fields.question.read(cx).value().trim().to_owned();
        if question.is_empty() {
            self.toast("Enter a question for this run.", true, cx);
            return;
        }
        match self
            .store
            .create_run(&self.workflow, question, self.workspace.clone())
        {
            Ok(run) => {
                self.runs.insert(0, run.clone());
                self.launch(run, None, cx);
            }
            Err(error) => self.toast(error.to_string(), true, cx),
        }
    }

    pub fn resume_run(&mut self, id: &str, approve: bool, cx: &mut Context<Self>) {
        if self.active.is_some() {
            return;
        }
        if let Some(run) = self.runs.iter().find(|r| r.id == id).cloned() {
            match self.store.resume(id) {
                Ok(()) => {
                    if let Some(entry) = self.runs.iter_mut().find(|r| r.id == id) {
                        entry.status = "running".into();
                    }
                    self.launch(run, Some(approve), cx);
                }
                Err(error) => self.toast(error.to_string(), true, cx),
            }
        }
    }

    fn launch(&mut self, run: Run, resume: Option<bool>, cx: &mut Context<Self>) {
        self.dialog = None;
        self.view = View::Runs;
        self.notice = None;
        self.selected_run = Some(run.id.clone());
        self.selected_event = None;
        let id = run.id.clone();
        let worker = runtime::spawn(run, self.store.dir.clone(), resume, self.credentials(cx));
        self.active = Some((id.clone(), worker.cancelled));
        cx.spawn(async move |this, cx| {
            while let Ok(event) = worker.events.recv().await {
                let result = this.update(cx, |app, cx| app.receive_event(&id, event, cx));
                if result.is_err() {
                    break;
                }
            }
            let _ = this.update(cx, |app, cx| {
                if app.active.as_ref().is_some_and(|(active, _)| active == &id) {
                    app.active = None;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn receive_event(&mut self, id: &str, event: Event, cx: &mut Context<Self>) {
        if let Err(error) = self.store.append(id, &event) {
            self.toast(format!("Could not save the run event. {error}"), true, cx);
        }
        if let Some(run) = self.runs.iter_mut().find(|run| run.id == id) {
            if let Some(status) = event.status() {
                run.status = status.into();
            }
            run.events.push(event);
        }
        cx.notify();
    }

    pub fn stop_run(&mut self, cx: &mut Context<Self>) {
        if let Some((_, flag)) = &self.active {
            flag.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    pub fn export_workflow(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.workflow.validate_run() {
            self.toast(error.to_string(), true, cx);
            return;
        }
        let snapshot = self.workflow.clone();
        let downloads = env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join("Downloads"))
            .filter(|path| path.is_dir())
            .unwrap_or_else(|| self.workspace.clone());
        let slug = snapshot
            .title
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-");
        let name = format!("{}.zip", slug.replace(['/', ':'], "-"));
        let chooser = cx.prompt_for_new_path(&downloads, Some(&name));
        cx.spawn(async move |this, cx| match chooser.await {
            Ok(Ok(Some(path))) => {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        runtime::export(&snapshot, &path).map(|_| path.with_extension("zip"))
                    })
                    .await;
                let _ = this.update(cx, |app, cx| match result {
                    Ok(path) => {
                        cx.reveal_path(&path);
                        app.toast("Python project exported.", false, cx);
                    }
                    Err(error) => app.toast(error.to_string(), true, cx),
                });
            }
            Ok(Err(error)) => {
                let _ = this.update(cx, |app, cx| app.toast(error.to_string(), true, cx));
            }
            _ => {}
        })
        .detach();
    }

    pub fn change_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.connection = None;
        self.node_move = None;
        self.pan_start = None;
        self.notice = None;
        if view == View::Python {
            self.select_code_file(self.file, cx);
        }
        cx.notify();
    }

    pub fn select_code_file(&mut self, file: &'static str, cx: &mut Context<Self>) {
        self.file = file;
        let workflow = file == "workflow.json";
        let revision = workflow.then(|| (self.workflow.id.clone(), self.workflow.revision));
        if workflow && self.code_revision != revision {
            self.code_revision = revision.clone();
            self.code_previews.remove(file);
        }
        if self.code_previews.contains_key(file) {
            cx.notify();
            return;
        }
        self.code_previews.insert(file, None);
        let snapshot = workflow.then(|| self.workflow.clone());
        cx.spawn(async move |this, cx| {
            let preview = cx
                .background_executor()
                .spawn(async move { Arc::new(CodePreview::load(file, snapshot)) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if !workflow || app.code_revision == revision {
                    app.code_previews.insert(file, Some(preview));
                    if app.view == View::Python && app.file == file {
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn selected_run(&self) -> Option<&Run> {
        self.selected_run
            .as_ref()
            .and_then(|id| self.runs.iter().find(|run| &run.id == id))
    }
}

impl Drop for Studio {
    fn drop(&mut self) {
        if let Some((_, flag)) = &self.active {
            flag.store(true, Ordering::Relaxed);
        }
        self.lock.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px};

    #[test]
    fn node_drag_keeps_the_grab_offset_at_zoom() {
        let mut drag = NodeMove {
            id: "start".into(),
            original: (12., 34.),
            pointer: point(px(100.), px(120.)),
            preview: None,
        };
        assert!(!drag.update(point(px(102.), px(120.)), 0.5));
        assert_eq!(drag.preview, None);
        assert!(drag.update(point(px(115.), px(111.)), 0.5));
        assert_eq!(drag.preview, Some((42., 16.)));
        assert!(drag.update(point(px(100.), px(120.)), 0.5));
        assert_eq!(drag.preview, Some(drag.original));
    }
}
