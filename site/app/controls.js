"use client";

import { useState } from "react";
import {
  Check,
  Copy,
  Sparkles,
  BookOpen,
  Plug,
  Play,
  Code2,
  Workflow,
  Activity,
  Square,
} from "lucide-react";

export function CopyButton({ value, label = "Copy Markdown" }) {
  const [status, setStatus] = useState("");
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setStatus("Copied");
    } catch {
      setStatus("Select the text to copy");
    }
    setTimeout(() => setStatus(""), 3000);
  }
  return (
    <button
      type="button"
      className="button copy"
      onClick={copy}
      aria-live="polite"
    >
      {status === "Copied" ? <Check size={17} /> : <Copy size={17} />}{" "}
      {status || label}
    </button>
  );
}

const views = [
  [
    "Builder",
    Workflow,
    "Connect nodes on the canvas and configure their behavior in the Inspector.",
    "Support triage graph with the triage agent selected",
  ],
  [
    "Runs",
    Activity,
    "Follow the execution trace, inspect a tool call and see which tests passed.",
    "Catalog migration run showing an MCP approval and successful test results",
  ],
  [
    "Python",
    Code2,
    "Inspect the generated project, export a ZIP or import your edits as a new project.",
    "Python source preview with workflow export controls",
  ],
];

export function Gallery() {
  const [selected, select] = useState(0);
  const [name, , description, alt] = views[selected];
  return (
    <div className="gallery">
      <div className="tabs">
        {views.map(([tab, Icon], i) => (
          <button
            key={tab}
            aria-pressed={i === selected}
            onClick={() => select(i)}
          >
            <Icon size={16} />
            {tab}
          </button>
        ))}
      </div>
      <p aria-live="polite">{description}</p>
      <a
        href={"/" + name.toLowerCase() + ".png"}
        aria-label={"Open full-size " + name + " screenshot"}
      >
        <img
          width="1440"
          height="919"
          loading="lazy"
          alt={alt}
          src={"/" + name.toLowerCase() + ".png"}
        />
      </a>
    </div>
  );
}

export function Trace() {
  const [repo, setRepo] = useState(false);
  return (
    <div
      className="demo"
      aria-label="Interactive example of a support workflow"
    >
      <div className="diagram">
        <div className="endpoint start">
          <Play size={13} fill="currentColor" />
          Start
        </div>
        <div className="stem" />
        <div className="node">
          <span className="violet">
            <Sparkles />
          </span>
          <div>
            <strong>Triage agent</strong>
            <small>Classify question</small>
          </div>
          <Check className="done" />
        </div>
        <div className="branches">
          <i className={!repo ? "lit" : ""} />
          <i className={repo ? "lit" : ""} />
        </div>
        <div className="choices">
          <button
            className="node"
            aria-pressed={!repo}
            onClick={() => setRepo(false)}
          >
            <span className="blue">
              <BookOpen />
            </span>
            <div>
              <strong>Search docs</strong>
              <small>Retrieval</small>
            </div>
          </button>
          <button
            className="node"
            aria-pressed={repo}
            onClick={() => setRepo(true)}
          >
            <span className="amber">
              <Plug />
            </span>
            <div>
              <strong>Search repo</strong>
              <small>MCP tool</small>
            </div>
          </button>
        </div>
        <div className="branches merge">
          <i className={!repo ? "lit" : ""} />
          <i className={repo ? "lit" : ""} />
        </div>
        <div className="node">
          <span className="violet">
            <Sparkles />
          </span>
          <div>
            <strong>Draft answer</strong>
            <small>{repo ? "Cite source files" : "Cite documentation"}</small>
          </div>
          <Check className="done" />
        </div>
        <div className="stem" />
        <div className="endpoint end">
          <Square size={11} fill="currentColor" />
          End
        </div>
      </div>
      <p className="hint" aria-live="polite">
        Example trace · {repo ? "Repository" : "Docs"} route selected
      </p>
    </div>
  );
}
