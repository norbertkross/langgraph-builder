"""Run or resume a workflow and stream version-independent JSON lines."""
from __future__ import annotations

import argparse
import asyncio
import json
from pathlib import Path
import sys
import uuid

from langgraph.checkpoint.sqlite.aio import AsyncSqliteSaver
from langgraph.types import Command

from graph import build_graph, discover_models, load_workflow, probe_integration


def emit(kind, message, node=None, data=None):
    print(json.dumps({"kind": kind, "node": node, "message": message, "data": data}, default=str), flush=True)


async def execute(request):
    if "probe" in request:
        if request.get("discover"):
            models = await discover_models(request["probe"])
            emit("completed", "Choose an installed model." if models else "Ollama has no installed models.", data=models)
        else:
            emit("completed", await probe_integration(request["probe"], request.get("credentials")))
        return
    run_id = request["run_id"]
    config = {"configurable": {"thread_id": run_id}, "recursion_limit": 150}
    resume = request.get("resume")
    work = Path(request["workspace"])
    async with AsyncSqliteSaver.from_conn_string(request["checkpoint"]) as saver:
        graph = build_graph(request["workflow"], work, saver, credentials=request.get("credentials"))
        if resume is not None:
            pending = (await graph.aget_state(config)).interrupts
            if len(pending) != 1:
                raise ValueError("This workflow no longer has a single approval pending.")
            data = Command(resume={pending[0].id: resume})
            emit("run_resumed", "Approved" if resume else "Declined", data={"run_id": run_id})
        else:
            data = {"question": request["question"], "context": [], "citations": []}
            emit("run_started", request["workflow"]["title"], data={"run_id": run_id})
        async for part in graph.astream(data, config, stream_mode="custom", subgraphs=True, version="v2", durability="sync"):
            if part["type"] == "custom":
                item = part["data"]
                details = item.get("data") or {}
                if part.get("ns"):
                    details = {**details, "subgraph": list(part["ns"])}
                    item = {**item, "node": None, "message": "Subgraph · " + item["message"]}
                emit(item["kind"], item["message"], item.get("node"), details)
        snapshot = await graph.aget_state(config)
        if snapshot.interrupts:
            pending = snapshot.interrupts[0]
            request = pending.value
            if not isinstance(request, dict):
                request = {"message": str(request)}
            emit("approval_required", request.get("message", "Approval required"), request.get("node"),
                 {**request, "run_id": run_id, "interrupt_id": pending.id})
        else:
            emit("completed", "Workflow finished", data={
                "answer": snapshot.values.get("answer", ""),
                "citations": snapshot.values.get("citations", []),
                "run_id": run_id,
            })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stdio", action="store_true", help="Read a single JSON request from stdin")
    parser.add_argument("--input", help="Question for a new run")
    parser.add_argument("--workspace", default=".", help="Root directory for scoped tools")
    parser.add_argument("--workflow", default="workflow.json")
    parser.add_argument("--checkpoint", default=".langgraph-checkpoints.sqlite3")
    parser.add_argument("--run-id", help="Previously printed run ID to resume")
    parser.add_argument("--approve", choices=("yes", "no"))
    args = parser.parse_args()
    try:
        if args.stdio:
            request = json.loads(sys.stdin.readline(8_000_000))
        else:
            if args.approve and not args.run_id:
                parser.error("--approve requires --run-id")
            if not args.approve and args.input is None:
                parser.error("provide --input for a new run")
            request = {
                "workflow": load_workflow(Path(args.workflow)),
                "workspace": str(Path(args.workspace).resolve()),
                "run_id": args.run_id or str(uuid.uuid4()),
                "question": args.input or "",
                "resume": args.approve == "yes" if args.approve else None,
                "checkpoint": args.checkpoint,
            }
        asyncio.run(execute(request))
    except Exception as error:
        detail = str(error)
        # Provider/library errors can embed headers or credentials in diagnostic details.
        if "openai" in type(error).__module__:
            detail = f"OpenAI request failed ({type(error).__name__}). Check the model and API key."
        emit("failed", detail[:1000] or type(error).__name__)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
