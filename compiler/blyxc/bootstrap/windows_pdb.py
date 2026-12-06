"""Build a Windows x64 self-hosted Blyx executable and its source-line PDB."""
import argparse
from bisect import bisect_right
from collections import defaultdict
from dataclasses import dataclass
import hashlib
import os
from pathlib import Path
import re
from struct import pack, pack_into, unpack_from
import subprocess
import tempfile


def padded(data, alignment=4):
    return data + bytes(-len(data) % alignment)


@dataclass
class Function:
    name: bytes
    unit: int
    first: int
    end: int
    lines: dict


def read_events(log, sources, code_size):
    """Resolve the emitter's file-relative byte offsets against the exact input bytes."""
    starts = [[0, *(m.end() for m in re.finditer(rb"\r\n|\r|\n", data))] for _, data in sources]
    functions, statements = [], defaultdict(list)
    for event in log.splitlines():
        kind, index, byte, first, end = event.split()
        index, byte, first, end = map(int, (index, byte, first, end))
        if not (0 <= index < len(sources) and 0 <= byte < len(sources[index][1]) and 0 <= first < end <= code_size):
            raise ValueError("invalid source or instruction range from the self-hosted emitter")
        line = bisect_right(starts[index], byte)
        if kind == b"F":
            name = re.match(rb"[A-Za-z_][A-Za-z_0-9]*", sources[index][1][byte:])
            if name is None:
                raise ValueError("function location does not point to its Blyx identifier")
            functions.append(Function(name[0], index, first, end, {first: line}))
        elif kind == b"L":
            statements[index].append((first, end, line))
        else:
            raise ValueError("unrecognized symbol event")
    if not functions:
        raise ValueError("no source events; rebuild the self-hosted compiler with build-map support")
    functions.sort(key=lambda f: f.first)
    if any(a.end > b.first for a, b in zip(functions, functions[1:])):
        raise ValueError("overlapping function ranges")
    for unit, rows in statements.items():
        items = [f for f in functions if f.unit == unit]
        addresses = [f.first for f in items]
        # A block and its first nested statement may start at the same instruction.
        # The shortest actual emitted statement at that address is the most specific.
        for first, end, line in sorted(rows, key=lambda row: (row[0], -row[1])):
            index = bisect_right(addresses, first) - 1
            if index < 0 or end > items[index].end:
                raise ValueError("statement outside its emitted function")
            items[index].lines[first] = line
    return functions


def cv_record(kind, data):
    return pack("<HH", 2 + len(data), kind) + data


def debug_object(code, sources, functions):
    """Serialize AMD64 COFF with C13 procedure, line and SHA-256 checksum records."""
    debug, relocs = bytearray(pack("<I", 4)), []

    def subsection(kind, data):
        start = len(debug) + 8
        debug.extend(pack("<II", kind, len(data)) + padded(data))
        return start

    def relocate(position, symbol):
        relocs.extend(((position, symbol, 0x0b), (position + 4, symbol, 0x0a)))  # SECREL, SECTION

    names = bytearray(b"\0")
    checksums, fileids = bytearray(), []
    for path, data in sources:
        fileids.append(len(checksums))
        checksums.extend(padded(pack("<IBB", len(names), 32, 3) + hashlib.sha256(data).digest()))
        names.extend(str(path).encode("utf-8") + b"\0")
    objname = cv_record(0x1101, pack("<I", 0) + b"blyx.obj\0")
    # S_COMPILE3: x64, an unclassified source language, and explicit producer.
    producer = cv_record(0x113c, pack("<IH8H", 0xff, 0xd0, *([0] * 8)) + b"Blyx self-hosted compiler\0")
    subsection(0xf1, objname + producer)
    symbols = [(b"@blyx.entry", 0)]
    for f in functions:
        symbol = len(symbols)
        symbols.append((f.name, f.first))
        size = f.end - f.first
        proc = cv_record(0x1110, pack("<8IHB", 0, 0, 0, size, 0, size, 0, 0, 0, 0) + f.name + b"\0")
        where = subsection(0xf1, proc + cv_record(6, b""))
        relocate(where + 32, symbol)
        rows = b"".join(pack("<II", pc - f.first, 0x80000000 | line) for pc, line in sorted(f.lines.items()))
        lines = pack("<IHHI", 0, 0, 0, size)
        lines += pack("<III", fileids[f.unit], len(f.lines), 12 + len(rows)) + rows
        relocate(subsection(0xf2, lines), symbol)
    subsection(0xf4, checksums)
    subsection(0xf3, names)

    raw = bytearray()
    headers = bytearray()
    sections = [(b".text", code, [], 0x60500020), (b".debug$S", debug, relocs, 0x42300040)]
    header_size = 20 + 40 * len(sections)
    for name, section, relocations, flags in sections:
        start = header_size + len(raw)
        raw.extend(section)
        reloc_start = header_size + len(raw) if relocations else 0
        for pos, symbol, kind in relocations:
            raw.extend(pack("<IIH", pos, symbol, kind))
        headers.extend(pack("<8sIIIIIIHHI", name, 0, 0, len(section), start, reloc_start, 0, len(relocations), 0, flags))
    long_names, table = bytearray(bytes(4)), bytearray()
    for name, pc in symbols:
        if len(name) > 8:
            field = pack("<II", 0, len(long_names))
            long_names.extend(name + b"\0")
        else:
            field = name
        table.extend(pack("<8sIhHBB", field, pc, 1, 0x20, 2, 0))
    pack_into("<I", long_names, 0, len(long_names))
    header = pack("<HHIIIHH", 0x8664, len(sections), 0, header_size + len(raw), len(symbols), 0, 0)
    return header + headers + raw + table + long_names


def pe_sections(image):
    pe, = unpack_from("<I", image, 0x3c)
    if image[:2] != b"MZ" or image[pe:pe+4] != b"PE\0\0" or unpack_from("<H", image, pe+4)[0] != 0x8664:
        raise ValueError("expected Windows x64 PE executable")
    total, = unpack_from("<H", image, pe+6)
    opt = pe+24
    if unpack_from("<H", image, opt)[0] != 0x20b:
        raise ValueError("expected a PE32+ executable")
    first = opt + unpack_from("<H", image, pe+20)[0]
    sections = {}
    for number in range(total):
        entry = first + number*40
        name, virtual, address, size, offset = unpack_from("<8sIIII", image, entry)
        sections[name.rstrip(b"\0")] = (number+1, entry, virtual, address, size, offset)
    return opt, sections


def codeview(symbol_exe):
    opt, sections = pe_sections(symbol_exe)
    rva, size = unpack_from("<II", symbol_exe, opt+112+6*8)
    for _, _, _, address, raw, offset in sections.values():
        if address <= rva and rva+size <= address+raw:
            start = offset + rva-address
            for pos in range(start, start+size, 28):
                _, stamp, major, minor, kind, length, _, filepos = unpack_from("<IIHHIIII", symbol_exe, pos)
                if kind == 2 and symbol_exe[filepos:filepos+4] == b"RSDS":
                    return stamp, major, minor, symbol_exe[filepos:filepos+length]
    raise ValueError("linker produced no matching CodeView RSDS record")


def attach(image, stub, pdb_name):
    opt, sections = pe_sections(image)
    _, debug_sections = pe_sections(stub)
    # Only .text has user source addresses. Link an exact copy at the same section
    # index and RVA so a PDB address always corresponds to an actual instruction.
    num, _, vsize, rva, _, offset = sections[b".text"]
    n2, _, _, r2, raw2, off2 = debug_sections[b".text"]
    if (num, rva) != (n2, r2) or raw2 < vsize or image[offset:offset+vsize] != stub[off2:off2+vsize]:
        raise ValueError("linker changed the program's .text bytes, section or address")
    if unpack_from("<II", image, opt+112+6*8) != (0, 0):
        raise ValueError("the output already contains debug information")
    stamp, major, minor, rsds = codeview(stub)
    rsds = rsds[:24] + pdb_name.encode("ascii") + b"\0"
    _, entry, used, address, raw, raw_start = sections[b".idata"]
    start = (used+3) & ~3
    end = start + 28 + len(rsds)
    if end > raw or any(image[raw_start+start:raw_start+end]):
        raise ValueError("self-hosted PE has insufficient reserved space for its debug directory")
    result = bytearray(image)
    pack_into("<I", result, entry+8, end)
    pack_into("<II", result, opt+112+6*8, address+start, 28)
    pack_into("<IIHHIIII", result, raw_start+start, 0, stamp, major, minor, 2, len(rsds), address+start+28, raw_start+start+28)
    result[raw_start+start+28:raw_start+end] = rsds
    return result


def build(compiler, linker, inputs, output):
    output = output.absolute()
    sources = [(path.resolve(strict=True), path.read_bytes()) for path in inputs]
    if output.exists() and any(output.samefile(path) for path, _ in sources):
        raise ValueError("output path would replace a source file")
    with tempfile.TemporaryDirectory(prefix=".blyx-pdb-", dir=output.parent) as tmp:
        temp = Path(tmp)
        snapshots = []
        for index, (_, data) in enumerate(sources):
            snap = temp / f"input{index}.blyx"
            snap.write_bytes(data)
            snapshots.append(snap)
        program = temp/"program.exe"
        result = subprocess.run([compiler, "build-map", *snapshots, "-o", program], capture_output=True)
        if result.returncode:
            raise ValueError(result.stderr.decode(errors="replace").strip() or "self-hosted compiler failed")
        image = program.read_bytes()
        _, sections = pe_sections(image)
        _, _, size, _, _, pos = sections[b".text"]
        functions = read_events(result.stderr, sources, size)
        obj = temp/"blyx.obj"
        obj.write_bytes(debug_object(image[pos:pos+size], sources, functions))
        stub = temp/"symbols.exe"
        pdb = temp/"program.pdb"
        command = [linker, "-flavor", "link"] if Path(linker).stem.lower() == "rust-lld" else [linker]
        subprocess.run([*command, "/nologo", "/debug:full", "/incremental:no", "/opt:noref,noicf", "/nodefaultlib",
                        "/entry:@blyx.entry", "/subsystem:console", "/fixed",
                        "/pdbaltpath:program.pdb", "/pdb:"+str(pdb), "/out:"+str(stub), obj], check=True)
        digest = hashlib.sha256(pdb.read_bytes()).hexdigest()
        installed = output.with_name("blyx-" + digest + ".pdb")
        if installed == output:
            raise ValueError("executable and symbols cannot have the same output path")
        program.write_bytes(attach(image, stub.read_bytes(), installed.name))
        # Install the complete immutable PDB before publishing the executable that
        # references it. Concurrent builds and failed rebuilds preserve old pairs.
        try:
            # On Windows rename is atomic and refuses to replace an existing
            # path, including on volumes without support for NTFS hard links.
            if os.name == "nt":
                pdb.rename(installed)
            else:
                os.link(pdb, installed)
        except FileExistsError:
            if hashlib.sha256(installed.read_bytes()).hexdigest() != digest:
                raise ValueError("an existing symbol file does not match its content address")
        program.replace(output)
        return installed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path, nargs="+")
    parser.add_argument("--compiler", required=True, type=Path, help="self-hosted compiler with build-map support")
    parser.add_argument("--linker", default="link.exe", help="MSVC link.exe, lld-link, or rust-lld")
    parser.add_argument("-o", "--output", required=True, type=Path, help="output executable with a matching PDB beside it")
    args = parser.parse_args()
    try:
        print(build(args.compiler.resolve(strict=True), args.linker, args.inputs, args.output))
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"blyx symbols: {error}\n")
