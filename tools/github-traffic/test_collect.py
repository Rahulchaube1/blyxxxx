import json
from pathlib import Path
import subprocess
import tempfile
import time
import unittest
from unittest.mock import Mock, patch
import xml.etree.ElementTree as ET

from collect import allowlist, collect, previous_snapshot
from dashboard import card, readme, write_dashboard
from github_api import Failure, GitHub, OWNER, credential


NOW = "2026-11-29T12:34:56Z"
EARLIER = "2026-11-28T03:00:01Z"


def metadata(name="blyxxxx", repo_id=5, **changes):
    return {"name": name, "id": repo_id, "full_name": OWNER + "/" + name,
            "owner": {"login": OWNER}, "visibility": "public", "private": False,
            "forks_count": 2, "stargazers_count": 11, **changes}


class Reader:
    def __init__(self, replies):
        self.replies = iter(replies)
        self.paths = []
        self.rate = {"requests": 0}

    def get(self, path):
        self.paths.append(path)
        self.rate["requests"] += 1
        result = next(self.replies)
        if isinstance(result, Exception):
            raise result
        return result


class CollectorTest(unittest.TestCase):
    def test_top_level_period_uniques_and_zero(self):
        source = [[metadata()], [metadata()]]
        traffic = Reader([{"count": 10, "uniques": 2, "views": [{"uniques": 2}, {"uniques": 2}]},
                          {"count": 0, "uniques": 0, "clones": []}])
        index = collect({"blyxxxx": None}, {}, Reader(source), traffic, clock=lambda: NOW)
        row = index["repositories"]["blyxxxx"]
        self.assertEqual((row["views"]["uniques"], row["clones"]["count"], row["stars"]), (2, 0, 11))
        self.assertEqual(index["totals"]["clones"], {"count": 0, "current": 1, "stale": 0, "unavailable": 0})
        self.assertNotIn("uniques", index["totals"]["views"])
        self.assertTrue(all(p.startswith("/repos/" + OWNER + "/blyxxxx/traffic/") for p in traffic.paths))
        ET.fromstring(card(row))
        self.assertIn('<a name="blyxxxx"></a>', readme(index))

    def test_partial_request_keeps_last_success_only_and_rotates(self):
        prior = {"blyxxxx": {"id": 5, "views": {"observed_at": EARLIER, "attempted_at": EARLIER,
                                                "count": 8, "uniques": 3}}}
        traffic = Reader([Failure("rate_limited", stop=True)])
        idx = collect({"blyxxxx": 5}, prior, Reader([[metadata()], [metadata()]]), traffic, clock=lambda: NOW)
        row = idx["repositories"]["blyxxxx"]
        self.assertIn("/clones?", traffic.paths[0])
        self.assertEqual(row["views"], dict(count=8, uniques=3, observed_at=EARLIER, attempted_at=EARLIER,
                                            status="stale", reason="rate_limited"))
        self.assertEqual(row["clones"]["status"], "unavailable")
        self.assertIsNone(row["clones"]["count"])
        self.assertIsNone(idx["totals"]["views"]["count"])
        self.assertIn("Cached 2026-11-28", card(row))
        changed_time = dict(row, views=dict(row["views"], observed_at="2026-11-28T17:00:00Z"))
        self.assertEqual(card(row), card(changed_time))

    def test_missing_credentials_keep_pub_metadata_and_no_traffic(self):
        idx = collect({"blyxxxx": None}, {}, Reader([[metadata()]]), None, clock=lambda: NOW)
        row = idx["repositories"]["blyxxxx"]
        self.assertEqual((row["views"]["reason"], row["stars"]), ("credentials_missing", 11))
        self.assertIn("—", card(row))

    def test_server_cooldown_survives_an_hourly_rerun(self):
        future = int(time.time()) + 7200
        traffic = Reader([])
        idx = collect({"blyxxxx": 5}, {}, Reader([[metadata()]]), traffic, retry_after=future)
        self.assertEqual(traffic.paths, [])
        self.assertEqual(idx["traffic_retry_after_unix"], future)
        self.assertEqual(idx["repositories"]["blyxxxx"]["views"]["reason"], "rate_limited")

    def test_private_and_transferred_are_never_fetched(self):
        public = metadata("ok", 1)
        forged = [metadata("private", private=True, visibility="private"),
                  metadata("transferred", owner={"login": "elsewhere"}),
                  metadata("wrong-full-name", full_name="elsewhere/repo"), metadata("renamed", 10)]
        verified = Reader([[public, *forged], []])  # The one visible repository went private before publication.
        traffic = Reader([{"count": 1, "uniques": 1}] * 2)
        wanted = {x["name"]: (11 if x["name"] == "renamed" else None) for x in [public, *forged]}
        index = collect(wanted, {}, verified, traffic, clock=lambda: NOW)
        self.assertEqual(index["repositories"], {})
        self.assertTrue(all("/ok/traffic/" in path for path in traffic.paths))

    def test_bad_cache_never_leaks_into_output_and_reused_name_drops_history(self):
        old = {"blyxxxx": {"id": 5, "views": {"observed_at": EARLIER, "count": 4, "uniques": False},
                                            "clones": {"observed_at": "<script>secret</script>", "count": 4, "uniques": 4}}}
        idx = collect({"blyxxxx": None}, old, Reader([[metadata()]]), None, clock=lambda: NOW)
        self.assertNotIn("secret", json.dumps(idx))
        self.assertIsNone(idx["repositories"]["blyxxxx"]["views"]["count"])
        old["blyxxxx"]["views"]["uniques"] = 2
        idx = collect({"blyxxxx": None}, old, Reader([[metadata(repo_id=9)]]), None, clock=lambda: NOW)
        self.assertIsNone(idx["repositories"]["blyxxxx"]["views"]["count"])

    def test_invalid_allowlists_fail_closed(self):
        for item in ["../repository", "x/y", "a\nsecret", "x?y", ".", "..", "<script>",
                     metadata(private=True), metadata(owner="other"), metadata(full_name="other/repo")]:
            with self.subTest(item=item), self.assertRaises(Failure):
                allowlist({"owner": OWNER, "repositories": [item]})
        with self.assertRaises(Failure):
            allowlist({"owner": OWNER, "repositories": ["repo", "REPO"]})
        self.assertEqual(allowlist({"owner": OWNER, "repositories": [metadata()]}), {"blyxxxx": 5})

    def test_atomic_outputs_purge_withdrawn_repository_and_read_back(self):
        idx = collect({"blyxxxx": 5}, {}, Reader([[metadata()]]), None, clock=lambda: NOW)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_dashboard(out, idx, set())
            old = previous_snapshot(out)["repositories"]
            before = (out / "cards/blyxxxx.svg").stat().st_mtime_ns
            write_dashboard(out, idx, set(old))
            self.assertEqual(before, (out / "cards/blyxxxx.svg").stat().st_mtime_ns)
            new = collect({"blyxxxx": 5}, old, Reader([[]]), None, clock=lambda: NOW)
            write_dashboard(out, new, set(old))
            self.assertFalse((out / "cards/blyxxxx.svg").exists())
            self.assertEqual(previous_snapshot(out)["repositories"], {})

    def test_scope_redaction_and_rate_bounds(self):
        with patch.dict("os.environ", {"GH_TOKEN": "line\nbreak"}):
            self.assertIsNone(credential("env"))
        result = subprocess.CompletedProcess([], 0, b"protocol=https\npassword=private-test-value\n")
        with patch("github_api.subprocess.run", return_value=result) as helper:
            self.assertEqual(credential("git"), "private-test-value")
            self.assertNotIn("private-test-value", str(helper.call_args))
        client = GitHub("private-test-value", 10**12, pace=0)
        for path in ["/users/Rahulchaube1/repos", "https://other.invalid", "/repos/evil/x/traffic/views?per=day"]:
            with self.assertRaises(ValueError):
                client.get(path)
        response = Mock(status=429)
        response.getheaders.return_value = [("Retry-After", "900")]
        response.read.return_value = b'{"message":"private-test-value"}'
        connection = Mock()
        connection.getresponse.return_value = response
        with patch("github_api.http.client.HTTPSConnection", return_value=connection) as factory:
            with self.assertRaises(Failure) as problem:
                client.get("/repos/Rahulchaube1/blyxxxx/traffic/views?per=day")
            self.assertEqual(str(problem.exception), "rate_limited")
            self.assertEqual(factory.call_args.args[0], "api.github.com")
            self.assertTrue(problem.exception.stop)
            self.assertEqual(client.rate["requests"], 1)


if __name__ == "__main__":
    unittest.main()
