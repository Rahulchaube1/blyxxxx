// Native bindings for std::unicode, std::csv and std::json.
fn unicode_len(s: String) -> i64 {
    blyx_data::unicode_len(&s)
}
fn unicode_at(s: String, index: i64) -> String {
    blyx_data::unicode_slice(&s, index, 1).unwrap_or_else(|e| fail(e)).to_owned()
}
fn unicode_slice(s: String, start: i64, count: i64) -> String {
    blyx_data::unicode_slice(&s, start, count).unwrap_or_else(|e| fail(e)).to_owned()
}
fn csv_rows(s: String) -> i64 {
    blyx_data::csv_rows(&s).unwrap_or_else(|e| fail(e))
}
fn csv_columns(s: String, row: i64) -> i64 {
    blyx_data::csv_columns(&s, row).unwrap_or_else(|e| fail(e))
}
fn csv_cell(s: String, row: i64, column: i64) -> String {
    blyx_data::csv_cell(&s, row, column).unwrap_or_else(|e| fail(e))
}
fn json_valid(s: String) -> bool {
    blyx_data::json(&s).is_ok()
}
fn json_kind(s: String) -> String {
    blyx_data::json(&s).unwrap_or_else(|e| fail(e)).name().to_owned()
}
fn json_string(s: String) -> String {
    blyx_data::json(&s).unwrap_or_else(|e| fail(e)).string().unwrap_or_else(|e| fail(e)).to_owned()
}
fn json_pointer(s: String, path: String) -> String {
    blyx_data::json(&s).unwrap_or_else(|e| fail(e)).pointer(&path).unwrap_or_else(|e| fail(e)).raw.to_owned()
}
