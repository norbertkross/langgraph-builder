import { BookOpen, ShieldCheck, Cpu, Database, Terminal } from "lucide-react";
import { Gallery, Trace } from "./controls";
import { brand, guides, home, JsonLd, origin, pageMetadata } from "./seo";

export const metadata = pageMetadata(home);

export default function Home() {
  return (
    <main>
      <JsonLd data={{ "@type": "WebSite", name: brand, url: origin + "/" }} />
      <section className="hero">
        <div className="wrap split">
          <div className="intro">
            <h1>
              Drag-and-drop <em>AI agent builder</em>
            </h1>
            <p>
              Connect agents and tools on a LangGraph canvas. Run workflows on
              your Mac, debug each step, and export the graph to Python.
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
              <ShieldCheck />
              <h3>Tool approvals</h3>
              <p>
                Review requests to call an MCP tool, run a terminal command or
                execute custom Python before you let the workflow continue.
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
      <section className="wrap guide-list" id="guides">
        <h2>Build, debug, and monitor AI agents</h2>
        <div className="facts">
          {guides.map(({ title, path, description }) => (
            <article key={path}>
              <h3>
                <a href={path}>
                  {title} <span aria-hidden="true">→</span>
                </a>
              </h3>
              <p>{description}</p>
            </article>
          ))}
        </div>
      </section>
      <section className="wrap handoff">
        <div>
          <h2>Bring your own stack</h2>
          <p>
            Connect your existing project through a workflow adapter. Inspect
            each step in Runs, from the first input to the final test result.
          </p>
        </div>
        <a className="button primary" href="/docs/#bring-your-stack">
          Connect a project
        </a>
      </section>
    </main>
  );
}
