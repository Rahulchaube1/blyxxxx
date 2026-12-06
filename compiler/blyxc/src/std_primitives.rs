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
}

pub fn is_data_module(name: &str) -> bool {
    matches!(name, "std::unicode" | "std::csv" | "std::json")
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn is_vm_module(name: &str) -> bool {
    name == "std::rt" || is_data_module(name)
}

impl Primitive {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "unicode_len" => Self::UnicodeLen,
            "unicode_at" => Self::UnicodeAt,
            "unicode_slice" => Self::UnicodeSlice,
            "csv_rows" => Self::CsvRows,
            "csv_columns" => Self::CsvColumns,
            "csv_cell" => Self::CsvCell,
            "json_valid" => Self::JsonValid,
            "json_kind" => Self::JsonKind,
            "json_string" => Self::JsonString,
            "json_pointer" => Self::JsonPointer,
            _ => return None,
        })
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
