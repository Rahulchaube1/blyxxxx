//! Host embedding ABI. The caller owns every input, callback and temporary output buffer.
use crate::{CompiledProgram, Vm};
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
    let call = |name: &str, x: f64| {
        let callback =
            unary.ok_or_else(|| "host_call requires a registered embedding host".to_string())?;
        let mut y = 0.0;
        let code = unsafe { callback(context, name.as_ptr(), name.len(), x, &mut y) };
        if code == 0 {
            Ok(y)
        } else {
            Err(format!("host function '{name}' returned status {code}"))
        }
    };
    let result = {
        let mut vm = Vm::new(&program, steps, &mut console);
        vm.register_host(&call);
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
