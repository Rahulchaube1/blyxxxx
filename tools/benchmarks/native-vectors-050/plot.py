"""Render native process samples and deadline observations from measure.py."""
import argparse
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import MaxNLocator


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("image", type=Path)
    args = parser.parse_args()
    data = json.loads(args.report.read_text())
    names = {"blyx": "Blyx · built-ins", "cpp": "C++ · GCC -O3",
             "cpp_fast_math": "C++ · fast-math", "rust": "Rust · opt-level 3", "go": "Go"}
    plt.rcParams.update({"font.size": 12, "text.color": "#142d32", "axes.labelcolor": "#142d32",
                         "xtick.color": "#435b59", "ytick.color": "#203e42", "axes.edgecolor": "#cad7d3"})
    fig, (upper, lower) = plt.subplots(2, figsize=(8.4, 6.2), gridspec_kw={"height_ratios": [1.3, 1]})
    fig.subplots_adjust(left=0.245, right=0.965, top=0.94, bottom=0.095, hspace=0.73)
    for i, (key, label) in enumerate(names.items()):
        samples = data["wall_ms"][key]
        colour = "#006b62" if key == "blyx" else "#406076"
        upper.plot([min(samples), max(samples)], [i, i], color=colour, linewidth=1.1)
        upper.scatter(samples, [i + (j - 3) * 0.045 for j in range(len(samples))],
                      edgecolors=colour, facecolors="white", linewidths=1.2, s=30, zorder=2)
        upper.scatter(data["median_ms"][key], i, color=colour, s=35, marker="D", zorder=3)
    upper.set_yticks(range(len(names)), list(names.values()))
    upper.set_ylim(len(names) - 0.45, -0.55)
    upper.set_xlim(left=0)
    upper.set_xlabel("Elapsed time per process (ms)")
    upper.set_title("Native programs  ·  7 runs each", loc="left", fontweight="bold")
    values = [value / 1000 for value in data["ticker"]["lateness_ns"]]
    lower.plot(range(1, len(values) + 1), values, linewidth=1.2, marker=".", color="#08756d")
    lower.set_title("Blyx deadline lateness  ·  64 ticks", loc="left", fontweight="bold")
    lower.set_ylabel("Lateness (µs)")
    lower.set_xlabel("Tick (2 ms apart)")
    lower.set_xlim(1, len(values))
    lower.set_ylim(bottom=0)
    lower.xaxis.set_major_locator(MaxNLocator(7, integer=True))
    for axis in (upper, lower):
        axis.spines[["top", "right"]].set_visible(False)
        axis.grid(axis="x" if axis is upper else "y", alpha=0.35, color="#9eb4ad")
        axis.set_axisbelow(True)
    fig.savefig(args.image, dpi=170, facecolor="white")


if __name__ == "__main__":
    main()
