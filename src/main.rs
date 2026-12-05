mod app;
mod assets;
mod code;
mod ui;
mod wires;

use anyhow::{Context as _, Result, ensure};
use app::Studio;
use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, actions,
    point, px, size,
};
use gpui_component::{
    Root,
    theme::{Theme, ThemeMode},
};
use langgraph_builder::{
    APP_ID,
    model::{DEFAULT_QUESTION, Workflow},
    runtime,
    store::{Event, Run, Store},
};
use std::{
    borrow::Cow,
    env, fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

actions!(langgraph_builder, [Quit]);

fn lock_data(dir: &Path) -> Result<fs::File> {
    fs::create_dir_all(dir)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("studio.lock"))?;
    file.try_lock().context(
        "Could not lock the data directory. Close another LangGraph Builder instance using it.",
    )?;
    Ok(file)
}

fn consume_worker(store: &mut Store, run: &Run, resume: Option<bool>) -> Result<Vec<Event>> {
    let worker = runtime::spawn(
        run.clone(),
        store.dir.clone(),
        resume,
        runtime::Credentials::default(),
    );
    let mut collected = Vec::new();
    while let Ok(event) = worker.events.recv_blocking() {
        store.append(&run.id, &event)?;
        if event.kind == "failed" {
            anyhow::bail!("{}", event.message);
        }
        collected.push(event);
    }
    Ok(collected)
}

fn smoke(dir: &Path) -> Result<()> {
    let _lock = lock_data(dir)?;
    let work = dir.join("workspace");
    fs::create_dir_all(&work)?;
    let mut store = Store::open(dir)?;
    let mut workflow = Workflow::template(true);
    store.save(&mut workflow)?;
    ensure!(
        workflow.remove("start").is_err(),
        "Start protection failed."
    );
    let run = store.create_run(&workflow, DEFAULT_QUESTION.into(), work.clone())?;
    let started = consume_worker(&mut store, &run, None)?;
    ensure!(
        started
            .last()
            .is_some_and(|event| event.kind == "approval_required"),
        "Template should pause for approval."
    );
    drop(store);
    let mut store = Store::open(dir)?;
    let paused = store
        .runs(&workflow.id)?
        .into_iter()
        .find(|entry| entry.id == run.id)
        .context("Could not reopen the paused run.")?;
    ensure!(
        paused.status == "waiting",
        "The approval checkpoint was not persisted."
    );
    store.resume(&paused.id)?;
    let approved = consume_worker(&mut store, &paused, Some(true))?;
    let answer = approved
        .last()
        .and_then(|event| event.data.get("answer"))
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    ensure!(
        answer.contains("max_attempts=1"),
        "The approved run did not produce a source-backed answer."
    );
    let denied = store.create_run(&workflow, DEFAULT_QUESTION.into(), work.clone())?;
    consume_worker(&mut store, &denied, None)?;
    store.resume(&denied.id)?;
    let declined = consume_worker(&mut store, &denied, Some(false))?;
    ensure!(
        declined
            .last()
            .and_then(|event| event.data.get("answer"))
            .and_then(|v| v.as_str())
            .is_some_and(|s| s.contains("declined")),
        "The denial route was not followed."
    );
    let docs = store.create_run(&workflow, "How can I save checkpoint data?".into(), work)?;
    let docs_events = consume_worker(&mut store, &docs, None)?;
    ensure!(
        docs_events
            .last()
            .is_some_and(|event| event.kind == "completed"),
        "The docs route did not complete."
    );
    let zip = dir.join("support-triage.zip");
    runtime::export(&workflow, &zip)?;
    println!(
        "Verified SQLite reopen, protected Start, LangGraph approval/resume and denial, docs route, and Python export."
    );
    println!("{}", zip.display());
    Ok(())
}

fn launch() -> Result<()> {
    #[cfg(target_os = "windows")]
    configure_windows_app_id()?;
    let data = runtime::data_dir()?;
    let lock = lock_data(&data)?;
    let mut store = Store::open(&data)?;
    store.recover_interrupted()?;
    let mut workflows = store.workflows()?;
    if workflows.is_empty() {
        let mut sample = Workflow::template(true);
        store.save(&mut sample)?;
        workflows.push(sample);
    }
    let workspace = data.join("workspace");
    fs::create_dir_all(&workspace)?;
    Application::new()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            code::register_languages();
            Theme::change(ThemeMode::Light, None, cx);
            let _ = cx
                .text_system()
                .add_fonts(vec![Cow::Borrowed(include_bytes!("../assets/Inter.ttf"))]);
            cx.bind_keys([gpui::KeyBinding::new(
                if cfg!(target_os = "macos") {
                    "cmd-q"
                } else {
                    "ctrl-q"
                },
                Quit,
                None,
            )]);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1360.), px(870.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(920.), px(620.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("LangGraph Builder".into()),
                        appears_transparent: cfg!(target_os = "macos"),
                        traffic_light_position: Some(point(px(10.), px(18.))),
                    }),
                    app_id: Some(APP_ID.into()),
                    focus: true,
                    ..Default::default()
                },
                move |window, cx| {
                    let view =
                        cx.new(|cx| Studio::new(store, workflows, workspace, lock, window, cx));
                    cx.new(|cx| Root::new(view, window, cx))
                },
            )
            .expect("open the LangGraph Builder window");
            cx.activate(true);
        });
    Ok(())
}

#[cfg(target_os = "windows")]
fn configure_windows_app_id() -> Result<()> {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }
    let id: Vec<_> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
    let result = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    ensure!(
        result >= 0,
        "Could not set Windows app identity ({result:#x})."
    );
    Ok(())
}

fn main() {
    let mut args = env::args_os().skip(1);
    let result = if args.next().as_deref() == Some(std::ffi::OsStr::new("--smoke-test")) {
        let path = args.next().map(PathBuf::from).unwrap_or_else(|| {
            env::temp_dir().join(format!("langgraph-builder-smoke-{}", Uuid::new_v4()))
        });
        smoke(&path)
    } else {
        launch()
    };
    if let Err(error) = result {
        eprintln!("LangGraph Builder: {error:#}");
        std::process::exit(1);
    }
}
