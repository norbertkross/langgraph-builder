import Guide, { Screenshot } from "../guide";
import { CopyButton } from "../controls";
import { debugGuide, pageMetadata } from "../seo";

export const metadata = pageMetadata(debugGuide);

const server =
  "uv run --project runtime --locked python examples/catalog-migration/serve_contract.py";

export default function DebugAgents() {
  return (
    <Guide
      page={debugGuide}
      heading="How to debug an AI agent that skips an MCP tool"
    >
      <p>
        A workflow can finish successfully without calling the tool you
        expected. Look at the routing decision first. In this example, three
        words in the run brief determine whether the agent reads a file or calls
        a Model Context Protocol (MCP) server.
      </p>
      <h2>Reproduce the missing tool call</h2>
      <p>
        After <a href="/docs/#build">building the app</a>, open{" "}
        <strong>Projects → Import workflow</strong>. Choose{" "}
        <code>workflow.json</code> from the{" "}
        <a href="https://github.com/norbertkross/langgraph-builder/tree/main/examples/catalog-migration">
          catalog migration example
        </a>{" "}
        and select its <code>workspace</code> folder in Run setup. Use a test
        copy. The sample writes a new catalog and runs Python after approval.
      </p>
      <p>
        Enter{" "}
        <em>Migrate the CSV catalog to JSON and preserve its contract.</em> Run
        locally and select <strong>Contract route</strong> in Runs. Its state
        update should show <code>false</code>. The next step reads{" "}
        <code>contract.md</code> from the workspace. The MCP server received no
        request because the graph chose Local contract.
      </p>
      <h2>Trace a real MCP request</h2>
      <p>
        In a second terminal, start the sample server from the repository root.
        Leave it running during the test.
      </p>
      <pre>{server}</pre>
      <CopyButton value={server} label="Copy server command" />
      <p>
        Append <strong>Use live MCP.</strong> to the original brief. Select
        Contract route in the Inspector to check the phrase it matches. On this
        run, the route should be <code>true</code>. Review the request for{" "}
        <code>catalog_contract</code> and approve it to retrieve the same
        contract over HTTP.
      </p>
      <Screenshot
        src="/runs.png"
        alt="Catalog migration trace showing the approval request for catalog_contract, resumption and completed MCP contract step"
      >
        The approval event records a pause. The later “MCP contract” completion
        shows that the tool step finished.
      </Screenshot>
      <h2>Find the first step that differs</h2>
      <ul>
        <li>
          <strong>Local contract ran.</strong> Check the brief for the phrase{" "}
          <code>use live mcp</code>. This conditional matches text even if the
          model would interpret the request differently.
        </li>
        <li>
          <strong>Waiting for approval.</strong> Review the endpoint and
          arguments in the MCP node. The call waits for your decision.
        </li>
        <li>
          <strong>The approved call failed.</strong> Check that the sample
          server is running on port 18765 and that the node sends{" "}
          <code>catalog_contract</code> with an empty JSON object.
        </li>
        <li>
          <strong>The call succeeded but a worker failed.</strong> Check the
          workspace and the orchestrator’s assignments before editing tool
          settings. Select the failed Python node and open{" "}
          <strong>Edit Python</strong> to inspect its logic.
        </li>
      </ul>
      <p>
        Compare runs using the same workflow revision. Both branches should
        supply the same contract. Check the test reviewer’s result for five
        legacy and five migrated tests, plus the source file checks.
      </p>
    </Guide>
  );
}
