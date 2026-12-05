"""Cross-check Blyx decimal output against exact rational rounding intervals."""

import argparse
from decimal import Decimal
from fractions import Fraction
import hashlib
import math
import os
from pathlib import Path
import random
import struct
import tempfile

from verify import run


def patterns():
    sign_bit = 1 << 63
    first_normal = 1 << 52
    one = 0x3FF0000000000000
    infinity = 0x7FF0000000000000
    numbers = [
        0,
        1,
        2,
        3,
        first_normal - 1,
        first_normal,
        first_normal + 1,
        one - 1,
        one,
        one + 1,
        infinity - 1,
        infinity,
        infinity | sign_bit,
        infinity + 1,
        sign_bit,
    ]

    def raw(value):
        return int.from_bytes(struct.pack("<d", value), "little")

    for x in [
        1e-20,
        1e100,
        9.999999999999998,
        0.84551240822557006,
        0.05,
        3.141592653589,
        0.1,
        1e-100,
        5e-324,
        1e300,
    ]:
        numbers.append(raw(x))
    rng = random.Random(3498)
    numbers.extend(rng.getrandbits(64) for _ in range(4096))
    for exponent in range(-323, 309):
        at = raw(float("1e" + str(exponent)))
        numbers.extend([at - 1, at, at + 1])
    numbers.extend(range(0x3FD0000000000000, 0x3FD0000000000800, 13))
    for exponent in range(1, 2047, 7):
        at = exponent << 52
        numbers.extend([at - 1, at, at + 1])
    return numbers


def measured_value(bits):
    return struct.unpack("<d", bits.to_bytes(8, "little"))[0]


def exact_display(bits):
    value = measured_value(bits)
    if math.isnan(value):
        return "NaN"
    prefix = "-" if bits >> 63 else ""
    if math.isinf(value):
        return prefix + "inf"
    if value == 0:
        return prefix + "0"

    bits &= (1 << 63) - 1
    value = abs(value)
    current = Fraction.from_float(value)
    adjacent_low = Fraction.from_float(measured_value(bits - 1))
    if bits == 0x7FEFFFFFFFFFFFFF:
        adjacent_high = Fraction(1 << 1024)
    else:
        adjacent_high = Fraction.from_float(measured_value(bits + 1))
    lower = (adjacent_low + current) / 2
    upper = (current + adjacent_high) / 2
    inclusive = bits % 2 == 0
    order = Decimal.from_float(value).adjusted()

    for count in range(1, 18):
        power = order - count + 1
        step = Fraction(10) ** power
        low = lower / step
        high = upper / step
        first, rem = divmod(low.numerator, low.denominator)
        first += bool(rem) or not inclusive
        last, rem = divmod(high.numerator, high.denominator)
        last -= not rem and not inclusive
        if first > last:
            continue
        target = current / step
        nearest, rem = divmod(target.numerator, target.denominator)
        nearest += 2 * rem >= target.denominator
        digits = str(min(last, max(first, nearest)))
        if power >= 0:
            return prefix + digits + "0" * power
        digits = digits.zfill(1 - power)
        return prefix + (digits[:power] + "." + digits[power:]).rstrip("0").rstrip(".")
    raise AssertionError(f"Could not find a round-tripping decimal for {bits:#x}")


def literal(bits):
    value = measured_value(bits)
    if math.isnan(value):
        return "0.0/0.0"
    if math.isinf(value):
        return "-1.0/0.0" if value < 0 else "1.0/0.0"
    return repr(value)


def transcript(compiler, folder):
    numbers = patterns()
    digest = hashlib.sha256()
    suffix = ".exe" if os.name == "nt" else ""
    source = folder / "numbers.blyx"
    for start in range(0, len(numbers), 256):
        output = folder / (f"numbers-{start}" + suffix)
        group = numbers[start : start + 256]
        program = "\n".join(f"println!({literal(bits)});" for bits in group)
        source.write_bytes(("fn main(){\n" + program + "\n}\n").encode("ascii"))
        made = run(compiler, "build", source, "-o", output)
        assert made.returncode == 0, made.stderr
        output.chmod(0o755)
        executed = run(output)
        assert executed.returncode == 0 and not executed.stderr
        lines = executed.stdout.decode("ascii").splitlines()
        assert len(lines) == len(group)
        for bits, actual in zip(group, lines):
            expected = exact_display(bits)
            assert actual == expected, (f"{bits:016x}", expected, actual)
            digest.update(f"{bits:016x} {actual}\n".encode("ascii"))
    return len(numbers), digest.hexdigest()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        count, digest = transcript(args.compiler.resolve(), Path(directory))
    print(f"{count} exact decimal spellings matched; transcript SHA-256 {digest}")
