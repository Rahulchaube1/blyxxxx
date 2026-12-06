"""Check genuine Blyx PE/PDB pairs with the Windows DbgHelp API and LLVM."""
import argparse
import ctypes as C
from ctypes import wintypes as W
from hashlib import sha256
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def visual_studio_tool(name):
    path = shutil.which(name)
    if path and (name != "link.exe" or "MSVC" in path.upper()):
        return Path(path)
    vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    found = subprocess.check_output([vswhere, "-latest", "-products", "*", "-find",
                                     "VC/Tools/MSVC/**/bin/Hostx64/x64/" + name], text=True)
    return Path(found.splitlines()[-1])


class Line(C.Structure):
    _fields_ = [("SizeOfStruct", W.DWORD), ("Key", C.c_void_p), ("LineNumber", W.DWORD),
                ("FileName", W.LPWSTR), ("Address", C.c_uint64)]


def check_symbols(exe, expected, symbolizer):
    api = C.WinDLL("dbghelp", use_last_error=True)
    def function(name, returns, *params):
        fn = getattr(api, name)
        fn.restype, fn.argtypes = returns, params
        return fn
    init = function("SymInitializeW", W.BOOL, W.HANDLE, W.LPCWSTR, W.BOOL)
    load = function("SymLoadModuleExW", C.c_uint64, W.HANDLE, W.HANDLE, W.LPCWSTR,
                    W.LPCWSTR, C.c_uint64, W.DWORD, C.c_void_p, W.DWORD)
    byname = function("SymGetLineFromNameW64", W.BOOL, W.HANDLE, W.LPCWSTR, W.LPCWSTR,
                      W.DWORD, C.POINTER(W.LONG), C.POINTER(Line))
    byaddr = function("SymGetLineFromAddrW64", W.BOOL, W.HANDLE, C.c_uint64,
                      C.POINTER(W.DWORD), C.POINTER(Line))
    cleanup = function("SymCleanup", W.BOOL, W.HANDLE)
    # Set exact PDB identity and require the line stream. The search path is a
    # clean directory with just this pair, without a configured symbol server.
    function("SymSetOptions", W.DWORD, W.DWORD)(0x10 | 0x200 | 0x400)
    handle = W.HANDLE(0x42594c58)
    assert init(handle, str(exe.parent), False), C.WinError(C.get_last_error())
    try:
        base = load(handle, None, str(exe), "proof", 0, 0, None, 0)
        assert base, C.WinError(C.get_last_error())
        addresses = []
        for filename, lineno, procedure in expected:
            line, diff = Line(), W.LONG()
            line.SizeOfStruct = C.sizeof(Line)
            assert byname(handle, "proof", str(filename), lineno, C.byref(diff), C.byref(line)), C.WinError(C.get_last_error())
            assert (diff.value, line.LineNumber, Path(line.FileName).resolve()) == (0, lineno, filename.resolve()), (diff.value, line.LineNumber, line.FileName, filename)
            addresses.append(hex(line.Address))
            reverse, disp = Line(), W.DWORD()
            reverse.SizeOfStruct = C.sizeof(Line)
            assert byaddr(handle, line.Address, C.byref(disp), C.byref(reverse))
            assert reverse.LineNumber == lineno and Path(reverse.FileName).resolve() == filename.resolve()
        # The program entry and compiler-generated output routines are outside the first user function.
        runtime = Line()
        runtime.SizeOfStruct = C.sizeof(Line)
        assert not byaddr(handle, base+0x1000, C.byref(W.DWORD()), C.byref(runtime))
        llvm = subprocess.check_output([symbolizer, "--obj="+str(exe), *addresses], encoding="utf-8")
        rows = [s for s in llvm.splitlines() if s]
        assert len(rows) == 2*len(expected), llvm
        for (filename, lineno, procedure), func, loc in zip(expected, rows[::2], rows[1::2]):
            assert func == procedure and loc == f"{filename.resolve()}:{lineno}:0", (func, loc, filename, lineno)
            print(f"{procedure}: {filename.name}:{lineno}", flush=True)
    finally:
        assert cleanup(handle)


def read_packager():
    path = Path(__file__).resolve().parents[1]/"compiler/blyxc/bootstrap/windows_pdb.py"
    spec = importlib.util.spec_from_file_location("windows_pdb", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = mod
    spec.loader.exec_module(mod)
    return mod


def main():
    args = argparse.ArgumentParser()
    args.add_argument("compiler", type=Path)
    args.add_argument("--linker", type=Path)
    args.add_argument("--symbolizer", type=Path)
    opts = args.parse_args()
    linker = opts.linker or visual_studio_tool("link.exe")
    symbolizer = opts.symbolizer or visual_studio_tool("llvm-symbolizer.exe")
    cli = opts.compiler.resolve()
    os.environ["BLYX_PDB_PYTHON"] = sys.executable
    pe = read_packager()
    with tempfile.TemporaryDirectory(prefix="blyx pdb ") as td:
        folder = Path(td)
        first, second = folder/"entry point.blyx", folder/"math sample.blyx"
        first.write_bytes(b"fn main() {\r\n    let total = twice(6);\r\n    println!(total);\r\n}\r\n")
        second.write_bytes(b"// UTF-8: \xc3\xa9\nfn twice(x: i64) -> i64 {\n    let raised = x + 1;\n    return raised * 2;\n}\n")
        app = folder/"app.exe"
        inputs = [first, second]
        flags = [str(cli), "build", "--backend", "selfhost", "-o", str(app)]
        subprocess.run(flags+inputs, check=True)
        ordinary = app.read_bytes()
        debug = flags+["--debuginfo", "--linker", str(linker)]
        subprocess.run(debug+inputs, check=True)
        image = app.read_bytes()
        assert subprocess.check_output([app]).splitlines() == [b"14"]
        def text_bytes(data):
            _, sections = pe.pe_sections(data)
            _, _, length, _, _, start = sections[b".text"]
            return data[start:start+length]
        assert text_bytes(ordinary) == text_bytes(image)
        pdb_name = pe.codeview(image)[3][24:-1].decode("ascii")
        pdb = folder/pdb_name
        assert pdb.name == "blyx-"+sha256(pdb.read_bytes()).hexdigest()+".pdb"
        check_symbols(app, [(first, n, "main") for n in (1,2,3)] +
                      [(second, n, "twice") for n in (2,3,4)], symbolizer)
        first.write_bytes(b"fn main() { unknown(); }")
        failed = subprocess.run(debug+inputs, capture_output=True)
        assert failed.returncode and app.read_bytes()==image and pdb.is_file()
        assert len(list(folder.glob("*.pdb"))) == 1 and not list(folder.glob(".blyx-pdb-*"))
        print("Windows loaded the exact debug symbols for both original Blyx inputs. The program returned 14.")


if __name__ == "__main__":
    main()
