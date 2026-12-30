export const origin = "https://builder.sailnex.com";
export const brand = "LangGraph Builder";

export const home = {
  path: "/",
  title: "Drag-and-Drop AI Agent Builder",
  description:
    "Build LangGraph workflows on a visual canvas for macOS. Run agents locally, monitor tool calls, debug execution traces and export your graph to Python.",
};

export const docs = {
  path: "/docs/",
  title: "macOS Setup and Workflow Docs",
  description:
    "Install LangGraph Builder from source on macOS, configure OpenAI or Ollama, inspect a local run, and export or import Python workflows.",
  image: "/python.png",
};

export const buildGuide = {
  path: "/build-langgraph-workflows/",
  title: "Build a Visual LangGraph Workflow",
  description:
    "Build a support triage agent with drag-and-drop nodes. Test two routes, add human approval and export a Python project without needing a model API key.",
};

export const debugGuide = {
  path: "/debug-ai-agents/",
  title: "Debug AI Agents and MCP Tool Calls",
  description:
    "Follow a real LangGraph execution trace to find a skipped tool, a pending approval or an unreachable MCP server. Reproduce the issue with a local example.",
  image: "/runs.png",
};

export const monitorGuide = {
  path: "/ai-agent-monitoring/",
  title: "AI Agent Monitoring and Tracing",
  description:
    "Monitor AI agent runs locally, compare routes and step outputs, and learn how OpenTelemetry traces differ from checkpoint replay in an existing app.",
  image: "/runs.png",
};

export const guides = [buildGuide, debugGuide, monitorGuide];

export function pageMetadata({
  path,
  title,
  description,
  image = "/builder.png",
}) {
  const url = new URL(path, origin).href;
  const name = `${title} | ${brand}`;
  const preview = new URL(image, origin).href;
  return {
    title: name,
    description,
    alternates: { canonical: url },
    openGraph: {
      type: path === "/" || path === docs.path ? "website" : "article",
      siteName: brand,
      title: name,
      description,
      url,
      images: [{ url: preview, width: 1440, height: 919 }],
    },
    twitter: {
      card: "summary_large_image",
      title: name,
      description,
      images: [preview],
    },
  };
}

export function JsonLd({ data }) {
  return (
    <script
      type="application/ld+json"
      dangerouslySetInnerHTML={{
        __html: JSON.stringify({
          "@context": "https://schema.org",
          ...data,
        }).replace(/</g, "\\u003c"),
      }}
    />
  );
}
