import { Github, Workflow } from "lucide-react";
import "./style.css";

export const metadata = {
  title: "LangGraph Builder — Visual workflows for AI agents",
  description:
    "Build, run and debug LangGraph workflows locally with a native macOS editor. Trace steps, approve tools and export to Python.",
};

export default function Layout({ children }) {
  return (
    <html lang="en">
      <body>
        <header>
          <nav className="wrap">
            <a className="brand" href="/">
              <span>
                <Workflow size={24} />
              </span>
              LangGraph Builder
            </a>
            <div className="links">
              <a href="/#workbench">Product</a>
              <a href="/docs/">Docs</a>
              <a href="/docs/#bring-your-stack">AI guide</a>
              <a
                className="github"
                href="https://github.com/norbertkross/langgraph-builder"
              >
                <Github size={18} />
                GitHub
              </a>
            </div>
          </nav>
        </header>
        {children}
        <footer>
          <div className="wrap">
            <a className="brand" href="/">
              <Workflow size={23} />
              LangGraph Builder
            </a>
            <a href="/docs/">Documentation</a>
            <a href="https://github.com/norbertkross/langgraph-builder/issues">
              Report an issue
            </a>
            <a href="https://github.com/norbertkross/langgraph-builder/blob/main/LICENSE">
              MIT License
            </a>
          </div>
        </footer>
      </body>
    </html>
  );
}
