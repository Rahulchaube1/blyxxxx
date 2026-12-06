# Embed the Blyx VM

A native host can run a UTF-8 Blyx module, collect printed output and diagnostics, and expose selected C functions through the stable v1 callback signatures. Callbacks execute synchronously on the calling thread. A host can pass private state using the context pointer. It retains ownership of all memory. The numeric callback takes one double and returns one double plus a status code. List and pointer arguments, arbitrary shared-library imports from source, and C ABI exports from Direct executables remain outside this interface.

```sh
cargo build --release -p blyxc --lib
```

The library is `libblyxc.so` on Linux, `libblyxc.dylib` on macOS, and `blyxc.dll` on Windows. Link a C application using the declarations in `blyx.h`. Python can load the library using the provided `blyx.py` module.

```python
import math
from blyx import Runtime

runtime = Runtime("target/release/libblyxc.so")
output = runtime.run('fn main() { println!(host_call("sqrt", 81)); }',
                     functions={"sqrt": math.sqrt})
print(output, end="")  # 9
```

To run the same checks on your platform, pass the path to the built library to `python library/bindings/test_bridge.py`. The runtime budget counts VM steps. Host callbacks and operating system waits execute in the calling process and use its privileges. Embed trusted programs and callbacks.

## Query SQLite and call BLAS

The development build also exports `blyx_run_v2`. A C host can pass named functions to a Blyx program and receive integers, doubles, booleans, UTF-8 text and numeric vectors. The function can return an integer, double, boolean or unit. The `blyx_run_v1` entry point and its version query continue to serve existing hosts. A 0.6.0 release binary supports the v1 example above.

The sales example uses the same two Blyx calls from a C host and a Python host. In the C host, SQLite sums units in the north region starting at transaction 9007199254740993. That ID and its predecessor would compare equal if both were passed as doubles. Sending the ID as an integer selects the correct rows and returns 11. The second call passes two vectors directly to `cblas_ddot`, which multiplies prices by quantities and returns 15.

On Linux, install the development packages for SQLite and a CBLAS implementation (`libsqlite3-dev` and `libblas-dev` on Ubuntu). Run these commands from the repository root.

```sh
cargo build --locked -p blyxc --lib
cc -std=c11 library/bindings/examples/sales.c -Ltarget/debug -lblyxc -lsqlite3 -lblas -o /tmp/blyx-sales
LD_LIBRARY_PATH="$PWD/target/debug" /tmp/blyx-sales library/bindings/examples/sales.blyx
python library/bindings/test_typed.py target/debug/libblyxc.so
```

From Python, `Runtime.run_typed(source, functions={...})` supplies the same arguments as Python values. Strings are decoded as UTF-8 and numeric vectors become tuples. From C, names, text and vector memory are borrowed until the callback returns. A host that retains data must copy it. Vector lengths count doubles, and string lengths count bytes. The host chooses which functions are visible to each program. A failed callback stops the VM and identifies the function in its diagnostic. [C host](examples/sales.c) · [Blyx program](examples/sales.blyx) · [Python host and boundary tests](test_typed.py)
