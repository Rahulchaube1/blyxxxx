use super::{vm::Continuation, CompiledProgram, Vm, DEFAULT_MAX_STEPS};
use blyx_parser::BlyxParser;
use std::{
    cell::RefCell,
    io::{self, Write},
};

// The host fills this buffer between prepare and evaluate. Both run on one worker.
thread_local! { static SOURCE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; }
// Each JS evaluation has its own WebAssembly instance, including across timer waits.
thread_local! { static PAUSED: RefCell<Option<(CompiledProgram, Continuation)>> = const { RefCell::new(None) }; }
#[link(wasm_import_module = "blyx")]
unsafe extern "C" {
    fn output(ptr: *const u8, len: usize);
    fn diagnostic(line: usize, column: usize, ptr: *const u8, len: usize);
    fn clock_ns() -> i64;
    fn wake_at(deadline: i64);
}

pub(crate) fn now_ns() -> i64 {
    unsafe { clock_ns() }
}

fn drive(program: CompiledProgram, paused: Option<Continuation>) -> i32 {
    let (vm, result) = if let Some(state) = paused {
        let mut vm = Vm::from_pause(&program, state, Console);
        let result = vm.dispatch();
        (vm, result)
    } else {
        let mut vm = Vm::new(&program, DEFAULT_MAX_STEPS, Console);
        let result = vm.run_main();
        (vm, result)
    };
    if let Err(message) = result {
        unsafe { diagnostic(0, 0, message.as_ptr(), message.len()) };
        return 4;
    }
    if let Some((deadline, state)) = vm.into_pause() {
        PAUSED.with_borrow_mut(|slot| *slot = Some((program, state)));
        unsafe { wake_at(deadline) };
        return 5;
    }
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn resume() -> i32 {
    match PAUSED.with_borrow_mut(Option::take) {
        Some((program, state)) => drive(program, Some(state)),
        None => 2,
    }
}

struct Console;
impl Write for Console {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        unsafe { output(bytes.as_ptr(), bytes.len()) };
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn prepare(len: usize) -> *mut u8 {
    PAUSED.with_borrow_mut(Option::take);
    if len > 256 * 1024 {
        return std::ptr::null_mut();
    }
    SOURCE.with_borrow_mut(|buffer| {
        buffer.resize(len, 0);
        buffer.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn evaluate(run: bool) -> i32 {
    SOURCE.with_borrow(|buffer| {
        let Ok(source) = std::str::from_utf8(buffer) else { return 2 };
        let mut parser = BlyxParser::new(source);
        let file = parser.parse_file("main.blyx");
        for err in parser.errors().iter().take(100) {
            unsafe {
                diagnostic(err.span.line, err.span.column, err.message.as_ptr(), err.message.len())
            };
        }
        if parser.has_errors() {
            return 1;
        }
        if run {
            return drive(CompiledProgram::compile(&file), None);
        }
        0
    })
}
