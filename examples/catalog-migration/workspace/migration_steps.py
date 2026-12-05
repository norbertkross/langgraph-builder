"""Reproducible workers for the catalog migration sample."""

import csv
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

SOURCE = "legacy"
DESTINATION = "migrated_catalog"
SOURCE_FILES = ("catalog.csv", "records.py", "inventory.py", "tests/test_catalog.py")
PLAN_PREFIX = "CATALOG_MIGRATION_PLAN "


def workspace_path(relative):
    root = Path.cwd()
    candidate = root / relative
    if candidate.resolve() != candidate:
        raise ValueError(f"Use a regular workspace path for {relative}.")
    return candidate


def source_hashes():
    return {
        name: hashlib.sha256(workspace_path(f"{SOURCE}/{name}").read_bytes()).hexdigest()
        for name in SOURCE_FILES
    }


def write_output(relative, text):
    target = workspace_path(f"{DESTINATION}/{relative}")
    target.parent.mkdir(parents=True, exist_ok=True)
    try:
        with target.open("x", encoding="utf-8") as output:
            output.write(text)
    except FileExistsError:
        if target.read_text(encoding="utf-8") != text:
            raise ValueError(f"{relative} already contains different work. Move the output directory aside before rerunning.")


def get_plan(state):
    for item in reversed(state.get("context", [])):
        if item.startswith(PLAN_PREFIX):
            return json.loads(item.removeprefix(PLAN_PREFIX))
    raise ValueError("Run the orchestrator first so workers have an assignment.")


def plan(state):
    brief = state["question"].strip()
    if not {"catalog", "csv", "json"}.issubset(set(re.findall(r"[a-z]+", brief.lower()))):
        raise ValueError("Use the sample brief: Migrate the CSV catalog to JSON and preserve its contract.")
    contract = next((item for item in state.get("context", []) if "five-test contract" in item), "")
    if not contract:
        raise ValueError("Load the catalog contract from the workspace or approve the live MCP tool.")
    manifest = {
        "brief": brief,
        "source": SOURCE,
        "destination": DESTINATION,
        "contract": contract.strip(),
        "source_hashes": source_hashes(),
        "assignments": {
            "setup": "Copy the unchanged tests into the new directory.",
            "records": "Convert catalog.csv to catalog.json and implement the JSON loader in records.py.",
            "inventory": "Port the inventory module without changing its public behavior.",
            "verify": "Run the same five tests against both versions and compare source hashes.",
        },
    }
    return {
        "answer": f"Brief: {brief}\n\n" + "\n".join(
            f"{role}: {task}" for role, task in manifest["assignments"].items()
        ),
        "context": [*state.get("context", []), PLAN_PREFIX + json.dumps(manifest)],
    }


def setup(state):
    assignment = get_plan(state)
    test_source = workspace_path(f"{SOURCE}/tests/test_catalog.py")
    write_output("tests/test_catalog.py", test_source.read_text(encoding="utf-8"))
    plan_summary = {key: value for key, value in assignment.items() if key not in {"brief", "source_hashes"}}
    write_output("migration-plan.json", json.dumps(plan_summary, indent=2) + "\n")
    return {"answer": assignment["assignments"]["setup"] + " Done."}


def migrate_records(state):
    assignment = get_plan(state)["assignments"]["records"]
    with workspace_path(f"{SOURCE}/catalog.csv").open(newline="", encoding="utf-8") as source:
        records = [
            {
                "sku": row["sku"],
                "name": row["name"],
                "cents": int(row["cents"]),
                "active": row["active"] == "true",
            }
            for row in csv.DictReader(source)
        ]
    write_output("catalog.json", json.dumps(records, indent=2, ensure_ascii=False) + "\n")
    write_output("records.py", '''"""Load records from the migrated JSON catalog."""

import json
from pathlib import Path


def load_json_catalog():
    with Path(__file__).with_name("catalog.json").open(encoding="utf-8") as source:
        return json.load(source)


def load_catalog():
    return load_json_catalog()
''')
    return {"answer": f"{assignment} Converted {len(records)} records."}


def migrate_inventory(state):
    assignment = get_plan(state)["assignments"]["inventory"]
    path = workspace_path(f"{SOURCE}/inventory.py")
    source = path.read_text(encoding="utf-8")
    if "from records import load_catalog" not in source:
        raise ValueError("The source inventory module has changed its loader contract.")
    write_output("inventory.py", source.replace(
        "from records import load_catalog",
        "from records import load_json_catalog as load_catalog",
        1,
    ))
    return {"answer": f"{assignment} Ported inventory.py to the new loader."}


def verify(state):
    assignment = get_plan(state)
    reports = []
    for folder in (SOURCE, DESTINATION):
        result = subprocess.run(
            [sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests", "-v"],
            cwd=workspace_path(folder),
            env={"PATH": os.defpath},
            capture_output=True,
            text=True,
            timeout=5,
        )
        output = (result.stdout + result.stderr).strip()
        if result.returncode or "Ran 5 tests" not in output:
            raise RuntimeError(f"Contract checks failed in {folder}:\n{output}")
        reports.append(f"{folder}\n" + re.sub(r"Ran 5 tests in [\d.]+s", "Ran 5 tests", output))
    if source_hashes() != assignment["source_hashes"]:
        raise RuntimeError("A legacy source file changed during the migration.")
    summary = "Passed 5 legacy tests and 5 migrated tests. All four legacy files matched their original hashes."
    write_output("test-report.txt", "\n\n".join(reports + [summary]) + "\n")
    return {"answer": summary + " Output: migrated_catalog/."}
