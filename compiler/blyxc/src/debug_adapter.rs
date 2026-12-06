use crate::protocol;
use crate::vm::{CompiledProgram, DEFAULT_MAX_STEPS, DebugFrame, Vm};
use blyx_ast::Item;
use blyx_parser::BlyxParser;
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone)]
struct Sender(Arc<Mutex<i64>>);

impl Sender {
    fn send(&self, mut body: Json) -> io::Result<()> {
        let mut seq = self.0.lock().unwrap();
        *seq += 1;
        body["seq"] = json!(*seq);
        protocol::send(&mut io::stdout().lock(), body)
    }
    fn event(&self, event: &str, body: Json) -> io::Result<()> {
        self.send(json!({"type":"event","event":event,"body":body}))
    }
    fn reply(&self, msg: &Json, result: Result<Json, String>) -> io::Result<()> {
        let (success, body, message) = match result {
            Ok(b) => (true, b, None),
            Err(e) => (false, Json::Null, Some(e)),
        };
        let mut reply = json!({"type":"response","request_seq":msg["seq"],"command":msg["command"],"success":success,"body":body});
        if let Some(m) = message {
            reply["message"] = json!(m);
        }
        self.send(reply)
    }
}
struct Output(Sender);
impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .event("output", json!({"category":"stdout","output":String::from_utf8_lossy(buf)}))?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, Default)]
enum Motion {
    #[default]
    Continue,
    Entry,
    Pause,
    Step(usize),
}
#[derive(Default)]
struct State {
    stopped: bool,
    finished: bool,
    cancel: bool,
    motion: Motion,
    breakpoints: BTreeSet<usize>,
    frames: Vec<DebugFrame>,
}
type Shared = Arc<(Mutex<State>, Condvar)>;

fn stop_at(shared: &Shared, tx: &Sender, frames: &[DebugFrame]) -> Result<(), String> {
    let (state, cv) = &**shared;
    let mut s = state.lock().unwrap();
    if s.cancel {
        return Err("debug session closed".into());
    }
    let Some(top) = frames.first() else { return Ok(()) };
    let reason = match s.motion {
        Motion::Entry => Some("entry"),
        Motion::Pause => Some("pause"),
        _ if s.breakpoints.contains(&top.span.line) => Some("breakpoint"),
        Motion::Step(limit) if frames.len() <= limit => Some("step"),
        _ => None,
    };
    let Some(reason) = reason else { return Ok(()) };
    s.frames = frames.to_vec();
    s.stopped = true;
    tx.event("stopped", json!({"reason":reason,"threadId":1,"allThreadsStopped":true}))
        .map_err(|e| e.to_string())?;
    while s.stopped && !s.cancel {
        s = cv.wait(s).unwrap();
    }
    if s.cancel { Err("debug session closed".into()) } else { Ok(()) }
}

fn parse(text: &str, path: &Path) -> Result<blyx_ast::BlyxFile, String> {
    let mut p = BlyxParser::new(text);
    let ast = p.parse_file(&path.to_string_lossy());
    if let Some(e) = p.errors().first() {
        return Err(format!("{}:{}:{}: {}", path.display(), e.span.line, e.span.column, e.message));
    }
    if let Some(name) = ast.items.iter().find_map(|i| match i {
        Item::Use(u) if !crate::std_primitives::is_vm_module(&u.path) => Some(u.path.as_str()),
        _ => None,
    }) {
        return Err(format!(
            "cannot debug native import {name}: this adapter runs the single-file Blyx bytecode VM"
        ));
    }
    Ok(ast)
}
struct Launch {
    path: PathBuf,
    source: String,
    lines: BTreeSet<usize>,
    budget: u64,
}
impl Launch {
    fn from(args: &Json) -> Result<Self, String> {
        let path = PathBuf::from(args["program"].as_str().ok_or("launch requires program")?)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if path.extension().is_none_or(|e| e != "blyx") {
            return Err("choose a .blyx source file".into());
        }
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let lines = CompiledProgram::compile_debug(&parse(&source, &path)?).breakable_lines();
        let budget = args
            .get("maxSteps")
            .map(|v| v.as_u64().filter(|n| *n > 0).ok_or("maxSteps must be positive"))
            .transpose()?
            .unwrap_or(DEFAULT_MAX_STEPS);
        Ok(Self { path, source, lines, budget })
    }
}

fn execute(source: String, path: PathBuf, budget: u64, shared: Shared, tx: Sender) {
    let result = (|| {
        let file = parse(&source, &path)?;
        let program = CompiledProgram::compile_debug(&file);
        let mut vm = Vm::new(&program, budget, Output(tx.clone()));
        vm.set_observer(|frames| stop_at(&shared, &tx, frames));
        vm.run_main().map(|_| ())
    })();
    let mut state = shared.0.lock().unwrap();
    state.finished = true;
    state.stopped = false;
    if state.cancel {
        return;
    }
    let exit = if let Err(e) = result {
        let _ = tx.event("output", json!({"category":"stderr","output":format!("{e}\n")}));
        1
    } else {
        0
    };
    let _ = tx.event("exited", json!({"exitCode":exit}));
    let _ = tx.event("terminated", json!({}));
}

pub fn serve() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let tx = Sender(Arc::new(Mutex::new(0)));
    let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
    let mut launch: Option<Launch> = None;
    let mut started = false;
    let mut line_base = 1;
    let mut column_base = 1;
    while let Some(msg) = protocol::read(&mut input)? {
        if msg["type"] != "request" {
            continue;
        }
        let args = &msg["arguments"];
        let cmd = msg["command"].as_str().unwrap_or("");
        let mut state = shared.0.lock().unwrap();
        let result: Result<Json, String> = (|| match cmd {
            "initialize" => {
                line_base = usize::from(args["linesStartAt1"].as_bool().unwrap_or(true));
                column_base = usize::from(args["columnsStartAt1"].as_bool().unwrap_or(true));
                Ok(json!({"supportsConfigurationDoneRequest":true,"supportsTerminateRequest":true}))
            }
            "launch" if launch.is_none() => {
                launch = Some(Launch::from(args)?);
                if args["stopOnEntry"].as_bool() == Some(true) {
                    state.motion = Motion::Entry;
                }
                Ok(json!({}))
            }
            "setBreakpoints" => {
                let l = launch.as_ref().ok_or("launch a Blyx program first")?;
                let path =
                    args["source"]["path"].as_str().and_then(|p| Path::new(p).canonicalize().ok());
                let same = path.as_ref() == Some(&l.path);
                if same {
                    state.breakpoints.clear();
                }
                let mut list = Vec::new();
                for b in args["breakpoints"].as_array().into_iter().flatten() {
                    let requested = b["line"].as_u64().unwrap_or(0) as usize;
                    let line = requested.saturating_add(1).saturating_sub(line_base);
                    let valid = same && l.lines.contains(&line);
                    if valid {
                        state.breakpoints.insert(line);
                    }
                    list.push(json!({"verified":valid,"line":requested,"message":if valid{None}else{Some("No executable Blyx statement on this line of the launched source")}}));
                }
                Ok(json!({"breakpoints":list}))
            }
            "setExceptionBreakpoints" => Ok(json!({"breakpoints":[]})),
            "configurationDone" if !started => {
                let l = launch.as_ref().ok_or("launch a program first")?;
                tx.reply(&msg, Ok(json!({}))).map_err(|e| e.to_string())?;
                started = true;
                let args = (l.source.clone(), l.path.clone(), l.budget, shared.clone(), tx.clone());
                std::thread::spawn(move || execute(args.0, args.1, args.2, args.3, args.4));
                Ok(Json::Null)
            }
            "threads" => Ok(json!({"threads":[{"id":1,"name":"Blyx VM"}]})),
            "stackTrace" if state.stopped => {
                let l = launch.as_ref().unwrap();
                let frames:Vec<_>=state.frames.iter().enumerate().map(|(i,f)|{
                    let start=l.source[..f.span.start].rfind('\n').map_or(0,|n|n+1);
                    json!({"id":i+1,"name":f.function,"source":{"name":l.path.file_name().unwrap().to_string_lossy(),"path":l.path},
                        "line":f.span.line-1+line_base,"column":l.source[start..f.span.start].encode_utf16().count()+column_base})
                }).collect();
                let first = args["startFrame"].as_u64().unwrap_or(0) as usize;
                let count = args["levels"].as_u64().unwrap_or(0) as usize;
                let total = frames.len();
                Ok(
                    json!({"totalFrames":total,"stackFrames":frames.into_iter().skip(first).take(if count==0{total}else{count}).collect::<Vec<_>>()}),
                )
            }
            "scopes" if state.stopped => {
                let id = args["frameId"].as_u64().unwrap_or(0) as usize;
                if id == 0 || id > state.frames.len() {
                    return Err("unknown frame".into());
                }
                Ok(
                    json!({"scopes":[{"name":"Locals","presentationHint":"locals","variablesReference":id,"expensive":false}]}),
                )
            }
            "variables" if state.stopped => {
                let id = args["variablesReference"].as_u64().unwrap_or(0) as usize;
                let frame =
                    id.checked_sub(1).and_then(|i| state.frames.get(i)).ok_or("unknown scope")?;
                Ok(
                    json!({"variables":frame.locals.iter().map(|v|json!({"name":v.name,"value":v.value,"type":v.ty,"variablesReference":0})).collect::<Vec<_>>()}),
                )
            }
            "continue" | "next" | "stepIn" | "stepOut" if state.stopped => {
                state.motion = match cmd {
                    "next" => Motion::Step(state.frames.len()),
                    "stepOut" => Motion::Step(state.frames.len().saturating_sub(1)),
                    "stepIn" => Motion::Step(usize::MAX),
                    _ => Motion::Continue,
                };
                state.stopped = false;
                state.frames.clear();
                shared.1.notify_all();
                Ok(json!({"allThreadsContinued":true}))
            }
            "pause" if started && !state.finished => {
                state.motion = Motion::Pause;
                Ok(json!({}))
            }
            "disconnect" | "terminate" => {
                state.cancel = true;
                shared.1.notify_all();
                Ok(json!({}))
            }
            _ => Err(format!("unsupported request or invalid debugger state: {cmd}")),
        })();
        if !(cmd == "configurationDone" && result == Ok(Json::Null)) {
            let success = result.is_ok();
            tx.reply(&msg, result)?;
            if success && cmd == "launch" {
                tx.event("initialized", json!({}))?;
            }
        }
        if cmd == "disconnect" || cmd == "terminate" {
            break;
        }
    }
    let mut state = shared.0.lock().unwrap();
    state.cancel = true;
    shared.1.notify_all();
    Ok(())
}
