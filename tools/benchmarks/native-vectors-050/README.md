# Four vector statistics

Each fresh process evaluates a dot product, squared distance, cosine similarity and sum on two 4,096-element vectors. It swaps the inputs after each pass and prints a checksum after 10,000 passes. The expected checksum follows directly from the input pattern. Every warm-up and timed invocation must print it.

On Linux x86-64 with Python 3, GCC, rustc and Go installed, unpack the Linux archive from the main Blyx 0.5.0 release and run

```sh
python3 measure.py --compiler /path/to/blyxc-selfhost --output local.json
```

Blyx uses four built-in operations. The C++, Rust, Go and Python references fuse the arithmetic into one traversal. C++ is timed once with its ordinary floating-point rules and once with relaxed rules. The latter permits the compiler to reassociate sums. CPU target flags and compiler versions are recorded. The Python reference uses a plain interpreter loop.

The runner pins all child processes to one logical CPU, warms each program once, then interleaves fresh process launches in a seeded order. Native entries have seven samples each and Python has three. The elapsed time includes process startup, data setup, calculation and printing. Blyx embeds its input vectors as literals, while the reference programs construct them at startup. The Blyx compile and all measured programs run with an empty `PATH`. Timings are sensitive to hardware, load and compiler flags. This experiment defines new input data and controls for the published artwork.

After the timed comparison, `deadlines.blyx` schedules 64 deadlines two milliseconds apart. Each observation is the difference in nanoseconds between the clock immediately after the wait and the requested deadline. Printing each observation happens after its clock read and before the next wait. The report retains all 64 values.

The runner also repeats the four Blyx operations on signed, fractional inputs. The length, operation order and pass count stay the same. This time the two input patterns use division by 79 and 83, plus decimal offsets. A reference computed with Python’s `math.fsum` and `math.hypot` checks each warm-up and timed result to a relative tolerance of 2 × 10⁻¹¹. The JSON records the checksum and all seven timings separately. This second workload exercises reductions that round during accumulation.
