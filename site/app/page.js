import { BookOpen, Clock3, Cpu, Database, Terminal } from "lucide-react";
import { Gallery, Trace } from "./controls";

export default function Home() {
  return (
    <main>
      <section className="hero">
        <div className="wrap split">
          <div className="intro">
            <h1>
              Build, run, and inspect <em>AI workflows.</em>
            </h1>
            <p>
              Connect LangGraph agents on a canvas. Run them on your Mac and
              trace each decision, tool call, and approval.
            </p>
            <div className="actions">
              <a className="button primary" href="/docs/#build">
                <Terminal size={19} />
                Get started
              </a>
              <a className="button" href="/docs/">
                <BookOpen size={18} />
                Read the docs
              </a>
            </div>
            <div className="meta">
              Native macOS app <b>·</b> Rust + GPUI <b>·</b> MIT licensed
            </div>
          </div>
          <Trace />
        </div>
      </section>
      <section className="wrap workbench" id="workbench">
        <h2>From canvas to execution trace</h2>
        <Gallery />
      </section>
      <section className="local">
        <div className="wrap">
          <h2>A small desktop footprint</h2>
          <div className="facts">
            <article>
              <Cpu />
              <h3>61 MiB app bundle</h3>
              <p>
                The native interface runs on Rust and GPUI. The Python
                environment adds about 88 MiB on first run.
              </p>
            </article>
            <article>
              <Database />
              <h3>Local run history</h3>
              <p>
                SQLite keeps projects, revisions used in runs, and step outputs
                on your Mac. Start with the included offline template.
              </p>
            </article>
            <article>
              <Clock3 />
              <h3>Scheduled checks</h3>
              <p>
                Run a workflow on a cron schedule while Builder is open. Review
                requests for approval in the same trace.
              </p>
            </article>
          </div>
          <p className="note">
            Approximate disk usage measured on an Apple silicon development
            build. Build tools, the Python interpreter, model weights, and
            project data are separate.
          </p>
        </div>
      </section>
      <section className="wrap handoff">
        <div>
          <h2>Bring your own stack</h2>
          <p>
            Send OpenTelemetry traces from an existing project. Add checkpoints
            to pause, edit state, and replay a run from a specific step.
          </p>
        </div>
        <a className="button primary" href="/docs/#monitor">
          Connect a project
        </a>
      </section>
    </main>
  );
}
