"""Run the hosted Blyx VM through its native C ABI. Requires only Python's ctypes."""
import ctypes as C
from pathlib import Path

_SINK = C.CFUNCTYPE(C.c_int32, C.c_void_p, C.c_uint32, C.c_void_p, C.c_size_t)
_UNARY = C.CFUNCTYPE(C.c_int32, C.c_void_p, C.c_void_p, C.c_size_t, C.c_double, C.POINTER(C.c_double))

_UNIT, _BOOL, _I64, _F64, _UTF8, _F64_SLICE = range(6)


class _Argument(C.Structure):
    _fields_ = [("kind", C.c_uint32), ("integer", C.c_int64), ("number", C.c_double),
                ("data", C.c_void_p), ("length", C.c_size_t)]

    def value(self):
        if self.kind == _UNIT:
            return None
        if self.kind == _BOOL:
            return bool(self.integer)
        if self.kind == _I64:
            return self.integer
        if self.kind == _F64:
            return self.number
        if self.kind == _UTF8:
            return C.string_at(self.data, self.length).decode("utf-8")
        if self.kind == _F64_SLICE:
            return tuple(C.cast(self.data, C.POINTER(C.c_double))[:self.length])
        raise ValueError(f"Unknown Blyx argument kind {self.kind}")


class _Result(C.Structure):
    _fields_ = [("kind", C.c_uint32), ("integer", C.c_int64), ("number", C.c_double)]

    def assign(self, value):
        if value is None:
            self.kind = _UNIT
        elif isinstance(value, bool):
            self.kind, self.integer = _BOOL, int(value)
        elif isinstance(value, int):
            if not -(2**63) <= value < 2**63:
                raise OverflowError("callback result must fit int64")
            self.kind, self.integer = _I64, value
        elif isinstance(value, float):
            self.kind, self.number = _F64, value
        else:
            raise TypeError("callback result must be None, bool, int or float")


_TYPED = C.CFUNCTYPE(C.c_int32, C.c_void_p, C.c_void_p, C.c_size_t, C.POINTER(_Argument),
                     C.c_size_t, C.POINTER(_Result))


class Runtime:
    def __init__(self, library):
        self.lib = C.CDLL(str(Path(library).resolve(strict=True)))
        self.lib.blyx_abi_version.argtypes = []
        self.lib.blyx_abi_version.restype = C.c_uint32
        if self.lib.blyx_abi_version() != 1:
            raise ValueError("Expected Blyx embedding ABI version 1")
        self.lib.blyx_run_v1.argtypes = [C.c_char_p, C.c_size_t, C.c_uint64, C.c_void_p, _SINK, _UNARY]
        self.lib.blyx_run_v1.restype = C.c_int32
        self._typed_entry = getattr(self.lib, "blyx_run_v2", None)
        if self._typed_entry is not None:
            self._typed_entry.argtypes = [C.c_char_p, C.c_size_t, C.c_uint64, C.c_void_p, _SINK, _TYPED]
            self._typed_entry.restype = C.c_int32

    def run(self, source, *, functions=None, steps=1_000_000):
        """Run with the original single-double host ABI."""
        return self._run(source, functions, steps, typed=False)

    def run_typed(self, source, *, functions=None, steps=1_000_000):
        """Run with scalar, UTF-8 and vector arguments and a scalar callback result."""
        if self._typed_entry is None:
            raise RuntimeError("The loaded Blyx library does not export blyx_run_v2")
        return self._run(source, functions, steps, typed=True)

    def _run(self, source, functions, steps, *, typed):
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

        def call(_, name, length, *args):
            try:
                fn = functions[C.string_at(name, length).decode("utf-8")]
                if typed:
                    values, count, result = args
                    result.contents.assign(fn(*(values[i].value() for i in range(count))))
                else:
                    value, result = args
                    result[0] = fn(value)
                return 0
            except BaseException as error:
                errors.append(error)
                return 1

        entry, callback = (self._typed_entry, _TYPED) if typed else (self.lib.blyx_run_v1, _UNARY)
        host = callback(call) if functions is not None else callback()
        status = entry(raw, len(raw), steps, None, sink, host)
        if errors:
            raise errors[0]
        if status:
            raise ValueError(diagnostics.decode("utf-8", errors="replace").strip() or f"Blyx error {status}")
        return output.decode("utf-8")
