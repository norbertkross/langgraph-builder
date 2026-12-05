# LangGraph Builder

[![CI](https://github.com/norbertkross/langgraph-builder/actions/workflows/ci.yml/badge.svg)](https://github.com/norbertkross/langgraph-builder/actions/workflows/ci.yml)

Build, run, and inspect LangGraph workflows in a native desktop editor. Connect nodes on a canvas, configure them in the Inspector, and trace each run through approvals, tool calls, and outputs.

![Support triage workflow in the Builder with its Inspector open](docs/screenshots/builder.png)

## Quick start on macOS

Install the Xcode Command Line Tools (`xcode-select --install`), [Rust](https://rustup.rs/) 1.96 or newer, and [uv](https://docs.astral.sh/uv/getting-started/installation/).

```sh
git clone https://github.com/norbertkross/langgraph-builder.git
cd langgraph-builder
cargo run --locked
```

1. Open **Support triage** and click the play button.
2. Enter *How can I save graph checkpoints?* in the run brief and click **Run locally**.
3. Open **Runs** to see the route, retrieval results, and final answer.

The first run downloads the locked Python 3.13 environment. The included template runs without a model key. The default brief exercises the approval and resume path.

For a Finder-launchable app, run `./scripts/build-macos-app.sh` and open `dist/LangGraph Builder.app`. macOS is the verified platform for this release setup.

## What you can build

- Branch on a phrase or a model decision, and pause for human approval.
- Read workspace files, search local documents, call Streamable HTTP MCP tools, or run approved terminal presets.
- Configure OpenAI, Ollama, or an OpenAI-compatible chat endpoint. Add custom Python for steps that need application-specific logic.
- Import the [catalog migration example](examples/catalog-migration/README.md) to see a complete workflow with a plan, two workers, and a test stage.

![Catalog migration run trace showing an approved MCP call and passing tests](docs/screenshots/runs.png)

## Export, edit, and import

**Python → Export ZIP** builds a standalone Python project. Edit `workflow.json` for the graph and its settings, or `nodes/<node-id>.py` for a custom Python step. Select **Projects → Import workflow** and choose the extracted manifest or an edited ZIP with `workflow.json` at its root.

Import creates a new editable project and preserves the original project and its run history. Choose the relevant workspace and model credentials in **Run setup**. Changes to the exported runtime files apply when you run that Python project independently.

![Syntax-highlighted Python runtime preview with export and import controls](docs/screenshots/python.png)

## Local data and permissions

Projects and run history are stored in local SQLite databases. Set `LANGGRAPH_BUILDER_DATA_DIR` to use an isolated data directory. API keys entered in the app are session-only and excluded from exports.

Custom node Python runs after approval with your operating-system permissions. Review imported scripts before approving them. Configured model and MCP endpoints receive the data their nodes send.

## Develop

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run --project runtime --locked --python 3.13 python -m unittest discover -s runtime
cargo run --locked -- --smoke-test
```

See the [release guide](RELEASING.md) for build, signing, and platform details. The app is licensed under [MIT](LICENSE). The bundled Inter font has its own [license](assets/Inter-OFL.txt).
