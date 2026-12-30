# Search strategy for LangGraph Builder

People comparing [visual agent builders](https://nmaroulis.github.io/agent-smith/) can see how an editor connects nodes and exports code. People looking for [agent observability](https://langfuse.com/blog/2024-07-ai-agent-observability-with-langfuse) need to see the decisions, tool calls and failures in a trace. Give each audience a concrete task they can try with the public build.

These queries are examples from search research. Use Search Console to measure actual demand.

| Page | Example query | What a visitor can do |
| --- | --- | --- |
| `/` | drag and drop AI agent builder | Try the two routes in the interactive demo |
| `/build-langgraph-workflows/` | visual LangGraph workflow builder | Add an approval, test both outcomes and export Python |
| `/debug-ai-agents/` | debug AI agent MCP tool calls | Reproduce a missing call and identify the first divergent step |
| `/ai-agent-monitoring/` | AI agent monitoring and tracing | Compare two execution traces and choose an integration method |
| `/docs/` | install LangGraph Builder on macOS | Build from source and run the template |

## After deployment

1. Confirm that HTTPS works without a certificate warning on [the homepage](https://builder.sailnex.com/) and that all five URLs in [the sitemap](https://builder.sailnex.com/sitemap.xml) return HTTP 200.
2. In [Google Search Console](https://search.google.com/search-console), select a verified property covering the subdomain. [Submit the sitemap](https://developers.google.com/search/docs/crawling-indexing/sitemaps/build-sitemap) and use URL Inspection to test the live homepage and guides. Check that Google's selected canonical matches each page once indexed.
3. In the [Performance report](https://developers.google.com/search/docs/monitor-debug/search-console-start), filter by page and examine the queries. Compare 28-day periods after indexing. Review non-branded queries separately from searches for the product name.
4. For pages with impressions and few clicks, compare the title and description with the task people searched for. For unexpected queries, add a worked example only when the app supports it. Check indexing and internal links before rewriting a page with no impressions.

## When adding a page

Follow [Google's SEO starter guide](https://developers.google.com/search/docs/fundamentals/seo-starter-guide). Add a distinct title, description and trailing-slash path in `app/seo.js`. Include guides in the `guides` array to update the homepage, related links and sitemap. Use a single descriptive heading and real steps from a reproducible example. Run `npm ci` and `npm run build` in `site/`, then check the exported HTML, `out/robots.txt` and `out/sitemap.xml`.
