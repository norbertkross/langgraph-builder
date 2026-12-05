"""Serve the sample's read-only migration contract over MCP."""

from pathlib import Path

from mcp.server.fastmcp import FastMCP

server = FastMCP(
    "Catalog migration contract",
    host="127.0.0.1",
    port=18765,
    stateless_http=True,
    json_response=True,
)


@server.tool()
def catalog_contract() -> str:
    """Return the public behavior this sample migration must preserve."""
    return (Path(__file__).parent / "workspace" / "contract.md").read_text(encoding="utf-8")


if __name__ == "__main__":
    server.run(transport="streamable-http")
