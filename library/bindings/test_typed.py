"""Check a real SQLite query and typed arguments against the native VM."""
import math
from pathlib import Path
import sqlite3
import sys
from blyx import Runtime

vm = Runtime(sys.argv[1])
with sqlite3.connect(":memory:") as db:
    db.execute("CREATE TABLE sales(region TEXT, id INTEGER, units INTEGER)")
    db.executemany("INSERT INTO sales VALUES (?, ?, ?)", [
        ("north", 2**53, 99), ("north", 2**53 + 1, 7), ("north", 2**53 + 2, 4),
        ("south", 2**53 + 1, 20),
    ])

    def units_since(region, first_id):
        return db.execute("SELECT SUM(units) FROM sales WHERE region=? AND id>=?",
                          (region, first_id)).fetchone()[0]

    def line_total(prices, counts):
        assert len(prices) == len(counts)
        return math.fsum(p * n for p, n in zip(prices, counts))

    source = (Path(__file__).parent / "examples/sales.blyx").read_text(encoding="utf-8")
    assert vm.run_typed(source, functions={"units_since": units_since, "line_total": line_total}) == "11\n15\n"


def one(expr, functions):
    return vm.run_typed(f"fn main() {{ println!(host_call({expr})); }}", functions=functions)


assert one('"hello", "café", true, []', {"hello": lambda s, b, v: (s, b, v) == ("café", True, ())}) == "true\n"
assert one('"zero"', {"zero": lambda: 0}) == "0\n"
assert one('"max"', {"max": lambda: 2**63 - 1}) == "9223372036854775807\n"
assert one('"nothing"', {"nothing": lambda: None}) == "\n"
assert vm.run_typed('fn main() { println!(6 * 7); }') == "42\n"
assert vm.run('fn main(){ println!(host_call("sqrt", 9)); }', functions={"sqrt": math.sqrt}) == "3\n"
for expr, callbacks, error in [
    ('"bad"', {}, KeyError), ('"overflow"', {"overflow": lambda: 2**63}, OverflowError),
    ('"invalid"', {"invalid": lambda: []}, TypeError), ('"no_host"', None, ValueError),
]:
    try:
        one(expr, callbacks)
    except error:
        pass
    else:
        raise AssertionError(expr)
print("SQLite, vectors, UTF-8, exact i64, empty arguments, scalar results and error propagation passed.")
