// Use one spelling table for dispatch and suggestions. Successful calls keep the
// compiler's normal string match. Only failed lookups enumerate candidates.
macro_rules! operation_names {
    ($table_vis:vis const $table:ident; $lookup_vis:vis fn $lookup:ident -> $kind:ident;
     $($name:literal => $operation:ident),+ $(,)?) => {
        $table_vis const $table: &[(&str, $kind)] = &[$(($name, $kind::$operation)),+];
        $lookup_vis fn $lookup(name: &str) -> Option<$kind> {
            Some(match name { $($name => $kind::$operation,)+ _ => return None })
        }
    };
}
pub(crate) use operation_names;

/// Prefer silence to an ambiguous guess. Adjacent transpositions count as one edit.
pub(crate) fn nearest<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let len = name.chars().take(65).count();
    if !(2..=64).contains(&len) {
        return None;
    }
    let limit = if len <= 5 { 1 } else { 2 };
    let mut best = limit + 1;
    let mut found = None;
    let mut tied = false;
    for (index, candidate) in candidates.into_iter().enumerate() {
        // A miss inside generated code must not scan an unbounded symbol table.
        // Suppress the guess entirely instead of choosing from an incomplete scope.
        if index >= 512 {
            return None;
        }
        // Avoid expensive comparisons with enormous identifiers.
        if len.abs_diff(candidate.chars().take(67).count()) > limit {
            continue;
        }
        let distance = strsim::osa_distance(name, candidate);
        if distance <= limit {
            if distance < best {
                best = distance;
                found = Some(candidate);
                tied = false;
            } else if distance == best && found != Some(candidate) {
                tied = true;
            }
        }
    }
    found.filter(|_| !tied)
}

pub fn unknown_name<'a>(
    kind: &str,
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> String {
    let mut message = format!("[E0101] unknown {kind} '{name}'");
    if let Some(other) = nearest(name, candidates) {
        message.push_str(&format!("\n  help: did you mean `{other}`?"));
    }
    message
}

pub fn type_mismatch(expected: &str, actual: &str) -> String {
    let hint = match (expected, actual) {
        ("boolean" | "bool", "i64") => {
            "Use a comparison such as `count != 0` if nonzero means true."
        }
        ("boolean" | "bool", "f64") => {
            "Use a comparison such as `value != 0.0` if nonzero means true."
        }
        ("boolean" | "bool", "str") => {
            "Compare the text to the value you expect. Write a Boolean literal as `true` or `false` without quotes."
        }
        ("integer" | "i64", "f64") => {
            "For a whole-number constant, use an integer literal such as `2`. For fractional data, decide how it should be rounded."
        }
        ("f64", "i64") => "For a floating-point constant, use a decimal literal such as `2.0`.",
        ("a number" | "i64" | "f64" | "integer", "str") => {
            "A quoted number is text. Use a numeric literal such as `12` or parse the input before doing arithmetic."
        }
        ("vector", _) => "Supply numeric elements in a vector, for example `[1.0, 2.0]`.",
        _ => "",
    };
    let mut message = format!("[E0102] expected {expected}, got {actual}");
    if !hint.is_empty() {
        message.push_str("\n  help: ");
        message.push_str(hint);
    }
    message
}
