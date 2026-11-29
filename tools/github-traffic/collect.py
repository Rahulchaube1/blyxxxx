"""Collect public Blyx repository traffic and render an existing or new dashboard checkout."""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import re
import sys
import time

from dashboard import totals, write_dashboard
from github_api import Failure, GitHub, OWNER, credential, public_repositories, valid_name


KINDS = ("views", "clones")
STAMP = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z\Z")


def utc():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def is_count(value):
    return type(value) is int and 0 <= value <= 2**63 - 1


def is_time(value):
    if not isinstance(value, str) or not STAMP.fullmatch(value):
        return False
    try:
        datetime.fromisoformat(value[:-1] + "+00:00")
        return True
    except ValueError:
        return False


def read_json(path, error):
    try:
        if path.is_symlink() or path.stat().st_size > 64_000_000:
            raise Failure(error)
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, ValueError):
        raise Failure(error) from None


def allowlist(data):
    if not isinstance(data, dict) or str(data.get("owner")).lower() != OWNER.lower():
        raise Failure("invalid_allowlist_owner")
    items = data.get("repositories")
    if not isinstance(items, list) or not items:
        raise Failure("empty_or_invalid_allowlist")
    wanted = {}
    for item in items:
        metadata = item if isinstance(item, dict) else {"name": item}
        name = metadata.get("name")
        if not valid_name(name) or name.lower() in wanted:
            raise Failure("invalid_or_duplicate_repository_name")
        full_name = str(metadata.get("full_name", f"{OWNER}/{name}")).lower()
        owner = metadata.get("owner", OWNER)
        if isinstance(owner, dict):
            owner = owner.get("login")
        if str(owner).lower() != OWNER.lower() or full_name != f"{OWNER}/{name}".lower():
            raise Failure("foreign_repository_in_allowlist")
        if metadata.get("private", False) is not False or metadata.get("visibility", "public") != "public":
            raise Failure("nonpublic_repository_in_allowlist")
        repo_id = metadata.get("id")
        if repo_id is not None and (not is_count(repo_id) or repo_id == 0):
            raise Failure("invalid_repository_id")
        wanted[name.lower()] = repo_id
    return wanted


def previous_snapshot(output):
    path = output / "index.json"
    if not path.exists() and not path.is_symlink():
        return {"repositories": {}, "traffic_retry_after_unix": None}
    index = read_json(path, "invalid_previous_snapshot")
    if (not isinstance(index, dict) or index.get("owner") != OWNER or index.get("schema_version") != 1 or
            not isinstance(index.get("repositories"), dict)):
        raise Failure("invalid_previous_snapshot")
    if not all(valid_name(n) and isinstance(row, dict) for n, row in index["repositories"].items()):
        raise Failure("invalid_previous_snapshot")
    return index


def values(data):
    if not isinstance(data, dict):
        raise Failure("invalid_response")
    count, uniques = data.get("count"), data.get("uniques")
    if not (is_count(count) and is_count(uniques) and uniques <= count):
        raise Failure("invalid_response")
    return count, uniques


def last_observation(prior):
    result = {"count": None, "uniques": None, "observed_at": None, "attempted_at": None,
              "status": "unavailable", "reason": None}
    if not isinstance(prior, dict):
        return result
    if is_time(prior.get("attempted_at")):
        result["attempted_at"] = prior["attempted_at"]
    if is_time(prior.get("observed_at")):
        try:
            count, uniques = values(prior)
        except Failure:
            return result
        result.update(count=count, uniques=uniques, observed_at=prior["observed_at"], status="stale")
    return result


def collect(wanted, previous, public_client, traffic_client, *, clock=utc, retry_after=None):
    initial = public_repositories(public_client, wanted)
    old = {name.lower(): row for name, row in previous.items()}
    rows = {}
    for key, info in initial.items():
        prior = old.get(key, {})
        if prior.get("id") != info["id"]:
            prior = {}
        rows[key] = {**info, **{kind: last_observation(prior.get(kind)) for kind in KINDS}}
    # Rotate interrupted sweeps toward the endpoints least recently attempted.
    jobs = sorted((row[kind]["attempted_at"] or "", key, rank, kind)
                  for key, row in rows.items() for rank, kind in enumerate(KINDS))
    halted = None if traffic_client else "credentials_missing"
    if is_count(retry_after) and retry_after > time.time():
        halted = "rate_limited"
    else:
        retry_after = None
    transient = 0
    for _, key, _, kind in jobs:
        metric = rows[key][kind]
        if halted:
            metric["reason"] = halted
            continue
        before = traffic_client.rate["requests"]
        try:
            data = traffic_client.get(f"/repos/{OWNER}/{initial[key]['name']}/traffic/{kind}?per=day")
            count, uniques = values(data)
        except Failure as error:
            metric["reason"] = error.reason
            if traffic_client.rate["requests"] > before:
                metric["attempted_at"] = clock()
            transient = transient + 1 if error.reason in {"network_error", "service_unavailable"} else 0
            if error.stop or transient >= 4:
                halted = error.reason
        else:
            stamp = clock()
            metric.update(count=count, uniques=uniques, observed_at=stamp, attempted_at=stamp,
                          status="current", reason=None)
            transient = 0
    # A rename, transfer, deletion or change of visibility during the scan withdraws that repository.
    final = public_repositories(public_client, wanted) if traffic_client and traffic_client.rate["requests"] else initial
    confirmed = {}
    for key in sorted(rows):
        info = final.get(key)
        if info and info["id"] == initial[key]["id"]:
            confirmed[info["name"]] = {**rows[key], **info}
    if traffic_client and traffic_client.rate.get("retry_after_unix"):
        retry_after = traffic_client.rate["retry_after_unix"]
    return {"schema_version": 1, "owner": OWNER, "fetched_at": clock(), "window_days": 14,
            "traffic_retry_after_unix": retry_after,
            "totals": totals(confirmed), "repositories": confirmed}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repositories", required=True, type=Path, help="Blyx public repository inventory JSON")
    parser.add_argument("--output", required=True, type=Path, help="Existing or new dashboard checkout")
    parser.add_argument("--auth", choices=("env", "git"), default="env", help="GH_TOKEN/GITHUB_TOKEN or Git's github.com credential helper")
    parser.add_argument("--budget-seconds", type=int, default=2700, help="Wall-clock collection budget (default 2700)")
    args = parser.parse_args()
    if not 15 <= args.budget_seconds <= 86400:
        parser.error("--budget-seconds must be between 15 and 86400")
    end = time.monotonic() + args.budget_seconds
    public = GitHub(None, end)
    traffic = None
    try:
        wanted = allowlist(read_json(args.repositories, "unreadable_allowlist"))
        if args.output.is_symlink() or (args.output / "cards").is_symlink():
            raise Failure("unsafe_output_directory")
        previous = previous_snapshot(args.output)
        prior = previous["repositories"]
        token = credential(args.auth)
        if token:
            traffic = GitHub(token, end - min(90, args.budget_seconds / 4))
        index = collect(wanted, prior, public, traffic, retry_after=previous.get("traffic_retry_after_unix"))
        write_dashboard(args.output, index, set(prior))
        t = index["totals"]
        omitted = len(wanted) - t["repositories"]
        partial = omitted or any(t[k]["current"] < t["repositories"] for k in KINDS)
        reasons = {}
        for row in index["repositories"].values():
            for kind in KINDS:
                reason = row[kind]["reason"]
                if reason:
                    reasons[reason] = reasons.get(reason, 0) + 1
        summary = {"status": "partial" if partial else "complete", "fetched_at": index["fetched_at"],
                   "totals": t, "not_confirmed_public": omitted, "endpoint_failures": reasons,
                   "public_api": public.rate, "traffic_api": traffic.rate if traffic else None}
        print(json.dumps(summary, separators=(",", ":")))
        return 0
    except (Failure, OSError, ValueError) as error:
        reason = error.reason if isinstance(error, Failure) else "local_output_error"
        print(json.dumps({"status": "error", "reason": reason, "public_api": public.rate,
                          "traffic_api": traffic.rate if traffic else None}, separators=(",", ":")))
        return 1
    finally:
        public.close()
        if traffic:
            traffic.close()


if __name__ == "__main__":
    sys.exit(main())
