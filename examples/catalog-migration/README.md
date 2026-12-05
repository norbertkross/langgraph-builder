# Catalog migration lab

This sample migrates a small Python catalog from CSV to JSON. The source code stays in `workspace/legacy`. The run writes the new implementation, a migration plan, and a test report to `workspace/migrated_catalog`.

## Run in the app

1. In **Projects**, use **Import workflow** to open this example’s `workflow.json`, or open **Catalog migration lab** if it is already installed. Click **Run graph**.
2. Choose this example’s `workspace` directory under **Workspace**.
3. Enter this text in **Run brief** and click **Run locally**.

   > Migrate the CSV catalog to JSON and preserve its contract.

4. Review each approval in **Runs**. Select the completed orchestrator, worker, and test events to see what each step did.

The orchestrator checks the brief against the sample’s supported migration, reads the contract, fingerprints the source, and passes explicit assignments through the workflow state. The two workers run in sequence. Worker A converts the records and builds the JSON loader. Worker B ports the inventory module to that loader. The Terminal step lists the workspace. The test reviewer runs the same five tests against both implementations and verifies the source hashes.

## Read the workflow in Builder

| Select | Look for |
| --- | --- |
| **Contract route** | **Phrase to match** is `use live mcp`. **Routing outcomes** shows where each result goes. A match follows `true` to **MCP contract**. A brief without that phrase follows `false` to **Local contract**. |
| **Local contract** | **Relative file path** is `contract.md`. The file’s contents are added to the shared run context. |
| **MCP contract** | **MCP endpoint** is the loopback server. The tool field contains `catalog_contract` and `{}`. The node sends that call after approval when the graph reaches it. |
| **Orchestrator** | Read its step description, then click **Edit Python**. The script reads the brief and contract, records source hashes, and writes the assignment plan to the shared state. |
| **Prepare destination**, **A · Data loader**, **B · Inventory** | **Edit Python** opens the code for the copy, data conversion, and import migration. Each step reads its assignment from the plan. |
| **Inspect workspace** | **Command preset** is `ls`, which executes as `ls -la` in the workspace after approval. |
| **Test reviewer** | **Edit Python** shows the test command, output checks, and comparison of the legacy source hashes. |

The orchestrator and workers are repeatable Python steps for this specific migration. They work without an API key or model. The node code is stored in `workflow.json` and shares workspace helpers from `workspace/migration_steps.py`. Rerunning can reuse identical outputs. Existing files with different contents are preserved and the run stops.

## Try the live MCP branch

From the repository root, start the loopback MCP server in a separate terminal.

```sh
uv run --project runtime --locked python examples/catalog-migration/serve_contract.py
```

Run the same project with this brief.

> Migrate the CSV catalog to JSON and preserve its contract. Use live MCP.

Approve the call to `catalog_contract`. The server returns the same migration contract as the local file branch. The workflow then makes the same assignments and runs the same checks.
