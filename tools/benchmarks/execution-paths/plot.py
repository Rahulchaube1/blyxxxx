"""Render the publication figures from measure.py JSON. Requires matplotlib."""
import argparse
import json
from pathlib import Path
from statistics import median

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import ScalarFormatter


TEAL = "#05695f"
GRAY = "#496468"
RULE = "#d7e2df"
NAVY = "#163036"
COLORS = {"ast_previous": GRAY, "bytecode_current": TEAL, "cpython": "#8e5432",
          "hosted_direct": TEAL, "hosted_rustc": "#32678e", "self_previous": GRAY,
          "self_current": "#41703f", "previous": GRAY, "current": TEAL}
NAMES = {"ast_previous": "Blyx 0.3 · tree interpreter", "bytecode_current": "Blyx 0.4 · bytecode VM",
         "cpython": "CPython", "hosted_direct": "Hosted CLI · direct", "hosted_rustc": "Hosted CLI · rustc",
         "self_previous": "Blyx Direct 0.5", "self_current": "Blyx Direct 0.6",
         "previous": "Blyx 0.3", "current": "Blyx 0.4"}


def timings(ax, table, title, log=False):
    names = list(table)
    for i, (key, values) in enumerate(table.items()):
        raw = values["samples_ms"]
        scatter_y = [i + ((j % 3) - 1) * 0.10 for j in range(len(raw))]
        ax.plot([min(raw), max(raw)], [i, i], color=COLORS[key], lw=1)
        ax.scatter(raw, scatter_y, s=28, facecolor="white", edgecolor=COLORS[key], linewidth=1, zorder=3)
        ax.scatter(median(raw), i, marker="D", color=COLORS[key], s=65, zorder=4)
    if log:
        ax.set_xscale("log")
        ax.xaxis.set_major_formatter(ScalarFormatter())
    else:
        ax.set_xlim(left=0)
    ax.set_yticks(range(len(names)), [NAMES[k] for k in names])
    ax.set_ylim(len(names) - 0.4, -0.6)
    ax.set_xlabel("Elapsed milliseconds" + (" · logarithmic scale" if log else ""))
    ax.set_title(title, loc="left", pad=13, weight="bold", fontsize=14)
    ax.grid(axis="x", color=RULE)
    ax.set_axisbelow(True)


def save(fig, folder, name):
    fig.savefig(folder / name, dpi=160, bbox_inches="tight", pad_inches=0.22, facecolor="white")
    plt.close(fig)


def draw(data, output):
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 10,
                         "text.color": NAVY, "axes.labelcolor": GRAY,
                         "xtick.color": GRAY, "ytick.color": NAVY, "axes.edgecolor": RULE,
                         "axes.spines.top": False, "axes.spines.right": False,
                         "axes.spines.left": False, "ytick.major.size": 0})
    fig, (top, bottom) = plt.subplots(2, 1, figsize=(8.6, 6.0), layout="constrained")
    timings(top, data["process_fib22"], "Run fib(22) from source")
    timings(bottom, data["process_fib35"], "Run fib(35) after compilation, or in CPython", log=True)
    save(fig, output, "execution-times.png")

    fig, (top, bottom) = plt.subplots(2, 1, figsize=(8.6, 5.8), layout="constrained")
    timings(top, data["build_fib22"], "Compile the same 22nd Fibonacci program", log=True)
    timings(bottom, data["rebuild_previous_compiler"], "Rebuild the same Blyx Direct 0.5 compiler source")
    save(fig, output, "build-times.png")

    fig, ax = plt.subplots(figsize=(8.6, 2.8), layout="constrained")
    waits = [n / 1000 for n in data["deadline_lateness_ns"]]
    ax.vlines(range(1, len(waits) + 1), 0, waits, colors=TEAL, linewidth=1)
    ax.scatter(range(1, len(waits) + 1), waits, color=TEAL, s=11)
    ax.axhline(median(waits), color="#954923", linestyle="--", linewidth=1.2, label="Median")
    ax.set(xlim=(0, len(waits) + 1), ylim=(0, max(waits) * 1.12 + 0.01),
           xlabel="Consecutive wait", ylabel="Microseconds after target")
    ax.set_title("Wake-up error for 64 one-millisecond waits", loc="left", weight="bold", fontsize=14)
    ax.grid(axis="y", color=RULE)
    ax.legend(frameon=False)
    save(fig, output, "deadline-error.png")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("json", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    draw(json.loads(args.json.read_bytes()), args.output)
