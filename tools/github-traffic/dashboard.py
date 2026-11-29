"""Present repository traffic snapshots as readable Markdown and self-contained SVG."""
from html import escape
import json
import os
from pathlib import Path
import tempfile

from github_api import OWNER, valid_name


def display(value):
    return "—" if value is None else f"{value:,}"


def freshness(metric, *, date_only=False):
    if metric["status"] == "unavailable":
        return "Unavailable"
    stamp = metric["observed_at"]
    when = stamp[:10] + " UTC" if date_only else stamp.replace("T", " ").removesuffix("Z")
    return ("Cached " if metric["status"] == "stale" else "") + when


def card(repo):
    name = repo["name"]
    visible_name = name if len(name) <= 49 else name[:48] + "…"
    views, clones = repo["views"], repo["clones"]
    values = [(24, 86, "Page views", views["count"]), (230, 86, "Unique visitors", views["uniques"]),
              (437, 86, "Current stars", repo["stars"]), (24, 143, "Full clones", clones["count"]),
              (230, 143, "Unique cloners", clones["uniques"]), (437, 143, "Current forks", repo["forks"])]
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="220" viewBox="0 0 600 220" role="img" aria-labelledby="title desc">',
        f'<title id="title">{escape(name)} GitHub traffic</title>',
        '<desc id="desc">GitHub totals over the last 14 days. Stars and forks are current public counts. '
        'A dash means unavailable. Cached means the most recent refresh failed.</desc>',
        '<style>text{font-family:system-ui,sans-serif;fill:#153331}.label,.stamp{fill:#476360}.num{font-size:23px;font-weight:650}'
        '.label{font-size:12px}.stamp{font-size:11px}.bg{fill:#f7faf8;stroke:#c5d5cf}.line{stroke:#cfddd7}'
        '@media(prefers-color-scheme:dark){text{fill:#e5f5ee}.label,.stamp{fill:#acc6bf}.bg{fill:#122522;stroke:#3d5750}.line{stroke:#344d45}}</style>',
        '<rect class="bg" x=".5" y=".5" width="599" height="219" rx="12"/>',
        '<text x="24" y="25" class="label">Blyx · GitHub repository traffic · Last 14 days</text>',
        f'<text x="24" y="53" font-size="20" font-weight="650">{escape(visible_name)}</text>',
        '<path class="line" d="M24 65H576 M24 180H576"/>',
    ]
    for x, y, label, value in values:
        number = display(value)
        fit = ' textLength="135" lengthAdjust="spacingAndGlyphs"' if len(number) > 10 else ""
        lines += [f'<text class="label" x="{x}" y="{y}">{label}</text>',
                  f'<text class="num" x="{x}" y="{y + 25}"{fit}>{number}</text>']
    lines += [f'<text class="stamp" x="24" y="200">Views · {escape(freshness(views, date_only=True))}</text>',
              f'<text class="stamp" x="300" y="200">Clones · {escape(freshness(clones, date_only=True))}</text>',
              '</svg>']
    return "\n".join(lines) + "\n"


def totals(repositories):
    rows = list(repositories.values())
    result = {"repositories": len(rows), "stars": sum(r["stars"] for r in rows),
              "forks": sum(r["forks"] for r in rows)}
    for kind in ["views", "clones"]:
        statuses = [r[kind]["status"] for r in rows]
        counts = [r[kind]["count"] for r in rows if r[kind]["status"] == "current"]
        result[kind] = {"count": sum(counts) if counts else None,
                        **{s: statuses.count(s) for s in ["current", "stale", "unavailable"]}}
    return result


def readme(index):
    t = index["totals"]
    rows = [
        "# Blyx repository traffic", "",
        f"GitHub traffic for {t['repositories']:,} public Blyx repositories. Last collection "
        f"**{index['fetched_at'].replace('T', ' ').removesuffix('Z')} UTC**.", "",
        "| Metric | Total | Coverage |", "| --- | ---: | --- |",
    ]
    for key, label in [("views", "Page views over 14 days"), ("clones", "Clones over 14 days")]:
        s = t[key]
        rows.append(f"| {label} | {display(s['count'])} | {s['current']:,} updated, {s['stale']:,} cached, "
                    f"{s['unavailable']:,} unavailable |")
    rows += [f"| Stars | {display(t['stars'])} | {t['repositories']:,} repositories |",
             f"| Forks | {display(t['forks'])} | {t['repositories']:,} repositories |", "",
             "GitHub updates visitor and full-clone statistics hourly across a rolling 14-day window. Each repository’s "
             "unique visitors and unique cloners come from GitHub’s full-window totals. The same person can "
             "visit or clone several repositories, so ecosystem totals cover page views and clones. "
             "Automated builds can also clone repositories. [How GitHub measures traffic](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-traffic-to-a-repository) "
             "· [REST API reference](https://docs.github.com/en/rest/metrics/traffic)", "",
             "Times below are UTC and indicate when GitHub last returned each metric. A cached value retains "
             "its earlier reporting window. Ecosystem traffic totals include only observations from this collection. "
             "A dash means the metric has no successful observation. Public stars and forks are measured separately. "
             "[Download the JSON data](index.json)", "",
             "| Repository | Views | Unique visitors | Clones | Unique cloners | Stars | Forks | Views observed (UTC) | Clones observed (UTC) |",
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |"]
    for repo in index["repositories"].values():
        n = repo["name"]
        link = f'<a name="{escape(n, quote=True)}"></a>[{n}](https://github.com/{OWNER}/{n})'
        v, c = repo["views"], repo["clones"]
        numbers = [v["count"], v["uniques"], c["count"], c["uniques"], repo["stars"], repo["forks"]]
        rows.append("| " + " | ".join([link, *(display(x) for x in numbers), freshness(v), freshness(c)]) + " |")
    return "\n".join(rows) + "\n"


def write_changed(path, content):
    data = content.encode("utf-8")
    if path.is_symlink():
        raise ValueError("output contains an unexpected symbolic link")
    if path.exists() and path.read_bytes() == data:
        return
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix=".traffic-", delete=False) as file:
        temp = Path(file.name)
        try:
            file.write(data)
        except BaseException:
            file.close()
            temp.unlink(missing_ok=True)
            raise
    try:
        os.replace(temp, path)
    finally:
        temp.unlink(missing_ok=True)


def write_dashboard(output, index, prior_names):
    cards = output / "cards"
    if output.is_symlink() or cards.is_symlink():
        raise ValueError("output contains an unexpected symbolic link")
    cards.mkdir(parents=True, exist_ok=True)
    for name in prior_names - index["repositories"].keys():
        if valid_name(name):
            (cards / f"{name}.svg").unlink(missing_ok=True)
    for name, repo in index["repositories"].items():
        write_changed(cards / f"{name}.svg", card(repo))
    write_changed(output / "README.md", readme(index))
    write_changed(output / "index.json", json.dumps(index, ensure_ascii=False, indent=2) + "\n")
