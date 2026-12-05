use crate::{
    model::{MAX_PYTHON_BYTES, Node, Workflow},
    store::{Event, Run},
};
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const GRAPH_PY: &str = include_str!("../runtime/graph.py");
pub const RUN_PY: &str = include_str!("../runtime/run.py");
pub const PYPROJECT: &str = include_str!("../runtime/pyproject.toml");
pub const LOCKFILE: &str = include_str!("../runtime/uv.lock");

const RUNTIME_FILES: [(&str, &str); 4] = [
    ("graph.py", GRAPH_PY),
    ("run.py", RUN_PY),
    ("pyproject.toml", PYPROJECT),
    ("uv.lock", LOCKFILE),
];
const MAX_WORKFLOW_BYTES: usize = 8_000_000;
const MAX_SAVED_WORKFLOW_BYTES: usize = 6_000_000;

pub fn portable_spec(flow: &Workflow) -> Result<Value> {
    let mut spec = serde_json::to_value(flow)?;
    for (node, portable) in flow
        .nodes
        .iter()
        .zip(spec["nodes"].as_array_mut().expect("serialized nodes"))
    {
        if !node.python.is_empty() {
            portable
                .as_object_mut()
                .expect("serialized node")
                .remove("python");
            portable["python_file"] = format!("nodes/{}.py", node.id).into();
        }
    }
    Ok(spec)
}

fn read_bounded(reader: impl Read, limit: usize, name: &str) -> Result<String> {
    let mut contents = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut contents)?;
    ensure!(
        contents.len() <= limit,
        "{name} exceeds the import size limit."
    );
    String::from_utf8(contents).with_context(|| format!("{name} must contain UTF-8 text."))
}

fn decode_workflow(
    spec: &str,
    mut read_python: impl FnMut(&str) -> Result<String>,
) -> Result<Workflow> {
    let json: Value = serde_json::from_str(spec).context("Could not read workflow.json.")?;
    let mut workflow: Workflow =
        serde_json::from_value(json.clone()).context("Invalid workflow definition.")?;
    workflow.validate_structure()?;
    for (node, raw) in workflow
        .nodes
        .iter_mut()
        .zip(json["nodes"].as_array().expect("decoded nodes"))
    {
        if let Some(reference) = raw.get("python_file") {
            let expected = format!("nodes/{}.py", node.id);
            ensure!(
                reference.as_str() == Some(expected.as_str())
                    && node.python.is_empty()
                    && node.kind.allows_python(),
                "Use {expected} as the only Python source for {}.",
                node.title
            );
            node.python = read_python(&expected)?;
            ensure!(!node.python.trim().is_empty(), "{expected} is empty.");
        }
    }
    workflow.validate_structure()?;
    ensure!(
        serde_json::to_vec(&workflow)?.len() <= MAX_SAVED_WORKFLOW_BYTES,
        "Imported workflow exceeds the saved workflow size limit."
    );
    Ok(workflow)
}

pub fn import_workflow(path: &Path) -> Result<Workflow> {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    ensure!(
        path.is_file(),
        "Choose a workflow JSON file or exported ZIP."
    );
    let workflow = if extension.eq_ignore_ascii_case("zip") {
        let input = fs::File::open(path)?;
        ensure!(
            input.metadata()?.len() <= 64 * 1024 * 1024,
            "Workflow ZIP exceeds 64 MiB."
        );
        let mut archive = ZipArchive::new(input).context("Could not open the workflow ZIP.")?;
        ensure!(archive.len() <= 1024, "Workflow ZIP has too many files.");
        let mut entry = |name: &str, limit| {
            let file = archive
                .by_name(name)
                .with_context(|| format!("The ZIP needs {name} at its root."))?;
            ensure!(
                file.is_file() && !file.is_symlink(),
                "{name} must be a regular file."
            );
            read_bounded(file, limit, name)
        };
        let json = entry("workflow.json", MAX_WORKFLOW_BYTES)?;
        decode_workflow(&json, |name| entry(name, MAX_PYTHON_BYTES))?
    } else {
        ensure!(
            extension.eq_ignore_ascii_case("json"),
            "Choose a workflow JSON file or exported ZIP."
        );
        let path = path.canonicalize()?;
        let root = path
            .parent()
            .context("Could not locate the workflow folder.")?;
        let json = read_bounded(fs::File::open(&path)?, MAX_WORKFLOW_BYTES, "workflow.json")?;
        decode_workflow(&json, |name| {
            let source = root
                .join(name)
                .canonicalize()
                .with_context(|| format!("Missing {name}."))?;
            ensure!(
                source.starts_with(root) && source.is_file(),
                "{name} must be inside the workflow folder."
            );
            read_bounded(fs::File::open(source)?, MAX_PYTHON_BYTES, name)
        })?
    };
    Ok(workflow)
}

pub fn data_dir() -> Result<PathBuf> {
    if let Some(directory) = env::var_os("LANGGRAPH_BUILDER_DATA_DIR") {
        return Ok(env::current_dir()?.join(directory));
    }
    if cfg!(target_os = "windows") {
        let base = env::var_os("LOCALAPPDATA").context("Could not locate Local AppData.")?;
        return Ok(PathBuf::from(base).join("LangGraph Builder"));
    }
    let home = PathBuf::from(env::var_os("HOME").context("Could not locate the home directory.")?);
    if cfg!(target_os = "macos") {
        return Ok(home.join("Library/Application Support/LangGraph Builder"));
    }
    Ok(env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"))
        .join("langgraph-builder"))
}

fn executable_uv() -> Result<PathBuf> {
    let name = if cfg!(target_os = "windows") {
        "uv.exe"
    } else {
        "uv"
    };
    let mut candidates = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|path| path.join(name))
        .collect::<Vec<_>>();
    if let Some(home) = env::var_os(if cfg!(target_os = "windows") {
        "USERPROFILE"
    } else {
        "HOME"
    }) {
        candidates.push(PathBuf::from(home).join(".local/bin").join(name));
    }
    candidates.extend([
        PathBuf::from("/opt/homebrew/bin/uv"),
        PathBuf::from("/usr/local/bin/uv"),
    ]);
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .context("Install uv from https://docs.astral.sh/uv/ before running a workflow.")
}

fn install_worker(dir: &Path) -> Result<PathBuf> {
    let runtime = dir.join("runtime");
    fs::create_dir_all(&runtime)?;
    for (name, contents) in RUNTIME_FILES {
        let target = runtime.join(name);
        if fs::read_to_string(&target).as_deref().ok() != Some(contents) {
            let temp = runtime.join(format!(".{name}-{}", Uuid::new_v4()));
            fs::write(&temp, contents)?;
            let result = fs::rename(&temp, &target);
            if result.is_err() {
                let _ = fs::remove_file(&temp);
            }
            result?;
        }
    }
    Ok(runtime)
}

pub struct Worker {
    pub events: Receiver<Event>,
    pub cancelled: Arc<AtomicBool>,
}

#[derive(Default, Serialize)]
pub struct Credentials {
    pub openai: Option<String>,
    pub compatible: HashMap<String, String>,
}

pub fn spawn(run: Run, data: PathBuf, resume: Option<bool>, credentials: Credentials) -> Worker {
    let request = json!({
        "run_id":run.id, "workflow":run.snapshot, "workspace":run.workspace,
        "question":run.question, "resume":resume, "checkpoint":data.join("checkpoints.sqlite3"),
        "credentials":credentials,
    });
    spawn_request(data, request, credentials)
}

pub fn probe(node: Node, discover: bool, data: PathBuf, credentials: Credentials) -> Worker {
    let request = json!({"probe":node,"discover":discover,"credentials":credentials});
    spawn_request(data, request, credentials)
}

fn spawn_request(data: PathBuf, request: Value, credentials: Credentials) -> Worker {
    let (tx, events) = async_channel::unbounded();
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    thread::spawn(move || {
        if let Err(error) = execute(&data, request, credentials, flag, &tx) {
            let _ = tx.send_blocking(Event::new("failed", error.to_string()));
        }
    });
    Worker { events, cancelled }
}

fn terminate(child: &mut Child) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(child.id()) {
        // The child was started as its own process group. Terminate nested tool processes too.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn execute(
    data: &Path,
    request: Value,
    credentials: Credentials,
    cancelled: Arc<AtomicBool>,
    events: &Sender<Event>,
) -> Result<()> {
    if cancelled.load(Ordering::Relaxed) {
        let _ = events.send_blocking(Event::new("cancelled", "Run stopped."));
        return Ok(());
    }
    let runtime = install_worker(data)?;
    let uv = executable_uv()?;
    let python_path = runtime.join("run.py");
    let mut command = Command::new(uv);
    command
        .arg("run")
        .arg("--project")
        .arg(&runtime)
        .args(["--locked", "--python", "3.13", "python", "-u"])
        .arg(python_path)
        .arg("--stdio")
        .current_dir(&runtime)
        .env_remove("VIRTUAL_ENV")
        .env_remove("UV_PROJECT_ENVIRONMENT")
        .env_remove("LANGSMITH_TRACING")
        .env_remove("LANGCHAIN_TRACING")
        .env_remove("LANGCHAIN_TRACING_V2")
        .env("LANGGRAPH_STRICT_MSGPACK", "true")
        .env("PYTHONUNBUFFERED", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    let mut child = command
        .spawn()
        .context("Could not start the Python runtime.")?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let request_writer = thread::spawn(move || {
        serde_json::to_writer(&mut stdin, &request)?;
        writeln!(stdin)?;
        Ok::<_, anyhow::Error>(())
    });
    let worker_events = events.clone();
    let parsed = thread::spawn(move || {
        let mut terminal = false;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(event) = serde_json::from_str::<Event>(&line) {
                if event.status().is_some() {
                    terminal = true;
                }
                let _ = worker_events.send_blocking(event);
            }
        }
        terminal
    });
    let logs = thread::spawn(move || {
        let mut last = String::new();
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                last = line.chars().take(350).collect();
            }
        }
        last
    });
    let started = Instant::now();
    let mut timed_out = false;
    let mut was_cancelled = false;
    let outcome = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if cancelled.load(Ordering::Relaxed) {
            was_cancelled = true;
            terminate(&mut child);
            break None;
        }
        if started.elapsed() > Duration::from_secs(480) {
            timed_out = true;
            terminate(&mut child);
            break None;
        }
        thread::sleep(Duration::from_millis(40));
    };
    let request_result = request_writer.join().ok().and_then(Result::err);
    let emitted_terminal = parsed.join().unwrap_or(false);
    let mut diagnostics = logs.join().unwrap_or_default();
    let inherited = ["OPENAI_API_KEY", "LANGGRAPH_COMPATIBLE_API_KEY"]
        .into_iter()
        .filter_map(|name| env::var(name).ok());
    for secret in credentials
        .openai
        .into_iter()
        .chain(credentials.compatible.into_values())
        .chain(inherited)
        .filter(|s| !s.is_empty())
    {
        diagnostics = diagnostics.replace(&secret, "[redacted]");
    }
    if emitted_terminal {
        return Ok(());
    }
    if was_cancelled {
        let _ = events.send_blocking(Event::new("cancelled", "Run stopped."));
    } else if timed_out {
        let _ = events.send_blocking(Event::new(
            "failed",
            "The local worker exceeded the eight-minute limit.",
        ));
    } else {
        let message = if !diagnostics.is_empty() {
            format!("The local worker exited. {diagnostics}")
        } else if let Some(error) = request_result {
            format!("The local worker could not read the workflow. {error}")
        } else {
            format!(
                "The local worker ended without a result ({}).",
                outcome.unwrap()
            )
        };
        let _ = events.send_blocking(Event::new("failed", message));
    }
    Ok(())
}

pub fn export(flow: &Workflow, destination: &Path) -> Result<()> {
    flow.validate_run()?;
    ensure!(
        serde_json::to_vec(flow)?.len() <= MAX_SAVED_WORKFLOW_BYTES,
        "Workflow exceeds the export size limit."
    );
    let path = destination.with_extension("zip");
    ensure!(
        !path.exists(),
        "Choose a new name to avoid replacing an existing export."
    );
    let parent = path.parent().context("Choose an export directory.")?;
    let temp = parent.join(format!(".langgraph-export-{}.zip", Uuid::new_v4()));
    let result = (|| {
        let mut archive = ZipWriter::new(fs::File::create_new(&temp)?);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, text) in RUNTIME_FILES {
            archive.start_file(name, options)?;
            archive.write_all(text.as_bytes())?;
        }
        for node in &flow.nodes {
            if node.python.is_empty() {
                continue;
            }
            let name = format!("nodes/{}.py", node.id);
            archive.start_file(&name, options)?;
            archive.write_all(node.python.as_bytes())?;
        }
        archive.start_file("workflow.json", options)?;
        serde_json::to_writer_pretty(&mut archive, &portable_spec(flow)?)?;
        archive.start_file("README.md", options)?;
        archive.write_all(b"# Exported LangGraph workflow\n\nInstall uv, then run the workflow.\n\n```sh\nuv run --locked python run.py --input 'How do I disable retries for a workflow?'\n```\n\nWhen an approval is required, copy the event's run_id and resume:\n\n```sh\nuv run --locked python run.py --run-id YOUR_RUN_ID --approve yes\n```\n\nUse --approve no to decline. Checkpoints are stored in SQLite. Use --workspace PATH to grant scoped local file access and set OPENAI_API_KEY or LANGGRAPH_COMPATIBLE_API_KEY for the configured provider. Ollama uses the configured local URL and installed model. Edit workflow.json for graph and model settings. Edit nodes/<id>.py for custom Python. Repack the project with workflow.json at the ZIP root or select the extracted workflow.json in Import workflow. The desktop uses its bundled runtime when opening the workflow. Custom Python needs approval and runs with your OS permissions.\n")?;
        archive.finish()?.sync_all()?;
        // A hard link publishes the completed archive atomically without replacing a file.
        fs::hard_link(&temp, &path)?;
        Ok::<_, anyhow::Error>(())
    })();
    let _ = fs::remove_file(&temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_legacy_json_and_round_trips_an_edited_python_export() -> Result<()> {
        let temp = env::temp_dir().join(format!("langgraph-roundtrip-{}", Uuid::new_v4()));
        fs::create_dir_all(temp.join("nodes"))?;
        let mut flow = Workflow::template(false);
        let code = "def run(state):\n    return {'answer': 'before'}\n";
        flow.node_mut("answer").unwrap().python = code.into();
        let legacy = temp.join("legacy.json");
        fs::write(&legacy, serde_json::to_vec(&flow)?)?;
        assert_eq!(
            import_workflow(&legacy)?.node("answer").unwrap().python,
            code
        );

        let archive = temp.join("export.zip");
        export(&flow, &archive)?;
        assert_eq!(
            import_workflow(&archive)?.node("answer").unwrap().python,
            code
        );
        let mut zip = ZipArchive::new(fs::File::open(&archive)?)?;
        let original = read_bounded(
            zip.by_name("workflow.json")?,
            MAX_WORKFLOW_BYTES,
            "workflow.json",
        )?;
        let mut manifest: Value = serde_json::from_str(&original)?;
        manifest["title"] = "Edited outside the app".into();
        let answer = manifest["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == "answer")
            .unwrap();
        assert_eq!(answer["python_file"], "nodes/answer.py");
        assert!(answer.get("python").is_none());
        let spec = temp.join("workflow.json");
        let edited = "def run(state):\n    return {'answer': 'edited'}\n";
        fs::write(temp.join("nodes/answer.py"), edited)?;
        fs::write(&spec, serde_json::to_vec(&manifest)?)?;
        let imported = import_workflow(&spec)?;
        assert_eq!(imported.title, "Edited outside the app");
        assert_eq!(imported.node("answer").unwrap().python, edited);
        assert_eq!(imported.edges, flow.edges);

        let invalid = original.replace("nodes/answer.py", "../answer.py");
        fs::write(&spec, invalid)?;
        assert!(import_workflow(&spec).is_err());
        drop(zip);
        fs::remove_dir_all(temp)?;
        Ok(())
    }
}
