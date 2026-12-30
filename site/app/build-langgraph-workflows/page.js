import Guide, { Screenshot } from "../guide";
import { buildGuide, pageMetadata } from "../seo";

export const metadata = pageMetadata(buildGuide);

export default function BuildWorkflow() {
  return (
    <Guide
      page={buildGuide}
      heading="Build a LangGraph workflow with drag-and-drop nodes"
    >
      <p>
        A support agent can answer most questions from documentation. When
        someone asks about source code, you may want a person to approve the
        search first. Build both paths on one canvas and test them locally
        without a model API key.
      </p>
      <h2>Start with the support triage template</h2>
      <p>
        <a href="/docs/#build">Install LangGraph Builder on macOS</a>, then
        choose <strong>New project → Support triage</strong>. Select the triage
        agent. In keyword mode, the Inspector’s{" "}
        <strong>Repository keywords</strong> field controls the decision. A
        whole word matching <code>retry</code>, <code>retries</code>,{" "}
        <code>repository</code> or <code>code</code> sends the question to the
        repository branch. Other questions take the documentation branch.
      </p>
      <Screenshot
        src="/builder.png"
        alt="Support triage canvas with separate paths for document retrieval and approved repository search"
      >
        Follow the two outputs from Triage agent. Both paths lead to Draft
        answer.
      </Screenshot>
      <h2>Test the routing rule</h2>
      <p>
        Click Play, enter a question and choose <strong>Run locally</strong>.
        Open <strong>Runs</strong> after each test and select the triage step.
      </p>
      <ul>
        <li>
          <strong>How can I save graph checkpoints?</strong> Expect{" "}
          <code>docs</code>. Retrieve docs supplies context to Draft answer.
        </li>
        <li>
          <strong>Where is the retry code?</strong> Expect <code>repo</code>.
          Approve the search to see the sample result. Repeat and deny it to
          confirm that the search step is skipped.
        </li>
      </ul>
      <p>
        The template uses sample data for repository search. To query a real
        service, configure the endpoint, tool name and arguments in the MCP
        node. Try the <a href="/debug-ai-agents/">local MCP walkthrough</a>{" "}
        first.
      </p>
      <h2>Add an approval to the documentation branch</h2>
      <ol>
        <li>
          Drag a new <strong>Human approval</strong> node onto the canvas. Set
          its prompt to “Use these documents to draft an answer?”
        </li>
        <li>
          Click the output of Retrieve docs, then the new approval node. This
          replaces the direct connection to Draft answer.
        </li>
        <li>
          Connect <code>approved</code> to Draft answer and <code>denied</code>{" "}
          to End. Run the checkpoint question again and decline. The trace
          should end before drafting.
        </li>
      </ol>
      <h2>Move from the canvas to Python</h2>
      <p>
        Choose <strong>Python → Export ZIP</strong>. Open{" "}
        <code>workflow.json</code> to see which node each output connects to. To
        make a change you can review in Git, add a keyword to the triage
        argument, import the edited manifest as a new project and repeat the two
        tests. See the{" "}
        <a href="/docs/#export">Python export and import instructions</a>.
      </p>
    </Guide>
  );
}
