# LangGraph Builder implementation plan

1. Build the GPUI workspace from the prototype. Keep the floating navigation and node library, give the graph a large canvas, and expose node settings in the inspector.
2. Define a versioned workflow model and seed the Support triage template on first launch. Protect the one Start node in model operations, persistence, and execution. Save graph edits and run history to SQLite.
3. Add node creation and dragging, labeled connections, graph validation, and settings for agents and scoped tools. Allow incomplete drafts to be saved.
4. Run immutable workflow snapshots in a separate Python LangGraph worker. Stream node events to the Runs view, checkpoint approvals in SQLite, and resume using the same thread.
5. Export an editable Python project with the same graph builder, spec, dependency lockfile, and standalone command. Verify a template run, approval/resume, rejected invalid graphs, and the exported project.

## Next for engineering teams

1. Add Git-backed projects with stable workflow files and a headless CLI for validation and fixture-based runs. Make graph diffs reviewable alongside the code they invoke.
2. Add run comparisons, per-node latency and token usage, and replay with recorded tool outputs. Cover expected answers, citations, branch decisions, and denied approvals in CI.
3. Add environment-specific connections backed by Keychain or a secrets manager, authenticated MCP transports, and an OS-isolated runner for shared Python and tools.
4. Add a persistent document index with incremental reindexing and citation checks. Evaluate embeddings against keyword search on the team’s documents before making semantic retrieval the default.
