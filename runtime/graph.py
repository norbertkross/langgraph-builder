"""Compile the editor's workflow format into a LangGraph StateGraph."""
from __future__ import annotations

import asyncio
from contextlib import asynccontextmanager
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from typing import TypedDict
from urllib.parse import urlsplit

from langgraph.config import get_stream_writer
from langgraph.graph import END, START, StateGraph
from langgraph.types import interrupt

PORTS = {
    "start": ("next",), "triage": ("docs", "repo"), "conditional": ("true", "false"),
    "approval": ("approved", "denied"), "end": (), "agent": ("next",),
    "retrieval": ("next",), "mcp": ("next",), "files": ("next",), "terminal": ("next",),
    "skill": ("next",), "python": ("next",), "subgraph": ("next",),
}
DEMO_DOCS = {
    "docs/workflows/retries.md": (
        "LangGraph workflows configure retries on individual nodes. To disable retries for a node, omit retry_policy "
        "when calling add_node, or set RetryPolicy(max_attempts=1) to run once without retries."
    ),
    "docs/workflows/checkpoints.md": (
        "Compile the graph with a checkpointer to save its state. Pass a thread ID in the configurable options "
        "to resume a workflow after an approval."
    ),
    "docs/workflows/tools.md": (
        "The graph can fetch local documentation or call a configured MCP tool. "
        "Tool access is decided by the workflow's nodes and human approval."
    ),
}
COMMANDS = {
    "pwd": ["pwd"],
    "ls": ["ls", "-la"],
    "git status": [
        "git", "-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null",
        "status", "--short", "--ignore-submodules=all",
    ],
}
OLLAMA_URL = "http://127.0.0.1:11434/v1"
PYTHON_EXCLUDED = {"start", "end", "approval", "subgraph"}
STATE_FIELDS = {"question", "context", "citations", "route", "answer", "skill"}
PYTHON_RUNNER = """
import contextlib
import json
import sys

payload = json.load(sys.stdin)
try:
    scope = {}
    with contextlib.redirect_stdout(sys.stderr):
        exec(compile(payload["code"], "<node Python>", "exec"), scope)
        if not callable(scope.get("run")):
            raise ValueError("Define a run(state) function.")
        result = scope["run"](payload["state"])
    print(json.dumps({"result": result}, allow_nan=False))
except Exception as error:
    print(json.dumps({"error": f"{type(error).__name__}: {str(error)[:500]}"}))
"""


class State(TypedDict, total=False):
    question: str
    context: list[str]
    citations: list[str]
    route: str
    approved: bool
    answer: str
    skill: str


def validate(spec):
    if spec.get("schema_version") != 1:
        raise ValueError("Unsupported workflow format.")
    records = spec["nodes"]
    nodes = {node["id"]: node for node in records}
    if (
        len(nodes) != len(records) or len(nodes) > 250 or nodes.get("start", {}).get("kind") != "start"
        or sum(node["kind"] == "start" for node in records) != 1
    ):
        raise ValueError("The workflow must have exactly one Start and unique node IDs.")
    edges = {node_id: {} for node_id in nodes}
    for node_id, node in nodes.items():
        if not re.fullmatch(r"[a-zA-Z0-9_]{1,70}", node_id) or node["kind"] not in PORTS:
            raise ValueError("Invalid node ID or type.")
        script = node.get("python", "")
        if script and (node["kind"] in PYTHON_EXCLUDED or len(script.encode()) > 16_384):
            raise ValueError(f"{node['title']} has invalid node Python.")
        # Prefixing all LangGraph node IDs prevents collisions with its reserved names.
        if node["kind"] == "triage" and (node.get("model") or {}).get("provider", "offline") != "offline":
            if not node["model"].get("model_id", "").strip():
                raise ValueError(f"{node['title']} needs a model ID.")
        elif node["kind"] not in ("start", "end") and not node.get("argument", "").strip():
            raise ValueError(f"{node['title']} needs a setting.")
    for edge in spec["edges"]:
        source, port, target = edge["from"], edge["port"], edge["to"]
        if (source not in nodes or target not in nodes or target == "start"
                or port not in PORTS[nodes[source]["kind"]] or port in edges[source]):
            raise ValueError("The graph contains an invalid connection.")
        edges[source][port] = target
    seen = set()
    pending = ["start"]
    while pending:
        node_id = pending.pop()
        if node_id in seen:
            continue
        seen.add(node_id)
        if set(edges[node_id]) != set(PORTS[nodes[node_id]["kind"]]):
            raise ValueError(f"{nodes[node_id]['title']} has an unconnected output.")
        pending.extend(edges[node_id].values())
    endings = {node_id for node_id, node in nodes.items() if node["kind"] == "end"}
    if seen != set(nodes) or not (seen & endings):
        raise ValueError("Every node must be reachable from Start, which must lead to an End.")
    finishing = set(endings)
    while True:
        added = {source for source in nodes if any(target in finishing for target in edges[source].values())}
        if added <= finishing:
            break
        finishing.update(added)
    if finishing != set(nodes):
        raise ValueError("Every node must have a path to End.")
    return nodes, edges


def workspace_path(root: Path, relative: str) -> Path:
    path = Path(relative).expanduser()
    if path.is_absolute():
        raise ValueError("Use a path relative to the approved workspace.")
    candidate = (root / path).resolve()
    if not candidate.is_relative_to(root):
        raise ValueError("That path is outside the approved workspace.")
    return candidate


def read_text(path: Path, limit=262_144):
    if not path.is_file():
        raise ValueError(f"Not a regular file: {path.name}")
    with path.open("rb") as file:
        content = file.read(limit + 1)
    if len(content) > limit:
        raise ValueError(f"{path.name} exceeds the read limit of {limit} bytes.")
    return content.decode("utf-8")


def load_workflow(path: Path):
    path = path.resolve(strict=True)
    spec = json.loads(read_text(path, 8_000_000))
    for node in spec["nodes"]:
        if "python_file" not in node:
            continue
        node_id = node["id"]
        source = node.pop("python_file")
        if (not re.fullmatch(r"[a-zA-Z0-9_]{1,70}", node_id)
                or source != f"nodes/{node_id}.py" or node.get("python")
                or node["kind"] in PYTHON_EXCLUDED):
            raise ValueError(f"Invalid Python file reference for {node['title']}.")
        code = read_text(workspace_path(path.parent, source), 16_384)
        if not code.strip():
            raise ValueError(f"{source} is empty.")
        node["python"] = code
    return spec


def retrieval(root, directory, question):
    if directory == "fixture":
        documents = DEMO_DOCS.items()
    else:
        folder = workspace_path(root, directory)
        if not folder.is_dir():
            raise ValueError("Select an existing document directory inside the workspace.")
        found = {}
        for parent, folders, names in os.walk(folder, followlinks=False):
            folders[:] = sorted(d for d in folders if not d.startswith("."))
            for name in sorted(names):
                if len(found) >= 100:
                    break
                path = (Path(parent) / name).resolve()
                if path.is_relative_to(root) and path.suffix.lower() in {".txt", ".md", ".rst"}:
                    try:
                        found[path.relative_to(root).as_posix()] = read_text(path, 128_000)
                    except (OSError, UnicodeError, ValueError):
                        continue
            if len(found) >= 100:
                break
        documents = found.items()
    words = set(re.findall(r"[a-zA-Z]{3,}", question.lower())) - {
        "how", "for", "the", "does", "can", "what", "and", "with", "you"
    }
    ranked = sorted(
        ((sum(str(text).lower().count(word) for word in words), name, text)
         for name, text in documents),
        key=lambda item: (-item[0], item[1]),
    )
    selected = [item for item in ranked if item[0] > 0][:3]
    return [text[:3000] for _, _, text in selected], [name for _, name, _ in selected]


def append_context(state, texts, sources=()):
    return {
        "context": (state.get("context", []) + list(texts))[-20:],
        "citations": list(dict.fromkeys(state.get("citations", []) + list(sources)))[-20:],
    }


def request_approval(node, message, **data):
    response = interrupt({"node": node["id"], "message": message, **data})
    if not isinstance(response, bool):
        raise ValueError("An approval decision must be true or false.")
    return response


def endpoint_url(value, *, loopback_only=False):
    url = value.strip().rstrip("/")
    try:
        parts = urlsplit(url)
        port = parts.port
    except ValueError:
        raise ValueError("Enter a valid server URL.") from None
    local = parts.hostname in ("localhost", "127.0.0.1", "::1")
    if (
        not parts.hostname or parts.username is not None or parts.query or parts.fragment
        or (loopback_only and not local)
        or (parts.scheme != "https" and not (parts.scheme == "http" and local))
        or port == 0
    ):
        expected = "a loopback URL" if loopback_only else "HTTPS or a loopback HTTP URL"
        raise ValueError(f"Use {expected}, without credentials, query parameters, or a fragment.")
    return url


def mcp_config(config, question=""):
    tool, _, encoded = config.strip().partition("\n")
    if not tool.strip():
        raise ValueError("Enter the MCP tool name.")
    try:
        arguments = json.loads(encoded) if encoded.strip() else {}
    except json.JSONDecodeError as error:
        raise ValueError(f"MCP arguments need valid JSON (line {error.lineno}, column {error.colno}).") from None
    if not isinstance(arguments, dict):
        raise ValueError("The MCP tool arguments must be a JSON object.")
    if not encoded.strip():
        arguments = {"query": question}
    arguments = {key: question if value == "{question}" else value for key, value in arguments.items()}
    return tool.strip(), arguments


@asynccontextmanager
async def mcp_session(url):
    from mcp import ClientSession
    from mcp.client.streamable_http import streamable_http_client

    url = endpoint_url(url)
    try:
        async with asyncio.timeout(35):
            async with streamable_http_client(url) as (reader, writer, _):
                async with ClientSession(reader, writer) as session:
                    await session.initialize()
                    yield session
    except (ExceptionGroup, TimeoutError):
        raise RuntimeError("MCP connection failed. Check the endpoint, authentication, and server logs.") from None


async def call_mcp(url, tool, arguments):
    async with mcp_session(url) as session:
        result = await session.call_tool(tool, arguments)
    if result.isError:
        raise RuntimeError(f"MCP tool {tool} returned an error.")
    texts = [item.text[:6000] for item in result.content if item.type == "text"][:8]
    if not texts and result.structuredContent is not None:
        texts = [json.dumps(result.structuredContent)[:6000]]
    return texts


async def probe_integration(node, credentials):
    if node["kind"] in ("agent", "triage"):
        provider, _, _ = model_settings(node, credentials)
        if provider == "offline":
            return "Offline extraction is ready."
        await agent_answer(node, {"question": "Reply with OK."}, credentials, probe=True)
        return f"Model {model_id(node)} responded."
    if node["kind"] == "mcp":
        if node.get("argument") == "fixture:repo.search":
            return "Built-in MCP fixture is ready."
        tool, _ = mcp_config(node.get("instructions", ""))
        found = []
        async with mcp_session(node["argument"]) as session:
            cursor = None
            for _ in range(20):
                page = await session.list_tools(cursor)
                found.extend(item.name for item in page.tools)
                if tool in found or page.nextCursor is None:
                    break
                cursor = page.nextCursor
        if tool not in found:
            available = ", ".join(found[:12]) or "none"
            raise ValueError(f"Tool {tool} was not listed. Available: {available}")
        return f"Connected. Tool {tool} is available."
    if node["kind"] == "python" and node.get("python"):
        validate_python(node["python"])
        return "Python compiled and defines run(state)."
    raise ValueError("This node does not have a connection to test.")


async def discover_models(node):
    from openai import AsyncOpenAI, APIConnectionError, APIStatusError

    if (node.get("model") or {}).get("provider") != "ollama":
        raise ValueError("Model discovery is available for Ollama.")
    _, url, key = model_settings({**node, "argument": "discover"}, {})
    try:
        async with AsyncOpenAI(base_url=url, api_key=key, timeout=8, max_retries=0) as client:
            page = await client.models.list()
    except APIConnectionError:
        raise RuntimeError("Could not reach Ollama. Start it and check the server URL.") from None
    except APIStatusError as error:
        raise RuntimeError(f"Ollama model discovery returned HTTP {error.status_code}. Check the server URL.") from None
    return sorted({model.id[:200] for model in page.data})[:50]


def offline_answer(state):
    context = state.get("context", [])
    if context:
        answer = context[0][:1500]
    elif state.get("approved") is False:
        answer = "Repository search was declined. No repository content was read."
    else:
        answer = "No source text is available. Add a Retrieval or Workspace files node to ground the answer, or choose a model."
    citations = state.get("citations", [])
    if citations:
        answer += "\n\nSources: " + ", ".join(citations)
    return answer


def model_id(node):
    return ((node.get("model") or {}).get("model_id") or node["argument"]).removeprefix("openai:").strip()


def model_settings(node, credentials):
    settings = node.get("model") or {}
    name = model_id(node)
    provider = settings.get("provider", "offline" if name == "local:extract" or node["kind"] == "triage" else "openai")
    session = credentials or {}
    if provider == "offline":
        return provider, "", ""
    if not name:
        raise ValueError("Enter a model ID.")
    if provider == "openai":
        key = session.get("openai") or os.getenv("OPENAI_API_KEY")
        if not key:
            raise ValueError("Add an OpenAI API key in Model settings or set OPENAI_API_KEY.")
        return provider, "https://api.openai.com/v1", key
    if provider == "ollama":
        return provider, endpoint_url(settings.get("base_url") or OLLAMA_URL, loopback_only=True), "ollama"
    if provider == "compatible":
        url = endpoint_url(settings.get("base_url", ""))
        key = session.get("compatible", {}).get(url)
        if credentials is None:
            key = os.getenv("LANGGRAPH_COMPATIBLE_API_KEY")
        return provider, url, key or "local"
    raise ValueError("Choose a supported model provider.")


async def agent_answer(node, state, credentials, probe=False):
    provider, url, key = model_settings(node, credentials)
    if provider == "offline":
        return state.get("answer") or offline_answer(state)
    from openai import APIConnectionError, APIStatusError, APITimeoutError, AsyncOpenAI

    instructions = node.get("instructions", "").strip() or "Answer the user's question."
    if state.get("skill"):
        instructions += "\n\nWorkspace skill:\n" + state["skill"]
    context = "\n\n".join(state.get("context", []))[:40000]
    question = state.get("question", "")
    messages = [{"role": "user", "content": "Reply with OK."}] if probe else [
        {"role": "system", "content": instructions},
        {"role": "user", "content": (
            f"Question: {question}\n\nSource context:\n{context}\n\nPrior answer: {state.get('answer', '')}"
        )},
    ]
    options = {}
    limit = 32 if probe else (node.get("model") or {}).get("max_output_tokens")
    if limit is not None:
        if not isinstance(limit, int) or not 1 <= limit <= 16_384:
            raise ValueError("Use a maximum output between 1 and 16,384 tokens.")
        options["max_completion_tokens" if provider == "openai" else "max_tokens"] = limit
    if provider == "ollama":
        options["reasoning_effort"] = "none"
        options.setdefault("max_tokens", 32 if node["kind"] == "triage" else 256)
    try:
        async with AsyncOpenAI(
            base_url=url, api_key=key, timeout=180 if provider == "ollama" else 60, max_retries=0,
        ) as client:
            if provider == "ollama" and not probe:
                stream = await client.chat.completions.create(
                    model=model_id(node), messages=messages, stream=True, **options,
                )
                parts = []
                async with stream:
                    async for chunk in stream:
                        if chunk.choices and chunk.choices[0].delta.content:
                            parts.append(chunk.choices[0].delta.content)
                answer = "".join(parts)
            else:
                result = await client.chat.completions.create(
                    model=model_id(node), messages=messages, **options,
                )
                if not result.choices:
                    raise RuntimeError("The model returned no choices. Check the model and server logs.")
                message = result.choices[0].message
                answer = message.content or getattr(message, "refusal", None)
    except APITimeoutError:
        raise RuntimeError("The model timed out. Check the server and retry.") from None
    except APIConnectionError:
        hint = " Start Ollama and check the server URL." if provider == "ollama" else " Check the server URL and network."
        raise RuntimeError("Could not reach the model server." + hint) from None
    except APIStatusError as error:
        hint = {
            401: "Check the API key.",
            403: "Check the API key's access to this model.",
            404: "Check the model ID and API base URL. For Ollama, use an installed model.",
            429: "Check the provider rate limit and available quota.",
        }.get(error.status_code, "Check the server logs and model settings.")
        raise RuntimeError(f"Model API returned HTTP {error.status_code}. {hint}") from None
    if not probe and not answer:
        raise RuntimeError("The model returned no answer. Check the model and its server settings.")
    return (answer or "")[:16000]


def validate_python(code):
    import ast

    try:
        tree = ast.parse(code, filename="<node Python>")
        compile(tree, "<node Python>", "exec")
    except SyntaxError as error:
        raise ValueError(f"Python line {error.lineno}: {error.msg}") from None
    function = next((item for item in reversed(tree.body)
                     if isinstance(item, ast.FunctionDef) and item.name == "run"), None)
    if (function is None or len(function.args.posonlyargs + function.args.args) != 1
            or any(default is None for default in function.args.kw_defaults)):
        raise ValueError("Define a top-level run(state) function.")


async def run_python(code, state, workspace):
    with tempfile.TemporaryFile() as output:
        process = await asyncio.create_subprocess_exec(
            sys.executable, "-I", "-S", "-c", PYTHON_RUNNER,
            cwd=workspace, env={"PATH": os.defpath, "LANG": "en_US.UTF-8"},
            stdin=asyncio.subprocess.PIPE, stdout=output, stderr=asyncio.subprocess.DEVNULL,
        )
        try:
            async with asyncio.timeout(15):
                await process.communicate(json.dumps({"code": code, "state": state}).encode())
        except TimeoutError:
            raise RuntimeError("Node Python exceeded the 15-second timeout.") from None
        finally:
            if process.returncode is None:
                try:
                    process.kill()
                except ProcessLookupError:
                    pass
                await process.wait()
        if process.returncode:
            raise ValueError("Node Python exited before returning a result.")
        output.seek(0)
        data = output.read(65_537)
    if len(data) > 65_536:
        raise ValueError("Node Python output exceeds 64 KiB.")
    try:
        payload = json.loads(data)
    except (ValueError, UnicodeError):
        raise ValueError("Node Python did not return a valid JSON result.") from None
    if "error" in payload:
        raise RuntimeError(payload["error"])
    update = payload.get("result")
    if not isinstance(update, dict) or update.keys() - STATE_FIELDS:
        raise ValueError("Return a dict with workflow state keys such as answer, context, or route.")
    for key, value in update.items():
        if key in ("context", "citations"):
            if not isinstance(value, list) or len(value) > 20 or not all(isinstance(item, str) for item in value):
                raise ValueError(f"{key} must be a list of up to 20 strings.")
        elif not isinstance(value, str):
            raise ValueError(f"{key} must be a string.")
    return update


async def execute_node(node, state, workspace, credentials=None):
    kind, arg = node["kind"], node.get("argument", "").strip()
    question = state.get("question", "")
    match kind:
        case "start" | "end":
            return {}
        case "triage":
            if (node.get("model") or {}).get("provider", "offline") != "offline":
                prompt = (
                    "Route this question. Return exactly one word: repo for questions requiring source repository lookup "
                    "or docs for questions that can be answered from product documentation."
                )
                if node.get("instructions"):
                    prompt += "\nAdditional routing guidance: " + node["instructions"]
                route = await agent_answer({**node, "instructions": prompt}, {"question": question}, credentials)
                route = route.strip().strip("'\x22` .").casefold()
                if route not in PORTS["triage"]:
                    raise ValueError("The triage model must return docs or repo. Edit the routing instructions or use keyword routing.")
                return {"route": route}
            words = set(re.findall(r"\w+", question.lower()))
            keywords = {keyword.strip().lower() for keyword in arg.split(",")}
            return {"route": "repo" if words & keywords else "docs"}
        case "conditional":
            return {"route": "true" if arg.casefold() in question.casefold() else "false"}
        case "approval":
            return {"approved": request_approval(node, arg)}
        case "retrieval":
            texts, sources = await asyncio.to_thread(retrieval, workspace, arg, question)
            return append_context(state, texts, sources)
        case "mcp":
            if arg == "fixture:repo.search":
                texts, sources = retrieval(workspace, "fixture", question)
                return append_context(state, texts[:1], sources[:1])
            endpoint_url(arg)
            tool, arguments = mcp_config(node.get("instructions", ""), question)
            if not request_approval(node, f"Call MCP tool {tool}?", endpoint=arg):
                return {"approved": False}
            texts = await call_mcp(arg, tool, arguments)
            return append_context(state, texts, [f"MCP · {tool}"])
        case "files":
            file = workspace_path(workspace, arg)
            return append_context(state, [read_text(file)], [file.relative_to(workspace).as_posix()])
        case "skill":
            return {"skill": read_text(workspace_path(workspace, arg), 32_000)}
        case "terminal":
            if arg not in COMMANDS:
                raise ValueError("Use a terminal preset: pwd, ls, or git status.")
            if not request_approval(node, f"Run {arg} inside the selected workspace?", workspace=str(workspace)):
                return {"approved": False}
            # Explicit argv, separate from runtime secrets, with a bounded read and no shell.
            result = await asyncio.to_thread(
                subprocess.run, COMMANDS[arg], cwd=workspace, capture_output=True, text=True,
                timeout=8, check=False, env={"PATH": os.defpath, "GIT_OPTIONAL_LOCKS": "0"},
            )
            if result.returncode:
                raise RuntimeError(f"{arg} exited with status {result.returncode}.")
            return append_context(state, [result.stdout[:8000]])
        case "python":
            text = "\n".join(state.get("context", [])) or question
            if arg == "uppercase":
                return {"answer": text.upper()[:12000]}
            if arg == "count words":
                return {"answer": f"{len(text.split())} words"}
            if arg == "summarize":
                return {"answer": " ".join(text.split()[:75])}
            raise ValueError("Use a Python operation: summarize, uppercase, or count words.")
        case "agent":
            return {"answer": await agent_answer(node, state, credentials)}
        case _:
            raise ValueError(f"Unsupported node kind {kind}.")


def build_graph(spec, workspace, checkpointer=None, ancestry=(), credentials=None):
    workspace = Path(workspace).resolve(strict=True)
    if not workspace.is_dir():
        raise ValueError("The selected workspace must be a directory.")
    nodes, edges = validate(spec)
    graph = StateGraph(State)

    def wrapped(node):
        async def run(state):
            writer = get_stream_writer()
            writer({"kind": "node_started", "node": node["id"], "message": node["title"]})
            code = node.get("python", "")
            if code:
                validate_python(code)
                if not request_approval(node, f"Run project Python for {node['title']}?", workspace=str(workspace)):
                    raise ValueError(f"Python execution was declined for {node['title']}.")
            update = {} if code and node["kind"] == "python" else await execute_node(node, state, workspace, credentials)
            if code:
                update.update(await run_python(code, {**state, **update}, workspace))
                if node["kind"] in ("triage", "conditional") and update.get("route") not in PORTS[node["kind"]]:
                    raise ValueError(f"Python route must be one of: {', '.join(PORTS[node['kind']])}.")
            writer({
                "kind": "node_finished", "node": node["id"], "message": node["title"],
                "data": {key: value for key, value in update.items() if key != "skill"},
            })
            return update
        return run

    for node_id, node in nodes.items():
        if node["kind"] == "subgraph":
            filename = workspace_path(workspace, node["argument"])
            if filename in ancestry or len(ancestry) >= 3:
                raise ValueError("Subgraphs cannot include themselves and may nest at most three levels.")
            nested = load_workflow(filename)
            graph.add_node("node_" + node_id, build_graph(
                nested, workspace, ancestry=(*ancestry, filename), credentials=credentials
            ))
        else:
            graph.add_node("node_" + node_id, wrapped(node))
    graph.add_edge(START, "node_start")
    for node_id, node in nodes.items():
        source = "node_" + node_id
        connections = edges[node_id]
        if node["kind"] == "end":
            graph.add_edge(source, END)
        elif node["kind"] in ("triage", "conditional"):
            graph.add_conditional_edges(source, lambda state: state["route"],
                                        {port: "node_" + target for port, target in connections.items()})
        elif node["kind"] == "approval":
            graph.add_conditional_edges(source, lambda state: "approved" if state["approved"] else "denied",
                                        {port: "node_" + target for port, target in connections.items()})
        else:
            graph.add_edge(source, "node_" + connections["next"])
    return graph.compile(checkpointer=checkpointer)
