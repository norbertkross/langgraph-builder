"""Public catalog queries used by the storefront."""

from records import load_catalog


def active_skus():
    return sorted(row["sku"] for row in load_catalog() if row["active"])


def price_cents(sku):
    return next((row["cents"] for row in load_catalog() if row["sku"] == sku), None)


def product_name(sku):
    return next((row["name"] for row in load_catalog() if row["sku"] == sku), None)
