"""Exercise the public text APIs with Python's csv/json implementations as independent oracles."""
import csv
import functools
import http.server
import io
import json
import os
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
EXE = ".exe" if os.name == "nt" else ""


def execute(args, *, clean=False, rc=0, env=None):
    variables = {**os.environ, **(env or {})}
    if clean:
        variables["PATH"] = ""
    p = subprocess.run([str(a) for a in args], capture_output=True, env=variables, timeout=120)
    if p.returncode != rc:
        raise AssertionError(f"{args}: {p.returncode}, expected {rc}\n{p.stdout!r}\n{p.stderr!r}")
    return p


def literal(text):
    return json.dumps(text, ensure_ascii=False)


def native(source, output):
    execute([CLI, "build", "--backend", "rustc", source, "-o", output])


def both(source, output, expected):
    assert execute([CLI, "run", source], clean=True).stdout == expected
    native(source, output)
    assert execute([output], clean=True).stdout == expected


def reference_cases(tmp):
    checks = []

    def check(expr, expected):
        checks.append((expr, expected))

    # Embedded delimiters, quotes, Unicode, LF/CRLF inside fields, blank fields, ragged records.
    for terminator in ("\n", "\r\n"):
        generated = io.StringIO(newline="")
        csv.writer(generated, lineterminator=terminator).writerows(
            [["A", ""], ["A, B", 'She said "yes"', "x\ny"], ["", "猫", "𝄞", "x\r\ny"]]
        )
        table = generated.getvalue()
        rows = list(csv.reader(io.StringIO(table, newline=""), strict=True))
        source = literal(table)
        check(f"csv_rows({source})", len(rows))
        for row, fields in enumerate(rows):
            check(f"csv_columns({source}, {row})", len(fields))
            for col, value in enumerate(fields):
                check(f"csv_cell({source}, {row}, {col})", value)
    check('csv_rows("")', 0)
    check('csv_columns("a,", 0)', 2)
    check('csv_cell("a,", 0, 1)', "")
    check('csv_rows("a\\n\\n")', 2)
    for word in ("", "Chennai", "über", "猫🐦", "e\u0301", "🇮🇳"):
        source = literal(word)
        check(f"unicode_len({source})", len(word))
        for index, char in enumerate(word):
            check(f"unicode_at({source}, {index})", char)
        for start in range(len(word) + 1):
            check(f"unicode_slice({source}, {start}, {len(word)-start})", word[start:])
    for text, kind in [('null', 'null'), ('true', 'boolean'), ('false', 'boolean'), ('-0', 'number'),
                       ('1.25e+39', 'number'), ('18446744073709551616123', 'number'), ('"æ"', 'string'),
                       (' [] ', 'array'), ('{}', 'object')]:
        json.loads(text)
        check(f"json_valid({literal(text)})", "true")
        check(f"json_kind({literal(text)})", kind)
        check(f'json_pointer({literal(text)}, "")', text.strip())
    packet = r'{"a/b":{"~":["\uD83D\uDC26","汉","quote\"/backslash\\"]},"":42}'
    decoded = json.loads(packet)
    for index, result in enumerate(decoded["a/b"]["~"]):
        check(f'json_string(json_pointer({literal(packet)}, "/a~1b/~0/{index}"))', result)
    check(f'json_pointer({literal(packet)}, "/")', "42")
    duplicate = '{"a":1,"a":2}'
    check(f'json_pointer({literal(duplicate)}, "/a")', "2")
    for malformed in ("", "1.", "-01", "0x1", "1e", "true false", "[1,]", '{"a":}', '"a\tb"', r'"\q"', r'"\uDEAD"', r'"\ud800\u0020"'):
        check(f"json_valid({literal(malformed)})", "false")
    source = tmp / "oracle.blyx"
    source.write_text("use std::unicode; use std::json; use std::csv;\nfn main() {\n" +
                      "\n".join(f"    println!({expr});" for expr, _ in checks) + "\n}\n", encoding="utf-8")
    expected = "".join(f"{output}\n" for _, output in checks).encode()
    both(source, tmp / f"oracle{EXE}", expected)
    return len(checks)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == "/moved":
            self.send_response(302)
            self.send_header("Location", "/report")
            self.end_headers()
            return
        payload = {"/report": "Blyx 🐦".encode(), "/invalid": b"\xff", "/oversize": b"x" * (4 * 1024 * 1024 + 1)}.get(self.path)
        if payload is None:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        try:
            self.wfile.write(payload)
        except (ConnectionError, BrokenPipeError):
            pass


def requests(tmp):
    client = tmp / f"http-client{EXE}"
    native(ROOT / "examples/stdlib/http_get.blyx", client)
    server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        host = f"http://127.0.0.1:{server.server_port}"
        request = functools.partial(execute, env={"NO_PROXY": "127.0.0.1", "no_proxy": "127.0.0.1"})
        for endpoint in ("/report", "/moved"):
            assert request([client, host + endpoint]).stdout == b"6\n"
        for endpoint, reason in (("/absent", b"failed"), ("/invalid", b"not UTF-8"), ("/oversize", b"4 MiB")):
            assert reason in request([client, host + endpoint], rc=4).stderr
        assert b"expected an http" in request([client, "file:///test"], rc=4).stderr
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


def errors(tmp):
    case = tmp / "failure.blyx"
    probes = [
        ("", 'unicode_len("x")', "requires use std::unicode"),
        ("use std::unicode;", 'unicode_slice("a", -1, 1)', "Unicode"),
        ("use std::unicode;", 'unicode_at("a", 1)', "range"),
        ("use std::csv;", 'csv_cell("a", 1, 0)', "range"),
        ("use std::csv;", 'csv_rows("a\\\"b,c")', "quote"),
        ("use std::csv;", 'csv_rows("\\\"x")', "unterminated"),
        ("use std::csv;", 'csv_rows("a\\rb")', "CSV"),
        ("use std::json;", 'json_pointer("{}", "/a~9")', "escape"),
        ("use std::json;", 'json_pointer("[1]", "/00")', "matching value"),
        ("use std::json;", 'json_string("true")', "JSON string"),
    ]
    for imports, expr, reason in probes:
        case.write_text(f"{imports} fn main() {{ println!({expr}); }}", encoding="utf-8")
        err = execute([CLI, "run", case], clean=True, rc=4).stderr
        assert reason.encode() in err, err
    case.write_text('use std::csv; fn main() { println!(csv_rows("' + 'a'*4096 + '")); }', encoding="utf-8")
    err = execute([CLI, "run", case, "--max-steps", "20"], clean=True, rc=4).stderr
    assert b"step limit" in err, err

    # Module import visibility belongs to the source file declaring the function.
    (tmp / "reader.blyx").write_text('use std::json; pub fn value() -> str { return json_pointer("42", ""); }', encoding="utf-8")
    case.write_text("use reader; fn main() { println!(value()); }", encoding="utf-8")
    both(case, tmp / f"reader-test{EXE}", b"42\n")
    case.write_text('use reader; fn main() { println!(json_valid("42")); }', encoding="utf-8")
    assert b"requires use std::json" in execute([CLI, "run", case], clean=True, rc=4).stderr
    case.write_text("use std::json; fn main() { println!(json_valid(" + literal("["*100+"0"+"]"*100) + ")); }", encoding="utf-8")
    assert execute([CLI, "run", case], clean=True).stdout == b"false\n"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="blyx-data-") as out:
        root = Path(out)
        both(ROOT / "examples/stdlib/station-records.blyx", root / f"station{EXE}",
             (ROOT / "examples/stdlib/station-records.expected.txt").read_bytes().replace(b"\r\n", b"\n"))
        total = reference_cases(root)
        errors(root)
        requests(root)
        print(f"Passed {total} reference checks in VM and compiled programs, module/error limits and six loopback HTTP cases.")
