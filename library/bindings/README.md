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
