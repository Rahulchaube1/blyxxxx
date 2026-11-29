"""Bounded, sequential reads from the public GitHub API and its repository traffic endpoints."""
from datetime import timezone
from email.utils import parsedate_to_datetime
import http.client
import json
import math
import os
import re
import subprocess
import time


OWNER = "Rahulchaube1"
NAME = re.compile(r"[A-Za-z0-9_.-]{1,100}\Z", re.ASCII)
PUBLIC_ROUTE = re.compile(r"/users/Rahulchaube1/repos\?type=owner&sort=full_name&direction=asc&per_page=100&page=[1-9][0-9]*\Z")
TRAFFIC_ROUTE = re.compile(r"/repos/Rahulchaube1/[A-Za-z0-9_.-]{1,100}/traffic/(views|clones)\?per=day\Z")


class Failure(Exception):
    """Reasons are fixed public status codes. Never expose an HTTP body or credential error."""

    def __init__(self, reason, stop=False):
        super().__init__(reason)
        self.reason = reason
        self.stop = stop


def valid_name(name):
    return isinstance(name, str) and bool(NAME.fullmatch(name)) and name not in {".", ".."}


def credential(mode):
    if mode == "git":
        env = {key: value for key, value in os.environ.items()
               if not key.startswith(("GIT_TRACE", "GCM_TRACE"))}
        env.update(GIT_TERMINAL_PROMPT="0", GCM_INTERACTIVE="Never")
        try:
            result = subprocess.run(
                ["git", "-c", "credential.interactive=never", "credential", "fill"],
                input=b"protocol=https\nhost=github.com\n\n", stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL, env=env, timeout=25, check=False,
            )
        except (OSError, subprocess.TimeoutExpired):
            return None
        fields = dict(line.split(b"=", 1) for line in result.stdout.splitlines() if b"=" in line)
        value = fields.get(b"password", b"").decode("ascii", "ignore") if result.returncode == 0 else ""
    else:
        value = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN", "")
    return value if value and len(value) <= 8192 and all(33 <= ord(char) < 127 for char in value) else None


def number(value, default):
    try:
        return int(value)
    except (TypeError, ValueError, OverflowError):
        return default


def retry_seconds(value, now):
    if not value:
        return None
    seconds = number(value, None)
    if seconds is not None:
        return max(0, seconds)
    try:
        return max(0, parsedate_to_datetime(value).astimezone(timezone.utc).timestamp() - now)
    except (ValueError, TypeError, OverflowError):
        return None


class GitHub:
    def __init__(self, token, deadline, *, pace=0.35, public_catalog=False):
        self.token = token
        self.catalog_only = public_catalog or not token
        self.deadline = deadline
        self.pace = pace
        self.next_read = 0.0
        self.connection = None
        self.rate = {"requests": 0, "remaining": None, "reset_unix": None, "retry_after_unix": None}

    def close(self):
        if self.connection:
            self.connection.close()
            self.connection = None

    def wait(self, delay, reason):
        if delay > 95 or time.monotonic() + delay >= self.deadline:
            raise Failure(reason, stop=True)
        if delay > 0:
            time.sleep(delay)

    def get(self, path):
        route = PUBLIC_ROUTE if self.catalog_only else TRAFFIC_ROUTE
        if not route.fullmatch(path) or "/../" in path or "/./" in path:
            raise ValueError("unexpected GitHub API route")
        headers = {"Accept": "application/vnd.github+json", "User-Agent": "Blyx-GitHub-Traffic",
                   "X-GitHub-Api-Version": "2026-03-10", "Cache-Control": "no-cache"}
        if self.token:
            headers["Authorization"] = "Bearer " + self.token
        for attempt in range(3):
            self.wait(max(0, self.next_read - time.monotonic()), "time_budget")
            now = time.time()
            remaining, reset = self.rate["remaining"], self.rate["reset_unix"]
            if remaining is not None and reset and remaining <= (20 if self.token else 0) and reset >= now:
                self.rate["retry_after_unix"] = reset + 1
                self.wait(reset + 1 - now, "rate_limited")
            timeout = max(1, min(18, self.deadline - time.monotonic()))
            if not self.connection:
                self.connection = http.client.HTTPSConnection("api.github.com", timeout=timeout)
            self.rate["requests"] += 1
            try:
                if self.connection.sock:
                    self.connection.sock.settimeout(timeout)
                self.connection.request("GET", path, headers=headers)
                response = self.connection.getresponse()
                status = response.status
                limits = {k.lower(): v for k, v in response.getheaders()}
                raw = response.read(4_000_001)
            except (http.client.HTTPException, OSError):
                self.close()
                if attempt == 2:
                    raise Failure("network_error") from None
                self.wait(2 ** attempt, "time_budget")
                continue
            finally:
                self.next_read = time.monotonic() + self.pace
            self.rate["remaining"] = number(limits.get("x-ratelimit-remaining"), None)
            self.rate["reset_unix"] = number(limits.get("x-ratelimit-reset"), None)
            if len(raw) > 4_000_000:
                self.close()
                raise Failure("invalid_response")
            if status == 200:
                self.rate["retry_after_unix"] = None
                try:
                    return json.loads(raw)
                except (ValueError, UnicodeError):
                    raise Failure("invalid_response") from None
            if status == 401:
                raise Failure("authentication_failed", stop=True)
            delay = retry_seconds(limits.get("retry-after"), time.time())
            lowered = raw[:16384].lower()
            limited = status == 429 or (status == 403 and (delay is not None or
                      self.rate["remaining"] == 0 or b"rate limit" in lowered or b"abuse" in lowered))
            if limited:
                if self.rate["remaining"] == 0 and self.rate["reset_unix"]:
                    delay = max(delay or 0, self.rate["reset_unix"] + 1 - time.time())
                delay = delay if delay is not None else 60 * (2 ** attempt)
                self.rate["retry_after_unix"] = math.ceil(time.time() + delay)
                if attempt == 2:
                    raise Failure("rate_limited", stop=True)
                self.wait(delay, "rate_limited")
                continue
            if status in {500, 502, 503, 504}:
                if attempt == 2:
                    raise Failure("service_unavailable")
                self.wait(delay if delay is not None else 2 ** attempt, "time_budget")
                continue
            if status == 403:
                raise Failure("access_denied")
            if status in {301, 302, 307, 308, 404, 410}:
                raise Failure("not_available")
            raise Failure("api_error")


def public_repositories(client, wanted):
    found = {}
    for page in range(1, 101):
        batch = client.get(f"/users/{OWNER}/repos?type=owner&sort=full_name&direction=asc&per_page=100&page={page}")
        if not isinstance(batch, list) or len(batch) > 100:
            raise Failure("invalid_public_catalog")
        for item in batch:
            if not isinstance(item, dict):
                raise Failure("invalid_public_catalog")
            name = item.get("name")
            if not valid_name(name) or name.lower() not in wanted:
                continue
            if item.get("private") is not False or item.get("visibility") != "public":
                continue
            owner = item.get("owner")
            if not isinstance(owner, dict) or str(owner.get("login")).lower() != OWNER.lower():
                continue
            if str(item.get("full_name")).lower() != f"{OWNER}/{name}".lower():
                continue
            stats = [item.get(key) for key in ("id", "stargazers_count", "forks_count")]
            if not all(type(x) is int and x >= 0 for x in stats) or stats[0] == 0:
                raise Failure("invalid_public_catalog")
            expected_id = wanted[name.lower()]
            if expected_id is not None and expected_id != stats[0]:
                continue
            found[name.lower()] = {"id": stats[0], "name": name, "stars": stats[1], "forks": stats[2]}
        if len(batch) < 100:
            return found
    raise Failure("public_catalog_page_limit")
