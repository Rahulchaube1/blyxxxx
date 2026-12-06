"""Run with the path of the actual built native shared library."""
import math
import sys
from blyx import Runtime

vm = Runtime(sys.argv[1])
assert vm.run('fn main() { println!(host_call("sqrt", 81)); }', functions={"sqrt": math.sqrt}) == "9\n"
assert vm.run('fn main() { println!(21 + 21); }') == "42\n"
for source, kwargs, error in [
    ('fn main() { println!(host_call("sqrt", 4)); }', {}, ValueError),
    ('fn main() { println!(host_call("missing", 4)); }', {"functions": {}}, KeyError),
    ('fn main( {', {}, ValueError),
    ('fn main(){ while true {} }', {"steps": 100}, ValueError),
]:
    try:
        vm.run(source, **kwargs)
    except error:
        pass
    else:
        raise AssertionError(source)
print("Native C ABI and Python verified for execution, callbacks, errors and the VM step limit.")
