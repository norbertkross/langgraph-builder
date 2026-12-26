# Make this project runnable in LangGraph Builder

Inspect this repository, its README, test commands and existing orchestration. Keep my language, framework, model provider and package manager. Ask me for the intended task and success criteria if they are unclear. Propose the smallest useful workflow, then implement and test it.

## Deliverables

- Add a `workflow.json` at the project root and put any Python adapters in `nodes/<node_id>.py`. Keep business logic in the original stack. I will import the manifest and choose the project root as the workspace.
- Expose each meaningful stage as a separate node so I can inspect its output and identify failures. Include a verification step. Explain each node's inputs, action and expected output in `instructions`. Implement the action in code or a supported tool.
- Document the exact setup, service startup commands, a sample run brief, expected trace and a reproducible failing case. Describe required permissions. Keep secrets, environment files and machine-specific paths out of the manifest, logs and returned state.

## Manifest contract

Use this working shape as a starting point. Replace the example with real project steps.

```json
{
  "schema_version": 1, "id": "project_check", "revision": 0, "title": "Project check",
  "nodes": [
    {"id":"start","kind":"start","title":"Start","x":300,"y":0},
    {"id":"check","kind":"python","title":"Check brief","x":300,"y":120,"argument":"summarize","instructions":"Reject empty input and report the brief length.","python_file":"nodes/check.py"},
    {"id":"end","kind":"end","title":"End","x":300,"y":240}
  ],
  "edges": [
    {"from":"start","port":"next","to":"check"},
    {"from":"check","port":"next","to":"end"}
  ]
}
```

Example `nodes/check.py`:

```python
def run(state):
    brief = state["question"].strip()
    if not brief:
        raise ValueError("Provide a task description")
    return {"answer": f"Received {len(brief)} characters"}
```

- Use exactly one Start with id `start`. Use unique IDs of 1–70 ASCII letters, digits or underscores. Include coordinates and a nonempty argument for every intermediate node. Connect every output exactly once. All nodes must be reachable from Start and able to reach End. End has no outputs.
- Use `next` for ordinary actions. For `conditional` use the search phrase in `argument` and wire both `true` and `false`. For `approval` set a question and wire `approved` and `denied`. Include approval before irreversible actions.
- For an existing service, prefer an MCP tool over Streamable HTTP. Use kind `mcp`, its URL in `argument` and the tool name followed by a newline and a JSON object in `instructions`. Document which service to start. For a local CLI use a short standard-library Python adapter with a fixed executable, validated arguments, a timeout and checked exit status. Never interpolate the brief into a shell command.
- Python runs after approval with the workspace as cwd, an isolated interpreter, minimal PATH and a 15-second limit. Use a workspace-relative executable or a configured local service for other runtimes. Keep code under 16 KiB and JSON output under 64 KiB. For long tasks split submission and status checks. Return a dict with string fields such as `answer` or `route`, or up to 20 strings each in `context` and `citations`. Preserve earlier context when appending. Raise useful sanitized errors on failure.
- Verify every path, port and adapter. Run the project's tests and exercise the workflow on safe sample data. Distinguish checks you executed from steps I still need to run in Builder. Show me how to inspect the trace, fix one node, rerun, and schedule it if appropriate. Mention any opaque service internals that require separate instrumentation.

Reference implementation and complete example: https://github.com/norbertkross/langgraph-builder/tree/main/examples/catalog-migration
