//! Portable standard-library names shared by the module linker and both code generators.
use crate::{std_data::*, vm::Value};
use blyx_ast::{BlyxFile, Item};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    UnicodeLen,
    UnicodeAt,
    UnicodeSlice,
    CsvRows,
    CsvColumns,
    CsvCell,
    JsonValid,
    JsonKind,
    JsonString,
    JsonPointer,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Imports {
    unicode: bool,
    csv: bool,
    json: bool,
}
impl Imports {
    pub(crate) fn from_file(file: &BlyxFile) -> Self {
        let mut imports = Self::default();
        for item in &file.items {
            if let Item::Use(u) = item {
                match u.path.as_str() {
                    "std::unicode" => imports.unicode = true,
                    "std::csv" => imports.csv = true,
                    "std::json" => imports.json = true,
                    _ => {}
                }
            }
        }
        imports
    }
    pub(crate) fn contains(self, p: Primitive) -> bool {
        match p.module() {
            "std::unicode" => self.unicode,
            "std::csv" => self.csv,
            "std::json" => self.json,
            _ => false,
        }
    }
    pub(crate) fn visible_names(&self) -> impl Iterator<Item = &str> {
        Primitive::NAMES.iter().filter_map(move |(name, p)| self.contains(*p).then_some(*name))
    }
}

pub fn is_data_module(name: &str) -> bool {
    matches!(name, "std::unicode" | "std::csv" | "std::json")
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn is_vm_module(name: &str) -> bool {
    name == "std::rt" || is_data_module(name)
}

impl Primitive {
    crate::diagnostic_hints::operation_names! {
        const NAMES; pub fn named -> Primitive;
        "unicode_len" => UnicodeLen, "unicode_at" => UnicodeAt, "unicode_slice" => UnicodeSlice,
        "csv_rows" => CsvRows, "csv_columns" => CsvColumns, "csv_cell" => CsvCell,
        "json_valid" => JsonValid, "json_kind" => JsonKind, "json_string" => JsonString,
        "json_pointer" => JsonPointer,
    }
    pub fn module(self) -> &'static str {
        match self {
            Self::UnicodeLen | Self::UnicodeAt | Self::UnicodeSlice => "std::unicode",
            Self::CsvRows | Self::CsvColumns | Self::CsvCell => "std::csv",
            Self::JsonValid | Self::JsonKind | Self::JsonString | Self::JsonPointer => "std::json",
        }
    }
    pub(crate) fn call(self, args: &[Value]) -> Result<Value, String> {
        Ok(match (self, args) {
            (Self::UnicodeLen, [Value::Str(s)]) => Value::Int(unicode_len(s)),
            (Self::UnicodeAt, [Value::Str(s), Value::Int(index)]) => {
                Value::Str(Rc::new(unicode_slice(s, *index, 1)?.to_owned()))
            }
            (Self::UnicodeSlice, [Value::Str(s), Value::Int(start), Value::Int(count)]) => {
                Value::Str(Rc::new(unicode_slice(s, *start, *count)?.to_owned()))
            }
            (Self::CsvRows, [Value::Str(s)]) => Value::Int(csv_rows(s)?),
            (Self::CsvColumns, [Value::Str(s), Value::Int(row)]) => {
                Value::Int(csv_columns(s, *row)?)
            }
            (Self::CsvCell, [Value::Str(s), Value::Int(row), Value::Int(column)]) => {
                Value::Str(Rc::new(csv_cell(s, *row, *column)?))
            }
            (Self::JsonValid, [Value::Str(s)]) => Value::Bool(json(s).is_ok()),
            (Self::JsonKind, [Value::Str(s)]) => Value::Str(Rc::new(json(s)?.name().to_owned())),
            (Self::JsonString, [Value::Str(s)]) => {
                Value::Str(Rc::new(json(s)?.string()?.to_owned()))
            }
            (Self::JsonPointer, [Value::Str(s), Value::Str(path)]) => {
                Value::Str(Rc::new(json(s)?.pointer(path)?.raw.to_owned()))
            }
            _ => return Err(format!("invalid arguments to {self:?}")),
        })
    }
}
