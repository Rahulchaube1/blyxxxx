"""Run the hosted Blyx VM through its native C ABI. Requires only Python's ctypes."""
import ctypes as C
from pathlib import Path

_SINK = C.CFUNCTYPE(C.c_int32, C.c_void_p, C.c_uint32, C.c_void_p, C.c_size_t)
_UNARY = C.CFUNCTYPE(C.c_int32, C.c_void_p, C.c_void_p, C.c_size_t, C.c_double, C.POINTER(C.c_double))


class Runtime:
    def __init__(self, library):
        self.lib = C.CDLL(str(Path(library).resolve(strict=True)))
        self.lib.blyx_abi_version.argtypes = []
        self.lib.blyx_abi_version.restype = C.c_uint32
        if self.lib.blyx_abi_version() != 1:
            raise ValueError("Expected Blyx embedding ABI version 1")
        self.lib.blyx_run_v1.argtypes = [C.c_char_p, C.c_size_t, C.c_uint64, C.c_void_p, _SINK, _UNARY]
        self.lib.blyx_run_v1.restype = C.c_int32

    def run(self, source, *, functions=None, steps=1_000_000):
        if not 0 < steps <= 2**64 - 1:
            raise ValueError("steps must fit a positive uint64")
        raw = source.encode("utf-8")
        output, diagnostics, errors = bytearray(), bytearray(), []

        @_SINK
        def sink(_, channel, data, size):
            try:
                (diagnostics if channel else output).extend(C.string_at(data, size))
                return 0
            except BaseException as error:
                errors.append(error)
                return 1

        @_UNARY
        def call(_, name, length, x, result):
            try:
                key = C.string_at(name, length).decode("utf-8")
                result[0] = functions[key](x)
                return 0
            except BaseException as error:
                errors.append(error)
                return 1

        status = self.lib.blyx_run_v1(raw, len(raw), steps, None, sink, call if functions is not None else _UNARY())
        if errors:
            raise errors[0]
        if status:
            raise ValueError(diagnostics.decode("utf-8", errors="replace").strip() or f"Blyx error {status}")
        return output.decode("utf-8")
