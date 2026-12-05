import asyncio
from contextlib import asynccontextmanager, redirect_stdout
import io
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from mcp.server.fastmcp import FastMCP
from starlette.applications import Starlette
from starlette.responses import JSONResponse
from starlette.routing import Route
import uvicorn

from graph import execute_node, load_workflow, model_settings, probe_integration, validate_python
from run import execute


def node(kind, argument="", **settings):
    return {"id": kind, "kind": kind, "title": kind, "argument": argument, **settings}


def workflow(*steps):
    nodes = [node("start"), *steps, node("end")]
    return {
        "schema_version": 1,
        "title": "Integration check",
        "nodes": nodes,
        "edges": [
            {"from": source["id"], "port": "next", "to": target["id"]}
            for source, target in zip(nodes, nodes[1:])
        ],
    }


@asynccontextmanager
async def http_server(app):
    server = uvicorn.Server(uvicorn.Config(app, log_level="critical"))
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        server_task = asyncio.create_task(server.serve(sockets=[listener]))
        try:
            async with asyncio.timeout(5):
                while not server.started:
                    await asyncio.sleep(0.02)
            yield f"http://127.0.0.1:{listener.getsockname()[1]}"
        finally:
            server.should_exit = True
            await server_task


class RuntimeTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()

    async def run_events(self, spec, identifier, resume=None):
        output = io.StringIO()
        with redirect_stdout(output):
            await execute({
                "workflow": spec, "run_id": identifier,
                "workspace": str(self.root), "question": "What about retries?",
                "checkpoint": str(self.root / "checkpoints.sqlite3"), "resume": resume,
            })
        return [json.loads(line) for line in output.getvalue().splitlines()]

    async def test_python_approval_and_state_update(self):
        code = """import os
def run(state):
    assert "OPENAI_API_KEY" not in os.environ
    return {"answer": state["answer"] + " via Python"}
"""
        spec = workflow(node("python", "uppercase"), {
            **node("agent", "local:extract", python=code), "id": "answer",
        })
        with patch.dict(os.environ, {"OPENAI_API_KEY": "test-only-key"}):
            waiting = await self.run_events(spec, "script")
            self.assertEqual(waiting[-1]["kind"], "approval_required")
            result = await self.run_events(spec, "script", True)
        self.assertEqual(result[-1]["data"]["answer"], "WHAT ABOUT RETRIES? via Python")
        self.assertNotIn("test-only-key", json.dumps(result))

        standalone = workflow(node("python", "summarize", python='def run(state):\n    return {"answer": "Custom"}'))
        await self.run_events(standalone, "custom-python")
        result = await self.run_events(standalone, "custom-python", True)
        self.assertEqual(result[-1]["data"]["answer"], "Custom")
        await self.run_events(standalone, "decline-python")
        with self.assertRaisesRegex(ValueError, "execution was declined"):
            await self.run_events(standalone, "decline-python", False)
        with self.assertRaisesRegex(ValueError, "Python line 1"):
            validate_python("def run(state)")
        with self.assertRaisesRegex(ValueError, r"run\(state\)"):
            validate_python("def run(): pass")

    async def test_bundle_runs_edited_node_python(self):
        (self.root / "nodes").mkdir()
        spec_path = self.root / "workflow.json"
        python_path = self.root / "nodes/python.py"
        spec = workflow(node("python", "summarize", python_file="nodes/python.py"))
        spec_path.write_text(json.dumps(spec))
        python_path.write_text('def run(state):\n    return {"answer": "Edited outside the app"}\n')
        compiled = load_workflow(spec_path)
        waiting = await self.run_events(compiled, "exported-script")
        self.assertEqual(waiting[-1]["kind"], "approval_required")
        events = await self.run_events(compiled, "exported-script", True)
        self.assertEqual(events[-1]["data"]["answer"], "Edited outside the app")
        spec["nodes"][1]["python_file"] = "../python.py"
        spec_path.write_text(json.dumps(spec))
        with self.assertRaisesRegex(ValueError, "Invalid Python file reference"):
            load_workflow(spec_path)

    async def test_workspace_tools_and_subgraph(self):
        docs = self.root / "docs"
        docs.mkdir()
        (docs / "guide.md").write_text("Retries use a policy.")
        (docs / "unrelated.md").write_text("A totally different topic.")
        (self.root / "SKILL.md").write_text("Cite the guide.")
        state = {"question": "What about retries?"}
        result = await execute_node(node("retrieval", "docs"), state, self.root)
        self.assertEqual(result["citations"], ["docs/guide.md"])
        files = await execute_node(node("files", "docs/guide.md"), state, self.root)
        self.assertEqual(files["context"], ["Retries use a policy."])
        skill = await execute_node(node("skill", "SKILL.md"), state, self.root)
        self.assertEqual(skill["skill"], "Cite the guide.")
        with self.assertRaisesRegex(ValueError, "outside the approved workspace"):
            await execute_node(node("files", "../outside.txt"), state, self.root)
        (self.root / "workflow.json").write_text(json.dumps(workflow(node("python", "uppercase"))))
        result = await self.run_events(workflow(node("subgraph", "workflow.json")), "subgraph")
        self.assertEqual(result[-1]["data"]["answer"], "WHAT ABOUT RETRIES?")

    async def test_terminal_runs_only_after_approval(self):
        spec = workflow(node("terminal", "pwd"), node("agent", "local:extract"))
        waiting = await self.run_events(spec, "terminal")
        self.assertEqual(waiting[-1]["kind"], "approval_required")
        result = await self.run_events(spec, "terminal", True)
        self.assertEqual(result[-1]["data"]["answer"].strip(), str(self.root))
        await self.run_events(spec, "denied-terminal")
        result = await self.run_events(spec, "denied-terminal", False)
        self.assertNotIn(str(self.root), result[-1]["data"]["answer"])
        subprocess.run(["git", "init", "-q", str(self.root)], check=True, capture_output=True)
        (self.root / "example.txt").write_text("A workspace fixture.")
        for command in ("ls", "git status"):
            spec = workflow(node("terminal", command), node("agent", "local:extract"))
            self.assertEqual((await self.run_events(spec, command))[-1]["kind"], "approval_required")
            result = await self.run_events(spec, command, True)
            self.assertIn("example.txt", result[-1]["data"]["answer"])

    async def test_mcp_discovers_and_calls_a_live_tool(self):
        calls = []
        mcp = FastMCP("Integration fixture", json_response=True, stateless_http=True)

        @mcp.tool()
        def find_doc(query: str) -> str:
            calls.append(query)
            return "MCP result for " + query

        async with http_server(mcp.streamable_http_app()) as url:
            tool = node("mcp", url + "/mcp", instructions='find_doc\n{"query":"{question}"}')
            self.assertIn("find_doc is available", await probe_integration(tool, {}))
            self.assertFalse(calls)
            with self.assertRaisesRegex(ValueError, "Available: find_doc"):
                await probe_integration({**tool, "instructions": "missing"}, {})
            spec = workflow(tool, node("agent", "local:extract"))
            waiting = await self.run_events(spec, "mcp")
            self.assertEqual(waiting[-1]["kind"], "approval_required")
            self.assertFalse(calls)
            result = await self.run_events(spec, "mcp", True)
            self.assertIn("MCP result for What about retries?", result[-1]["data"]["answer"])
            self.assertEqual(calls, ["What about retries?"])

    async def test_compatible_model_executes_chat(self):
        calls = []

        async def chat(request):
            payload = await request.json()
            calls.append((request.headers.get("authorization"), payload))
            text = "repo" if "Route this question" in payload["messages"][0]["content"] else "Verified chat"
            return JSONResponse({
                "id": "chatcmpl-test", "object": "chat.completion", "created": 0,
                "model": payload["model"],
                "choices": [
                    {"index": 0, "message": {"role": "assistant", "content": text},
                     "finish_reason": "stop"},
                ],
            })

        app = Starlette(routes=[Route("/v1/chat/completions", chat, methods=["POST"])])
        async with http_server(app) as url:
            base = url + "/v1"
            agent = node("agent", "team-model", model={"provider": "compatible", "base_url": base})
            credentials = {"openai": "different-key", "compatible": {base: "fixture-key"}}
            self.assertIn("team-model responded", await probe_integration(agent, credentials))
            result = await execute_node(agent, {"question": "What should I do?", "context": ["Source A"]},
                                        self.root, credentials)
            self.assertEqual(result["answer"], "Verified chat")
            triage = node("triage", "legacy,keyword", model={**agent["model"], "model_id": "team-model"})
            result = await execute_node(triage, {"question": "Where is the code?"}, self.root, credentials)
            self.assertEqual(result, {"route": "repo"})
        self.assertEqual([auth for auth, _ in calls], ["Bearer fixture-key"] * 3)
        self.assertIn("Source A", calls[1][1]["messages"][-1]["content"])

    def test_model_credentials_are_scoped(self):
        with patch.dict(os.environ, {"OPENAI_API_KEY": "environment-key"}, clear=True):
            self.assertEqual(model_settings(node("agent", "openai:gpt-4.1-mini"), {})[1:],
                             ("https://api.openai.com/v1", "environment-key"))
        endpoint = "https://models.example/v1"
        first = node("agent", "team-model", model={"provider": "compatible", "base_url": endpoint})
        credentials = {"compatible": {endpoint: "session-key"}, "openai": "separate-key"}
        self.assertEqual(model_settings(first, credentials)[2], "session-key")
        second = {**first, "model": {"provider": "compatible", "base_url": "https://other.example/v1"}}
        self.assertNotEqual(model_settings(second, credentials)[2], "session-key")
        with self.assertRaisesRegex(ValueError, "loopback"):
            model_settings({**first, "model": {**first["model"], "provider": "ollama"}}, credentials)


if __name__ == "__main__":
    unittest.main()
