//! Host embedding ABI. The caller owns every input, callback and temporary output buffer.
use crate::{CompiledProgram, Value, Vm, vm::HostFunction};
use blyx_parser::BlyxParser;
use std::{
    ffi::c_void,
    io::{self, Write},
};

type Sink = unsafe extern "C" fn(*mut c_void, u32, *const u8, usize) -> i32;
type Unary = unsafe extern "C" fn(*mut c_void, *const u8, usize, f64, *mut f64) -> i32;

struct Console {
    context: *mut c_void,
    sink: Sink,
}

impl Console {
    fn send(&self, channel: u32, bytes: &[u8]) -> bool {
        unsafe { (self.sink)(self.context, channel, bytes.as_ptr(), bytes.len()) == 0 }
    }
}

impl Write for Console {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.send(0, bytes) {
            Ok(bytes.len())
        } else {
            Err(io::Error::other("output callback stopped the program"))
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn blyx_abi_version() -> u32 {
    1
}

/// Executes one UTF-8 source module. Callbacks run synchronously on the calling thread.
///
/// # Safety
/// Non-null pointers must address valid memory throughout the call. Callbacks must
/// follow the declared C ABI, return normally and consume borrowed bytes before return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn blyx_run_v1(
    source: *const u8,
    size: usize,
    steps: u64,
    context: *mut c_void,
    sink: Option<Sink>,
    unary: Option<Unary>,
) -> i32 {
    let call = |name: &str, args: &[Value]| {
        let x = match args {
            [Value::Int(x)] => *x as f64,
            [Value::Float(x)] => *x,
            _ => return Err("host_call expects a function name and one numeric argument".into()),
        };
        let callback =
            unary.ok_or_else(|| "host_call requires a registered embedding host".to_string())?;
        let mut y = 0.0;
        let code = unsafe { callback(context, name.as_ptr(), name.len(), x, &mut y) };
        if code == 0 {
            Ok(Value::Float(y))
        } else {
            Err(format!("host function '{name}' returned status {code}"))
        }
    };
    unsafe { execute(source, size, steps, context, sink, &call) }
}

// Constants, field order and units are also published in library/bindings/blyx.h.
const UNIT: u32 = 0;
const BOOL: u32 = 1;
const I64: u32 = 2;
const F64: u32 = 3;
const UTF8: u32 = 4;
const F64_SLICE: u32 = 5;

#[repr(C)]
struct HostArgument {
    kind: u32,
    integer: i64,
    number: f64,
    data: *const c_void,
    length: usize,
}

impl From<&Value> for HostArgument {
    fn from(value: &Value) -> Self {
        let mut arg =
            Self { kind: UNIT, integer: 0, number: 0.0, data: std::ptr::null(), length: 0 };
        match value {
            Value::Unit => {}
            Value::Bool(x) => {
                arg.kind = BOOL;
                arg.integer = i64::from(*x);
            }
            Value::Int(x) => {
                arg.kind = I64;
                arg.integer = *x;
            }
            Value::Float(x) => {
                arg.kind = F64;
                arg.number = *x;
            }
            Value::Str(s) => {
                arg.kind = UTF8;
                arg.data = s.as_ptr().cast();
                arg.length = s.len();
            }
            Value::Vector(v) => {
                arg.kind = F64_SLICE;
                arg.data = v.as_ptr().cast();
                arg.length = v.len();
            }
        }
        arg
    }
}

#[repr(C)]
struct HostResult {
    kind: u32,
    integer: i64,
    number: f64,
}

type Typed = unsafe extern "C" fn(
    *mut c_void,
    *const u8,
    usize,
    *const HostArgument,
    usize,
    *mut HostResult,
) -> i32;

/// Runs the same VM as v1 with borrowed, typed arguments and a scalar callback result.
///
/// # Safety
/// The v1 pointer and callback requirements apply. The host may read borrowed strings
/// and vector elements only for the duration of the call. It must return normally.
#[unsafe(no_mangle)]
unsafe extern "C" fn blyx_run_v2(
    source: *const u8,
    size: usize,
    steps: u64,
    context: *mut c_void,
    sink: Option<Sink>,
    typed: Option<Typed>,
) -> i32 {
    let call = |name: &str, values: &[Value]| {
        let callback =
            typed.ok_or_else(|| "host_call requires a registered embedding host".to_string())?;
        let args: Vec<HostArgument> = values.iter().map(HostArgument::from).collect();
        let mut result = HostResult { kind: UNIT, integer: 0, number: 0.0 };
        let status = unsafe {
            callback(context, name.as_ptr(), name.len(), args.as_ptr(), args.len(), &mut result)
        };
        if status != 0 {
            return Err(format!("host function '{name}' returned status {status}"));
        }
        match (result.kind, result.integer) {
            (UNIT, _) => Ok(Value::Unit),
            (BOOL, 0 | 1) => Ok(Value::Bool(result.integer != 0)),
            (I64, x) => Ok(Value::Int(x)),
            (F64, _) => Ok(Value::Float(result.number)),
            _ => Err(format!("host function '{name}' returned an invalid scalar")),
        }
    };
    unsafe { execute(source, size, steps, context, sink, &call) }
}

unsafe fn execute(
    source: *const u8,
    size: usize,
    steps: u64,
    context: *mut c_void,
    sink: Option<Sink>,
    call: &HostFunction<'_>,
) -> i32 {
    let Some(sink) = sink else { return 2 };
    let mut console = Console { context, sink };
    if source.is_null() || size > 256 * 1024 || steps == 0 {
        console.send(1, b"expected UTF-8 source (at most 256 KiB) and a positive step budget");
        return 2;
    }
    let bytes = unsafe { std::slice::from_raw_parts(source, size) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        console.send(1, b"invalid UTF-8 source");
        return 2;
    };
    let mut parser = BlyxParser::with_file(text, "<embedded>");
    let ast = parser.parse_file("<embedded>");
    if parser.has_errors() {
        for error in parser.errors().iter().take(100) {
            console.send(
                1,
                format!("{}:{}: {}\n", error.span.line, error.span.column, error.message)
                    .as_bytes(),
            );
        }
        return 1;
    }
    let program = CompiledProgram::compile(&ast);
    let result = {
        let mut vm = Vm::new(&program, steps, &mut console);
        vm.register_host(call);
        vm.run_main()
    };
    match result {
        Ok(_) => 0,
        Err(message) => {
            console.send(1, message.as_bytes());
            3
        }
    }
}
