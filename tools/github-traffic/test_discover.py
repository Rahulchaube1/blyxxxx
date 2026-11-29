import unittest

from discover import OWNER, registry_sources, repository_name, select


def row(name, description="", fork=False):
    return {"name": name, "full_name": f"{OWNER}/{name}", "fork": fork, "description": description}


class DiscoveryTests(unittest.TestCase):
    def test_scope_and_new_projects(self):
        rows = {r["name"]: r for r in (
            row("package"), row("third-party", fork=True), row("homebrew-blyx"),
            row("personal", "Contains unrelated releases and a link to Blyx."),
            row("my-app", "Forecasts demand. Written in Blyx with BlyxTorch."),
            row("blyx-converter", "An image converter for Blyx."),
            row("blyx-namesake", "An unrelated clothing brand."),
        )}
        sources = {"packages/p": {"version": "1", "repositories": ["package", "third-party"]}}
        self.assertEqual([x["name"] for x in select(rows, sources)],
                         ["blyx-converter", "homebrew-blyx", "my-app", "package"])

    def test_distinct_first_party_sources_and_new_versions(self):
        calls = []
        def get(key):
            calls.append(key)
            if key == "index.json":
                return {"schema": 1, "packages": [{"slug": "p", "latest": "2"}], "tools": [{"slug": "t", "latest": "1"}]}
            self.assertEqual(key, "packages/p.json")
            return {"slug": "p", "latest": "2", "versions": [
                {"repository": f"https://github.com/{OWNER}/previous"},
                {"repository": f"https://github.com/{OWNER}/new"},
                {"repository": "https://github.com/other/external"},
            ]}
        previous = {"tools/t": {"version": "1", "repositories": ["tools"]},
                    "packages/p": {"version": "1", "repositories": ["previous"]}}
        actual = registry_sources(previous, get)
        self.assertEqual(actual["packages/p"]["repositories"], ["new", "previous"])
        self.assertEqual(actual["tools/t"], previous["tools/t"])
        self.assertCountEqual(calls, ["index.json", "packages/p.json"])
        self.assertIsNone(repository_name(f"https://github.com.invalid/{OWNER}/bad"))
        self.assertIsNone(repository_name(f"https://github.com/{OWNER}/bad/tree/main"))


if __name__ == "__main__":
    unittest.main()
