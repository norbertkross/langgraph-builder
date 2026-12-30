import { readFileSync } from "node:fs";
import { CopyButton } from "../controls";
import { docs, pageMetadata } from "../seo";

export const metadata = pageMetadata(docs);
const build = `git clone https://github.com/norbertkross/langgraph-builder.git
cd langgraph-builder
cargo run --locked`;

export default function Docs() {
  const connection = readFileSync("public/CONNECT.md", "utf8");
  const markdown = readFileSync("public/AGENT.md", "utf8");
  return (
    <main className="wrap docs">
      <aside>
        <strong>Documentation</strong>
        <a href="#build">Build on macOS</a>
        <a href="#run">Run and inspect</a>
        <a href="#monitor">Monitor preview</a>
        <a href="#bring-your-stack">Bring your own stack</a>
        <a href="#automation">Automations preview</a>
        <a href="#debug">Debug a run</a>
        <a href="#export">Python export</a>
      </aside>
      <div>
        <h1>Set up LangGraph Builder</h1>
        <section id="build">
          <h2>Build on macOS</h2>
          <p>
            Install the Xcode Command Line Tools with{" "}
            <code>xcode-select --install</code>, then install{" "}
            <a href="https://rustup.rs/">Rust</a> 1.96 or later and{" "}
            <a href="https://docs.astral.sh/uv/getting-started/installation/">
              uv
            </a>
            . Run these commands in Terminal.
          </p>
          <pre>{build}</pre>
          <CopyButton label="Copy commands" value={build} />
          <p>
            To launch from Finder, run <code>./scripts/build-macos-app.sh</code>{" "}
            and open <code>dist/LangGraph Builder.app</code>. The first workflow
            run uses uv to install the locked Python 3.13 environment.
          </p>
        </section>
        <section id="run">
          <h2>Run and inspect</h2>
          <ol>
            <li>
              Open <strong>Support triage</strong>. Select a node to inspect its
              settings and instructions. The template runs without a model key.
            </li>
            <li>
              Click Play. Enter <em>How can I save graph checkpoints?</em> and
              choose <strong>Run locally</strong>.
            </li>
            <li>
              Open <strong>Runs</strong>. Select a step to see its output. Try
              the default run brief on a fresh project to exercise approval and
              resume. See how to{" "}
              <a href="/build-langgraph-workflows/">
                add a new branch on the canvas
              </a>
              .
            </li>
          </ol>
          <p>
            To use a model, open an agent’s model settings and choose OpenAI,
            Ollama, or a compatible endpoint. Test the connection before
            running. Credentials entered in the app last for the session.
          </p>
        </section>
        <section id="monitor">
          <h2>Monitor an existing app</h2>
          <p className="preview">
            <strong>Development preview.</strong> These steps require a build
            with Monitor. In the public GitHub build, you can{" "}
            <a href="/ai-agent-monitoring/">inspect traces in Runs</a> or{" "}
            <a href="#bring-your-stack">import a workflow adapter</a>.
          </p>
          <p>
            Open <strong>Projects → Monitor → Copy connection</strong>. Paste
            the session settings into your terminal and launch your instrumented
            service with an OpenTelemetry HTTP trace exporter. Builder receives
            protobuf or JSON traces on loopback. Select a trace and play back
            its steps without calling the original tools.
          </p>
          <p>
            Live breakpoints need a checkpoint in your code. Download the{" "}
            <a href="/builder_debug.py" download>
              Python adapter
            </a>{" "}
            or{" "}
            <a href="/builder_debug.mjs" download>
              Node.js adapter
            </a>
            . Run either file in the connected terminal to try the order
            example.
          </p>
          <pre>{`python3 builder_debug.py
# or
node builder_debug.mjs`}</pre>
          <p>
            Select <strong>Compute total</strong>, change quantity to 3, then
            choose <strong>Step over</strong>. Inspect the total in Review and
            continue. Select a step and copy the replay command to fork the next
            invocation from that checkpoint. Earlier wrapped calls reuse
            recorded results. Later actions run again.
          </p>
          <div className="actions">
            <CopyButton value={connection} label="Copy connection guide" />
            <a href="/CONNECT.md" download>
              Download protocol
            </a>
          </div>
          <details>
            <summary>Adapter protocol and replay limits</summary>
            <pre>{connection}</pre>
          </details>
        </section>
        <section id="bring-your-stack">
          <h2>Bring your own stack</h2>
          <p>
            Paste these instructions and your project goal into a coding agent
            with access to your repository.
          </p>
          <div className="actions">
            <CopyButton value={markdown} />
            <a href="/AGENT.md" download>
              Download Markdown
            </a>
          </div>
          <details>
            <summary>Read the instructions</summary>
            <pre>{markdown}</pre>
          </details>
          <p>
            Review the generated code. In{" "}
            <strong>Projects → Import workflow</strong>, choose{" "}
            <code>workflow.json</code>. Set your project root as the workspace
            in Run setup. Each adapter becomes an inspectable step. A single
            call to an external service exposes only the result it returns.
          </p>
          <p>
            For a complete example, follow the{" "}
            <a href="https://github.com/norbertkross/langgraph-builder/tree/main/examples/catalog-migration">
              catalog migration walkthrough
            </a>
            .
          </p>
        </section>
        <section id="automation">
          <h2>Automations</h2>
          <p className="preview">
            <strong>Development preview.</strong> Scheduling requires a build
            with Automations. Use Run locally in the public GitHub build.
          </p>
          <p>
            Open the clock in a project or select{" "}
            <strong>Runs → Automations</strong>. Set a five-field UTC cron
            expression, a run brief, and a workspace. Choose{" "}
            <strong>Enable schedule</strong>. Each project has one schedule.
            Reopen it to edit, pause, resume, or remove it.
          </p>
          <pre>{`0 9 * * 1-5   Weekdays at 09:00 UTC
*/30 * * * *  Every 30 minutes
0 0 1 * *     First day of each month at midnight UTC`}</pre>
          <p>
            Keep Builder open and the machine awake. Runs use the latest saved
            workflow. Missed times and ticks while that workflow is running or
            waiting for approval are skipped. Scheduled runs carry a Cron label.
            Check model credentials after restarting the app.
          </p>
        </section>
        <section id="debug">
          <h2>Debug a run</h2>
          <p>
            Start with the run brief and revision in <strong>Runs</strong>.
            Follow the executed route, inspect the last successful output, then
            open the failing step. Check its workspace, arguments, and service
            availability. Fix the node in Builder and rerun with the same brief.
            Follow the <a href="/debug-ai-agents/">MCP debugging walkthrough</a>{" "}
            to test a skipped tool call.
          </p>
          <p>
            Review approval prompts before continuing. Custom Python runs as
            your local user. Configured models and MCP services receive the
            inputs sent to them. Keep secrets out of briefs and returned data.
          </p>
        </section>
        <section id="export">
          <h2>Python export</h2>
          <p>
            Use <strong>Python → Export ZIP</strong>. Edit{" "}
            <code>workflow.json</code> or <code>nodes/&lt;node_id&gt;.py</code>,
            then import the ZIP or extracted manifest as a new project. The
            original history stays with the original project. Changes to the
            standalone runtime take effect when running the export
            independently.
          </p>
        </section>
      </div>
    </main>
  );
}
