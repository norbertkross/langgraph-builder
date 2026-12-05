"""Load records from the legacy CSV catalog."""

import csv
from pathlib import Path


def load_catalog():
    path = Path(__file__).with_name("catalog.csv")
    with path.open(newline="", encoding="utf-8") as source:
        return [
            {
                "sku": row["sku"],
                "name": row["name"],
                "cents": int(row["cents"]),
                "active": row["active"] == "true",
            }
            for row in csv.DictReader(source)
        ]
