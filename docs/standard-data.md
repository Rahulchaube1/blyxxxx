# Standard data modules

A station report can arrive as CSV with quoted city names or as JSON with IDs too large for a floating-point number. The same Blyx program can read both and count Unicode scalars in their labels. The interpreter reads the example without external programs. [Run the station report in the playground](https://www.blyx-lang.space/play?example=station-records)

To run it on your computer, download the dated nightly and save the example as `station-records.blyx`. From the archive directory, run `./blyx run station-records.blyx` (PowerShell: `.\blyx.exe run station-records.blyx`). The stable CLI 0.6.0 and published editor 1.8.0 predate these modules. [Nightly downloads and checksums](https://www.blyx-lang.space/download#nightly) · [Example source](../examples/stdlib/station-records.blyx)

Each source file imports the module whose functions it calls. Code importing a vendor module receives that module’s public Blyx functions. The vendor module retains its own standard-library imports.

## Unicode

`use std::unicode;` provides zero-based indexes in Unicode scalar values. In `"a🐦"`, the bird occupies one index and four UTF-8 bytes. A letter plus a combining accent occupies two indexes.

| Call | Result |
| --- | --- |
| `unicode_len(text)` | Scalar count as an integer. |
| `unicode_at(text, index)` | One scalar as a string. |
| `unicode_slice(text, start, count)` | A string containing exactly `count` scalars. |

An empty slice at the end succeeds. Negative positions, negative counts and slices past the end raise a runtime error. These functions scan UTF-8 from the beginning of the input. Grapheme-cluster segmentation and Unicode normalization require separate operations.

## CSV

Import `std::csv` to read comma-separated records. Fields can contain commas, double quotes, CRLF and LF inside a quoted field. Write two consecutive quotes to encode one literal quote. LF and CRLF terminate records. Fields in each row are indexed from zero and rows may have different widths.

| Call | Result |
| --- | --- |
| `csv_rows(text)` | Number of records. Empty input has zero records. |
| `csv_columns(text, row)` | Number of fields in one record. |
| `csv_cell(text, row, column)` | Decoded field text, including whitespace. |

A trailing delimiter introduces an empty field. A final line ending closes the last record. Any malformed record or out-of-range coordinate raises a runtime error. Each call scans the whole input and materializes only its requested field. Repeatedly scanning many cells in a large file has a corresponding cost. The quoting rules follow [RFC 4180](https://www.rfc-editor.org/rfc/rfc4180).

## JSON

`use std::json;` handles objects, arrays, strings, numbers, booleans and null.

| Call | Result |
| --- | --- |
| `json_valid(text)` | Boolean indicating whether the text is one accepted JSON value within the runtime limits. |
| `json_kind(text)` | One of `object`, `array`, `string`, `number`, `boolean` and `null`. |
| `json_pointer(text, path)` | Original JSON text of the selected value, with number digits preserved. |
| `json_string(text)` | Decodes a JSON string, including escapes and UTF-16 surrogate pairs. |

An empty pointer selects the root. In a path such as `/records/0/id`, `0` selects the first array element. Escape `/` in a key as `~1` and `~` as `~0`. Missing paths, malformed escapes and attempts to decode a non-string raise a runtime error. When an object repeats a key, lookup returns its last occurrence. The parser accepts up to 8 MiB, 65,536 values and a nesting depth of 96 below the root. It rejects unpaired UTF-16 surrogates. Each call parses its input. See [JSON](https://www.rfc-editor.org/rfc/rfc8259) and [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901).

## Host HTTP client

`use std::http;` provides `http_get_text(url)` for retrieving UTF-8 text over HTTP or HTTPS. To count scalars in a response, use the [command-line example](../examples/stdlib/http_get.blyx).

```sh
blyx run examples/stdlib/http_get.blyx -- https://example.com
```

The hosted launcher builds this program through the native Rust backend. Building requires rustc and a target linker. Running the compiled client requires the curl executable accessible on PATH. curl verifies HTTPS using its configured trust store. The client follows up to three HTTP(S) redirects, has a five-second connection timeout and a fifteen-second total timeout, and limits a body to 4 MiB. An unsuccessful HTTP response, transport error, oversized body or invalid UTF-8 produces a runtime error. This call runs in native applications with host network access. The browser playground has no host networking API.

The portable Unicode, CSV and JSON modules also compile with `blyx build --backend rustc`. A resulting standalone program using only these modules runs without curl or a compiler. The self-hosted backend currently supports a smaller language subset.

## Reproduce the checks

```sh
python tools/test-standard-data.py target/debug/blyx
node tools/test-standard-data-wasm.mjs
```

The first suite builds and runs the examples, compares scalar indexes, CSV cells and JSON lookups against independently calculated results, and exercises a local HTTP server. The second suite runs the same station example through both bundled WebAssembly files.
