import Guide, { Screenshot } from "../guide";
import { monitorGuide, pageMetadata } from "../seo";

export const metadata = pageMetadata(monitorGuide);

export default function MonitorAgents() {
  return (
    <Guide
      page={monitorGuide}
      heading="How to monitor AI agents with execution traces"
    >
      <p>
        A correct final answer can hide a skipped lookup or an unexpected tool
        call. To check how an agent reached its answer, compare the steps it
        actually ran with the path you expected.
      </p>
      <h2>Record a baseline in Runs</h2>
      <p>
        Open the{" "}
        <a href="/build-langgraph-workflows/">Support triage workflow</a> with
        its default settings. Run <em>Where is the retry code?</em> twice.
        Approve repository search once and decline it once. In{" "}
        <strong>Runs</strong>, select each entry in Run history. Check the
        brief, revision and workspace before comparing the traces.
      </p>
      <ul>
        <li>
          <strong>Route.</strong> Select Triage agent. Both runs should report{" "}
          <code>repo</code> under State update. If they differ, check the model
          settings and routing keywords.
        </li>
        <li>
          <strong>Decision.</strong> Select Human approval. Check whether the
          approved value changed. Only the approved run should include Search
          repository.
        </li>
        <li>
          <strong>Evidence.</strong> Inspect the context added by Search
          repository and compare it with the answer. A refusal after a denied
          lookup is the expected behavior.
        </li>
      </ul>
      <Screenshot
        src="/runs.png"
        alt="Runs view with run history on the left, the execution trace in the middle and step details on the right"
      >
        In this catalog migration run, the final answer includes test counts.
        Select an earlier event to check the state that led to that result.
      </Screenshot>
      <h2>Monitor a workflow in your own stack</h2>
      <p>
        For a project that already runs elsewhere, decide what you need to see.
        An adapter that calls an entire service gives you one result. To isolate
        a slow retrieval, a tool failure or a bad answer, expose retrieval, tool
        execution and response generation as separate steps. Use the{" "}
        <a href="/docs/#bring-your-stack">workflow adapter guide</a> to create
        an importable manifest for the public build.
      </p>
      <h2>OpenTelemetry tracing and replay</h2>
      <p className="preview">
        <strong>Development preview.</strong> The separate Monitor workspace
        requires a build with Monitor enabled. The public GitHub build currently
        supports the Runs workflow above.
      </p>
      <p>
        For an already instrumented service, use an OTLP/HTTP exporter and
        preserve the trace ID across service boundaries. Give each operation a
        clear span name, such as <code>search_docs</code> or{" "}
        <code>draft_answer</code>. Record the outcome and duration. Keep tokens,
        private prompts and raw customer data out of span attributes.
      </p>
      <p>
        Playing a recorded trace shows what already happened. To change an input
        and execute from a chosen step, the application needs a checkpoint. The
        preview adapter reuses earlier wrapped results. External actions from
        the selected step onward can run again, so use a test workspace. See the{" "}
        <a href="/docs/#monitor">connection and replay protocol</a>.
      </p>
    </Guide>
  );
}
