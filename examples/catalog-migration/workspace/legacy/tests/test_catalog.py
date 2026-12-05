import unittest

from inventory import active_skus, price_cents, product_name
from records import load_catalog


class CatalogContract(unittest.TestCase):
    def test_active_skus_exclude_retired_records(self):
        self.assertEqual(active_skus(), ["BK-001", "PN-002", "TB-003"])

    def test_prices_remain_in_cents(self):
        self.assertEqual(price_cents("PN-002"), 125)

    def test_missing_sku_returns_none(self):
        self.assertIsNone(price_cents("UNKNOWN"))

    def test_quoted_name_keeps_its_comma(self):
        self.assertEqual(product_name("TB-003"), "Tabs, assorted")

    def test_record_types(self):
        first = load_catalog()[0]
        self.assertIs(type(first["cents"]), int)
        self.assertIs(type(first["active"]), bool)


if __name__ == "__main__":
    unittest.main()
