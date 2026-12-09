//! Optimizing direct x86-64 Linux ELF64 machine-code compiler for Blyx.
//!
//! Compiles Blyx AST directly to a standalone, zero-libc, ~4.6–7 KiB ELF64
//! executable in ~1–4 ms without invoking `rustc` or an external linker.
//!
//! Optimization & Codegen Passes:
//! - Small non-recursive function inlining & algebraic simplification (`direct_opt`)
//! - Proven-sound Associative Accumulator Tail-Recursion-to-Loop with 1-level unrolling
//! - Shrink-wrapping: fast-path base-case early exits execute before callee-saved pushes
//! - Direct Self Tail-Call Elimination (TCO) in tail expressions & tail returns
//! - System V AMD64 register calling convention (`rdi..r9` + `xmm0..xmm7`)
//! - Callee-saved GPR allocation (`rbx`, `r12..r15`) & zero-frame-overhead loops
//! - Single-branch macro-fused `for` loops & inverted loop-end `break` branches
//! - Power-of-two signed division & remainder strength reduction (4-cycle bit shifts)
//! - Native SSE2 `f64` scalar math & 32-byte aligned `.rodata` constant vectors
//! - Runtime CPUID-dispatched 16-`f64`/iter AVX2+FMA vector kernels (`direct_simd`)
//! - Single-syscall bulk `write(1, ptr, len)` & `std::rt` (`clock_ns`, `sleep_us`, `deadline_wait`)
//! - Full checked `i64` arithmetic overflow, div-by-zero, shift-range (0..=63), and bounds traps

use super::direct_elf_debug::SourceMap;
use super::direct_opt::{self, OptFn};
use super::direct_simd::{self, SimdFixups, SimdRuntimeSyms};
use blyx_ast::{BinOp, Block, BlyxFile, BlyxType, Expr, FnDef, Item, Lit, Pattern, Stmt, UnOp};
use std::collections::{HashMap, HashSet};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

// x86-64 register numbers
pub(crate) const RAX: u8 = 0;
pub(crate) const RCX: u8 = 1;
pub(crate) const RDX: u8 = 2;
pub(crate) const RBX: u8 = 3;
pub(crate) const RSP: u8 = 4;
pub(crate) const RBP: u8 = 5;
pub(crate) const RSI: u8 = 6;
pub(crate) const RDI: u8 = 7;
pub(crate) const R8: u8 = 8;
pub(crate) const R9: u8 = 9;
pub(crate) const R10: u8 = 10;
pub(crate) const R11: u8 = 11;
pub(crate) const R12: u8 = 12;
pub(crate) const R13: u8 = 13;
pub(crate) const R14: u8 = 14;
pub(crate) const R15: u8 = 15;

const ARG_REGS: [u8; 6] = [RDI, RSI, RDX, RCX, R8, R9];
const ALLOC_REGS: [u8; 5] = [RBX, R12, R13, R14, R15];

// Condition codes for x86-64 Jcc (0x0F 0x80 + cc) and SETcc (0x0F 0x90 + cc)
pub(crate) const CC_O: u8 = 0x0; // overflow
pub(crate) const CC_NO: u8 = 0x1; // no overflow
pub(crate) const CC_B: u8 = 0x2; // unsigned < (CF=1)
pub(crate) const CC_AE: u8 = 0x3; // unsigned >= (CF=0)
pub(crate) const CC_E: u8 = 0x4; // == (ZF=1)
pub(crate) const CC_NE: u8 = 0x5; // != (ZF=0)
pub(crate) const CC_BE: u8 = 0x6; // unsigned <= (CF=1 || ZF=1)
pub(crate) const CC_A: u8 = 0x7; // unsigned > (CF=0 && ZF=0)
pub(crate) const CC_NS: u8 = 0x9; // non-negative (SF=0)
pub(crate) const CC_P: u8 = 0xA; // parity / NaN (PF=1)
pub(crate) const CC_NP: u8 = 0xB; // no parity / ordered (PF=0)
pub(crate) const CC_L: u8 = 0xC; // signed <
pub(crate) const CC_GE: u8 = 0xD; // signed >=
pub(crate) const CC_LE: u8 = 0xE; // signed <=
pub(crate) const CC_G: u8 = 0xF; // signed >

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValType {
    Unit,
    I64,
    F64,
    Bool,
    Str,
    VecF64,
    Never,
}

impl ValType {
    fn name(self) -> &'static str {
        match self {
            Self::Unit => "()",
            Self::I64 => "i64",
            Self::F64 => "f64",
            Self::Bool => "bool",
            Self::Str => "str",
            Self::VecF64 => "vector",
            Self::Never => "!",
        }
    }

    fn from_ast(ty: &Option<BlyxType>) -> Result<Self, String> {
        match ty {
            None | Some(BlyxType::Unit) => Ok(ValType::Unit),
            Some(BlyxType::I64) => Ok(ValType::I64),
            Some(BlyxType::F64) => Ok(ValType::F64),
            Some(BlyxType::Bool) => Ok(ValType::Bool),
            Some(BlyxType::Str | BlyxType::String) => Ok(ValType::Str),
            Some(BlyxType::Named(n, _)) if n == "vector" => Ok(ValType::VecF64),
            Some(other) => Err(format!("type {other:?} requires the full native backend")),
        }
    }

    fn require(self, expected: ValType) -> Result<(), String> {
        if self == expected || self == ValType::Never || expected == ValType::Never {
            Ok(())
        } else {
            Err(blyxc::diagnostics::type_mismatch(expected.name(), self.name()))
        }
    }
}

#[derive(Clone, Copy)]
enum Storage {
    Reg(u8),
    Stack(i32), // negative rbp displacement: [rbp + disp]
}

#[derive(Clone)]
struct LocalVar {
    name: String,
    storage: Storage,
    ty: ValType,
    is_mut: bool,
}

#[derive(Clone)]
struct FnSig {
    params: Vec<ValType>,
    ret: ValType,
    code_offset: usize,
}

struct LoopState {
    allow_break_value: bool,
    break_type: Option<ValType>,
    sp_slot: Option<i32>,
    continue_target: Option<usize>,
    continue_patches: Vec<usize>,
    break_patches: Vec<usize>,
}

pub(crate) struct X64Asm {
    pub(crate) code: Vec<u8>,
}

impl X64Asm {
    pub(crate) fn new() -> Self {
        Self { code: Vec::with_capacity(4096) }
    }

    #[inline]
    pub(crate) fn pos(&self) -> usize {
        self.code.len()
    }

    #[inline]
    pub(crate) fn b(&mut self, byte: u8) {
        self.code.push(byte);
    }

    #[inline]
    pub(crate) fn bytes(&mut self, slice: &[u8]) {
        self.code.extend_from_slice(slice);
    }

    #[inline]
    pub(crate) fn u32(&mut self, v: u32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub(crate) fn i32(&mut self, v: i32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub(crate) fn i64(&mut self, v: i64) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub(crate) fn rex(w: bool, reg: u8, rm: u8) -> u8 {
        0x40 | (if w { 8 } else { 0 }) | (((reg >> 3) & 1) << 2) | ((rm >> 3) & 1)
    }

    #[inline]
    pub(crate) fn modrm(m: u8, reg: u8, rm: u8) -> u8 {
        ((m & 3) << 6) | ((reg & 7) << 3) | (rm & 7)
    }

    pub(crate) fn patch_rel32(&mut self, patch_pos: usize, target: usize) {
        let rel = (target as isize - (patch_pos as isize + 4)) as i32;
        self.code[patch_pos..patch_pos + 4].copy_from_slice(&rel.to_le_bytes());
    }

    /// Align hot code targets (function entries & loop headers) to `align` bytes using
    /// Intel canonical multi-byte NOPs (1 decode slot instead of N single-byte NOPs).
    pub(crate) fn align_code(&mut self, align: usize) {
        let rem = self.code.len() % align;
        if rem == 0 {
            return;
        }
        let mut pad = align - rem;
        while pad > 0 {
            let chunk: &[u8] = match pad {
                1 => &[0x90],
                2 => &[0x66, 0x90],
                3 => &[0x0F, 0x1F, 0x00],
                4 => &[0x0F, 0x1F, 0x40, 0x00],
                5 => &[0x0F, 0x1F, 0x44, 0x00, 0x00],
                6 => &[0x66, 0x0F, 0x1F, 0x44, 0x00, 0x00],
                7 => &[0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00],
                8 => &[0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
                _ => &[0x66, 0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
            };
            self.code.extend_from_slice(chunk);
            pad -= chunk.len();
        }
    }

    pub(crate) fn lea_rbp(&mut self, dst: u8, disp: i32) {
        self.b(Self::rex(true, dst, RBP));
        self.b(0x8D);
        self.emit_rbp_modrm(dst, disp);
    }

    pub(crate) fn push_reg(&mut self, r: u8) {
        if r >= 8 {
            self.b(0x41);
        }
        self.b(0x50 + (r & 7));
    }

    pub(crate) fn pop_reg(&mut self, r: u8) {
        if r >= 8 {
            self.b(0x41);
        }
        self.b(0x58 + (r & 7));
    }

    pub(crate) fn mov_rr(&mut self, dst: u8, src: u8) {
        if dst == src {
            return;
        }
        self.b(Self::rex(true, src, dst));
        self.b(0x89);
        self.b(Self::modrm(3, src, dst));
    }

    pub(crate) fn mov_ri(&mut self, dst: u8, imm: i64) {
        if imm == 0 {
            if dst >= 8 {
                self.b(0x45);
            }
            self.b(0x31);
            self.b(Self::modrm(3, dst, dst));
        } else if imm > 0 && imm <= u32::MAX as i64 {
            if dst >= 8 {
                self.b(0x41);
            }
            self.b(0xB8 + (dst & 7));
            self.u32(imm as u32);
        } else if imm >= i32::MIN as i64 && imm < 0 {
            self.b(Self::rex(true, 0, dst));
            self.b(0xC7);
            self.b(Self::modrm(3, 0, dst));
            self.i32(imm as i32);
        } else {
            self.b(Self::rex(true, 0, dst));
            self.b(0xB8 + (dst & 7));
            self.i64(imm);
        }
    }

    pub(crate) fn emit_rbp_modrm(&mut self, reg: u8, disp: i32) {
        if (-128..=127).contains(&disp) {
            self.b(Self::modrm(1, reg, RBP));
            self.b(disp as i8 as u8);
        } else {
            self.b(Self::modrm(2, reg, RBP));
            self.i32(disp);
        }
    }

    pub(crate) fn load_rbp(&mut self, dst: u8, disp: i32) {
        self.b(Self::rex(true, dst, RBP));
        self.b(0x8B);
        self.emit_rbp_modrm(dst, disp);
    }

    pub(crate) fn store_rbp(&mut self, disp: i32, src: u8) {
        self.b(Self::rex(true, src, RBP));
        self.b(0x89);
        self.emit_rbp_modrm(src, disp);
    }

    fn load_storage(&mut self, dst: u8, storage: Storage) {
        match storage {
            Storage::Reg(r) => self.mov_rr(dst, r),
            Storage::Stack(disp) => self.load_rbp(dst, disp),
        }
    }

    fn store_storage(&mut self, storage: Storage, src: u8) {
        match storage {
            Storage::Reg(r) => self.mov_rr(r, src),
            Storage::Stack(disp) => self.store_rbp(disp, src),
        }
    }

    /// `dst op= src` for `0x01=add, 0x09=or, 0x21=and, 0x29=sub, 0x31=xor, 0x39=cmp`
    pub(crate) fn alu_rr(&mut self, opcode: u8, dst: u8, src: u8) {
        self.b(Self::rex(true, src, dst));
        self.b(opcode);
        self.b(Self::modrm(3, src, dst));
    }

    /// `dst op= imm` (fits in i32) for subop: `0=add, 1=or, 4=and, 5=sub, 6=xor, 7=cmp`
    pub(crate) fn alu_ri(&mut self, subop: u8, dst: u8, imm: i32) {
        self.b(Self::rex(true, 0, dst));
        if (-128..=127).contains(&imm) {
            self.b(0x83);
            self.b(Self::modrm(3, subop, dst));
            self.b(imm as i8 as u8);
        } else {
            self.b(0x81);
            self.b(Self::modrm(3, subop, dst));
            self.i32(imm);
        }
    }

    /// `dst op= [rbp + disp]` for load-op opcodes: `0x03=add, 0x0B=or, 0x23=and, 0x2B=sub, 0x33=xor, 0x3B=cmp`
    pub(crate) fn alu_rm_rbp(&mut self, opcode: u8, dst: u8, disp: i32) {
        self.b(Self::rex(true, dst, RBP));
        self.b(opcode);
        self.emit_rbp_modrm(dst, disp);
    }

    pub(crate) fn imul_rr(&mut self, dst: u8, src: u8) {
        self.b(Self::rex(true, dst, src));
        self.b(0x0F);
        self.b(0xAF);
        self.b(Self::modrm(3, dst, src));
    }

    pub(crate) fn imul_rri(&mut self, dst: u8, src: u8, imm: i32) {
        self.b(Self::rex(true, dst, src));
        if (-128..=127).contains(&imm) {
            self.b(0x6B);
            self.b(Self::modrm(3, dst, src));
            self.b(imm as i8 as u8);
        } else {
            self.b(0x69);
            self.b(Self::modrm(3, dst, src));
            self.i32(imm);
        }
    }

    /// `subop`: `4=shl, 5=shr (logical), 7=sar (arithmetic)`
    pub(crate) fn shift_ri(&mut self, subop: u8, dst: u8, count: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xC1);
        self.b(Self::modrm(3, subop, dst));
        self.b(count);
    }

    pub(crate) fn shift_cl(&mut self, subop: u8, dst: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xD3);
        self.b(Self::modrm(3, subop, dst));
    }

    pub(crate) fn dec_r(&mut self, dst: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xFF);
        self.b(Self::modrm(3, 1, dst));
    }

    pub(crate) fn neg_r(&mut self, dst: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xF7);
        self.b(Self::modrm(3, 3, dst));
    }

    pub(crate) fn test_rr(&mut self, a: u8, b: u8) {
        self.b(Self::rex(true, b, a));
        self.b(0x85);
        self.b(Self::modrm(3, b, a));
    }

    pub(crate) fn setcc_al(&mut self, cc: u8) {
        self.b(0x0F);
        self.b(0x90 + cc);
        self.b(0xC0);
        // movzx rax, al
        self.bytes(&[0x48, 0x0F, 0xB6, 0xC0]);
    }

    pub(crate) fn jmp_placeholder(&mut self) -> usize {
        self.b(0xE9);
        let p = self.pos();
        self.u32(0);
        p
    }

    pub(crate) fn jcc_placeholder(&mut self, cc: u8) -> usize {
        self.b(0x0F);
        self.b(0x80 + cc);
        let p = self.pos();
        self.u32(0);
        p
    }

    pub(crate) fn call_placeholder(&mut self) -> usize {
        self.b(0xE8);
        let p = self.pos();
        self.u32(0);
        p
    }

    pub(crate) fn jmp_to(&mut self, target: usize) {
        let p = self.jmp_placeholder();
        self.patch_rel32(p, target);
    }

    pub(crate) fn jcc_to(&mut self, cc: u8, target: usize) {
        let p = self.jcc_placeholder(cc);
        self.patch_rel32(p, target);
    }

    pub(crate) fn call_to(&mut self, target: usize) {
        let p = self.call_placeholder();
        self.patch_rel32(p, target);
    }

    pub(crate) fn lea_rip_placeholder(&mut self, dst: u8) -> usize {
        self.b(Self::rex(true, dst, 0));
        self.b(0x8D);
        self.b(Self::modrm(0, dst, 5));
        let p = self.pos();
        self.u32(0);
        p
    }
}

struct RuntimeSyms {
    trap: usize,
    write_all: usize,
    print_int: usize,
    print_str: usize,
    print_bool: usize,
    str_eq: usize,
    clock_ns: usize,
    sleep_us: usize,
    deadline_wait: usize,
    simd: SimdRuntimeSyms,
}

struct DirectCompiler {
    asm: X64Asm,
    rt: RuntimeSyms,
    fns: HashMap<String, FnSig>,
    consts: blyxc::vm::ConstNames,
    call_fixups: Vec<(usize, String)>,
    rodata_blobs: Vec<(usize, Vec<u8>)>, // (align, data)
    rodata_fixups: Vec<(usize, usize)>,  // (rip_disp_pos, blob_idx)
    simd_fixups: SimdFixups,
    sign_mask_blob: Option<usize>,
    debug: Option<SourceMap>,
    uses_rt: bool,
    uses_float_vec: bool,
}

struct FnState {
    fn_name: String,
    ret_type: ValType,
    scopes: Vec<Vec<LocalVar>>,
    param_storages: Vec<(Storage, ValType)>,
    tail_entry: Option<usize>,
    frame_reset_disp: Option<i32>,
    next_reg: usize,
    max_regs: usize,
    reg_save_slots: usize,
    available_regs: usize,
    next_stack_slot: usize,
    max_stack_slots: usize,
    loops: Vec<LoopState>,
    epilogue_patches: Vec<usize>,
    has_tail_return: bool,
}

impl FnState {
    fn new(fn_name: String, ret_type: ValType, reg_save_slots: usize, uses_rt: bool) -> Self {
        Self {
            fn_name,
            ret_type,
            scopes: vec![Vec::new()],
            param_storages: Vec::new(),
            tail_entry: None,
            frame_reset_disp: None,
            next_reg: 0,
            max_regs: 0,
            reg_save_slots,
            available_regs: ALLOC_REGS.len() - usize::from(uses_rt),
            next_stack_slot: 0,
            max_stack_slots: 0,
            loops: Vec::new(),
            epilogue_patches: Vec::new(),
            has_tail_return: false,
        }
    }

    fn alloc_storage_for(&mut self, ty: ValType) -> Storage {
        if ty == ValType::F64 {
            return Storage::Stack(self.alloc_stack_slot());
        }
        if self.next_reg < self.available_regs {
            let r = ALLOC_REGS[self.next_reg];
            self.next_reg += 1;
            if self.next_reg > self.max_regs {
                self.max_regs = self.next_reg;
            }
            Storage::Reg(r)
        } else {
            Storage::Stack(self.alloc_stack_slot())
        }
    }

    fn alloc_stack_slot(&mut self) -> i32 {
        self.next_stack_slot += 1;
        if self.next_stack_slot > self.max_stack_slots {
            self.max_stack_slots = self.next_stack_slot;
        }
        -(8 * (self.reg_save_slots + self.next_stack_slot) as i32)
    }

    fn define(&mut self, name: String, storage: Storage, ty: ValType, is_mut: bool) {
        self.scopes.last_mut().expect("scope exists").push(LocalVar { name, storage, ty, is_mut });
    }

    fn lookup(&self, name: &str) -> Option<&LocalVar> {
        for scope in self.scopes.iter().rev() {
            for var in scope.iter().rev() {
                if var.name == name {
                    return Some(var);
                }
            }
        }
        None
    }

    fn require_local(&self, name: &str) -> Result<&LocalVar, String> {
        self.lookup(name).ok_or_else(|| {
            blyxc::diagnostics::unknown_name(
                "variable",
                name,
                self.scopes.iter().flatten().map(|v| v.name.as_str()),
            )
        })
    }
}

#[derive(Clone, Copy)]
enum Const {
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl DirectCompiler {
    fn new(uses_rt: bool, uses_float_vec: bool, consts: blyxc::vm::ConstNames) -> Self {
        Self {
            asm: X64Asm::new(),
            rt: RuntimeSyms {
                trap: 0,
                write_all: 0,
                print_int: 0,
                print_str: 0,
                print_bool: 0,
                str_eq: 0,
                clock_ns: 0,
                sleep_us: 0,
                deadline_wait: 0,
                simd: SimdRuntimeSyms::default(),
            },
            fns: HashMap::new(),
            consts,
            call_fixups: Vec::new(),
            rodata_blobs: Vec::new(),
            rodata_fixups: Vec::new(),
            simd_fixups: SimdFixups::new(),
            sign_mask_blob: None,
            debug: None,
            uses_rt,
            uses_float_vec,
        }
    }

    fn intern_string_obj(&mut self, s: &str) -> usize {
        let mut blob = Vec::with_capacity(8 + s.len());
        blob.extend_from_slice(&(s.len() as u64).to_le_bytes());
        blob.extend_from_slice(s.as_bytes());
        let idx = self.rodata_blobs.len();
        self.rodata_blobs.push((8, blob));
        idx
    }

    fn intern_f64(&mut self, v: f64) -> usize {
        let idx = self.rodata_blobs.len();
        self.rodata_blobs.push((8, v.to_le_bytes().to_vec()));
        idx
    }

    fn intern_const_vec_f64(&mut self, vals: &[f64]) -> usize {
        // 32-byte header: [len: u64, 0, 0, 0] followed by 32-byte AVX2-aligned f64 payload
        let mut blob = Vec::with_capacity(32 + vals.len() * 8);
        blob.extend_from_slice(&(vals.len() as u64).to_le_bytes());
        blob.extend_from_slice(&[0u8; 24]);
        for &v in vals {
            blob.extend_from_slice(&v.to_le_bytes());
        }
        let idx = self.rodata_blobs.len();
        self.rodata_blobs.push((32, blob));
        idx
    }

    fn sign_mask_id(&mut self) -> usize {
        if let Some(id) = self.sign_mask_blob {
            return id;
        }
        let mut blob = Vec::with_capacity(16);
        blob.extend_from_slice(&0x8000_0000_0000_0000u64.to_le_bytes());
        blob.extend_from_slice(&0u64.to_le_bytes());
        let idx = self.rodata_blobs.len();
        self.rodata_blobs.push((16, blob));
        self.sign_mask_blob = Some(idx);
        idx
    }

    fn emit_runtime(&mut self) {
        // Entry trampoline: optional R15 epoch init & CPUID detect -> call main -> exit(0)
        if self.uses_rt {
            // R15 holds the first monotonic clock reading across Blyx calls.
            self.asm.mov_ri(R15, 0);
        }
        let detect_patch =
            if self.uses_float_vec { Some(self.asm.call_placeholder()) } else { None };
        let main_call = self.asm.call_placeholder();
        self.call_fixups.push((main_call, "main".to_string()));
        // exit(0)
        self.asm.mov_ri(RDI, 0);
        self.asm.mov_ri(RAX, 60);
        self.asm.bytes(&[0x0F, 0x05]);

        // trap: exit(4)
        self.rt.trap = self.asm.pos();
        self.asm.mov_ri(RDI, 4);
        self.asm.mov_ri(RAX, 60);
        self.asm.bytes(&[0x0F, 0x05, 0x0F, 0x0B]);

        // write_all(rsi = buf, rdx = len): handles EINTR and short writes in a tight loop.
        self.rt.write_all = self.asm.pos();
        self.asm.test_rr(RDX, RDX);
        let done = self.asm.jcc_placeholder(CC_E);
        let loop_top = self.asm.pos();
        self.asm.mov_ri(RDI, 1);
        self.asm.mov_ri(RAX, 1);
        self.asm.bytes(&[0x0F, 0x05]);
        self.asm.alu_ri(7, RAX, -4);
        self.asm.jcc_to(CC_E, loop_top);
        self.asm.test_rr(RAX, RAX);
        self.asm.jcc_to(CC_LE, self.rt.trap);
        self.asm.alu_rr(0x01, RSI, RAX);
        self.asm.alu_rr(0x29, RDX, RAX);
        self.asm.jcc_to(CC_NE, loop_top);
        let end_write = self.asm.pos();
        self.asm.patch_rel32(done, end_write);
        self.asm.b(0xC3);

        // print_int(rdi = value, rsi = newline_flag): single-syscall formatted write
        self.rt.print_int = self.asm.pos();
        self.asm.alu_ri(5, RSP, 32);
        self.asm.bytes(&[0x4C, 0x8D, 0x44, 0x24, 32]); // lea r8, [rsp + 32]
        self.asm.mov_rr(R9, R8);
        self.asm.test_rr(RSI, RSI);
        let no_nl = self.asm.jcc_placeholder(CC_E);
        self.asm.dec_r(R9);
        self.asm.bytes(&[0x41, 0xC6, 0x01, 0x0A]);
        let after_nl = self.asm.pos();
        self.asm.patch_rel32(no_nl, after_nl);
        self.asm.mov_rr(R10, RDI);
        self.asm.mov_rr(RAX, RDI);
        self.asm.test_rr(RAX, RAX);
        let non_neg = self.asm.jcc_placeholder(CC_NS);
        self.asm.neg_r(RAX);
        let pos_lbl = self.asm.pos();
        self.asm.patch_rel32(non_neg, pos_lbl);
        self.asm.mov_ri(RCX, 10);
        let digit_loop = self.asm.pos();
        self.asm.bytes(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]);
        self.asm.bytes(&[0x80, 0xC2, 0x30]);
        self.asm.dec_r(R9);
        self.asm.bytes(&[0x41, 0x88, 0x11]);
        self.asm.test_rr(RAX, RAX);
        self.asm.jcc_to(CC_NE, digit_loop);
        self.asm.test_rr(R10, R10);
        let no_minus = self.asm.jcc_placeholder(CC_NS);
        self.asm.dec_r(R9);
        self.asm.bytes(&[0x41, 0xC6, 0x01, 0x2D]);
        let emit_int = self.asm.pos();
        self.asm.patch_rel32(no_minus, emit_int);
        self.asm.mov_rr(RSI, R9);
        self.asm.mov_rr(RDX, R8);
        self.asm.alu_rr(0x29, RDX, R9);
        self.asm.call_to(self.rt.write_all);
        self.asm.alu_ri(0, RSP, 32);
        self.asm.b(0xC3);

        // print_str(rdi = str_obj_ptr, rsi = newline_flag)
        self.rt.print_str = self.asm.pos();
        self.asm.push_reg(RSI);
        self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
        self.asm.call_to(self.rt.write_all);
        self.asm.pop_reg(RAX);
        self.asm.test_rr(RAX, RAX);
        let str_no_nl = self.asm.jcc_placeholder(CC_E);
        self.asm.bytes(&[0x6A, 0x0A]);
        self.asm.mov_rr(RSI, RSP);
        self.asm.mov_ri(RDX, 1);
        self.asm.call_to(self.rt.write_all);
        self.asm.alu_ri(0, RSP, 8);
        let str_done = self.asm.pos();
        self.asm.patch_rel32(str_no_nl, str_done);
        self.asm.b(0xC3);

        // print_bool(rdi = bool, rsi = newline_flag)
        let true_nl = self.intern_string_obj("true\n");
        let true_raw = self.intern_string_obj("true");
        let false_nl = self.intern_string_obj("false\n");
        let false_raw = self.intern_string_obj("false");
        self.rt.print_bool = self.asm.pos();
        self.asm.test_rr(RDI, RDI);
        let is_false = self.asm.jcc_placeholder(CC_E);
        self.asm.test_rr(RSI, RSI);
        let is_true_raw = self.asm.jcc_placeholder(CC_E);
        let p = self.asm.lea_rip_placeholder(RDI);
        self.rodata_fixups.push((p, true_nl));
        let j1 = self.asm.jmp_placeholder();
        let l_tr = self.asm.pos();
        self.asm.patch_rel32(is_true_raw, l_tr);
        let p = self.asm.lea_rip_placeholder(RDI);
        self.rodata_fixups.push((p, true_raw));
        let j2 = self.asm.jmp_placeholder();
        let l_f = self.asm.pos();
        self.asm.patch_rel32(is_false, l_f);
        self.asm.test_rr(RSI, RSI);
        let is_false_raw = self.asm.jcc_placeholder(CC_E);
        let p = self.asm.lea_rip_placeholder(RDI);
        self.rodata_fixups.push((p, false_nl));
        let j3 = self.asm.jmp_placeholder();
        let l_fr = self.asm.pos();
        self.asm.patch_rel32(is_false_raw, l_fr);
        let p = self.asm.lea_rip_placeholder(RDI);
        self.rodata_fixups.push((p, false_raw));
        let emit_b = self.asm.pos();
        self.asm.patch_rel32(j1, emit_b);
        self.asm.patch_rel32(j2, emit_b);
        self.asm.patch_rel32(j3, emit_b);
        self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
        self.asm.jmp_to(self.rt.write_all);

        // str_eq(rdi = a, rsi = b) -> rax (0 or 1)
        self.rt.str_eq = self.asm.pos();
        self.asm.bytes(&[0x48, 0x8B, 0x0F, 0x48, 0x3B, 0x0E]);
        let unequal = self.asm.jcc_placeholder(CC_NE);
        self.asm.bytes(&[0x48, 0x8D, 0x7F, 0x08, 0x48, 0x8D, 0x76, 0x08, 0xFC, 0xF3, 0xA6]);
        self.asm.setcc_al(CC_E);
        self.asm.b(0xC3);
        let uneq_pos = self.asm.pos();
        self.asm.patch_rel32(unequal, uneq_pos);
        self.asm.mov_ri(RAX, 0);
        self.asm.b(0xC3);

        if self.uses_rt {
            self.emit_timers();
        }

        // Optional bare-metal SSE2 f64 + AVX2/FMA SIMD vector runtime
        self.rt.simd = direct_simd::emit_simd_runtime(
            &mut self.asm,
            self.rt.trap,
            self.rt.write_all,
            &mut self.simd_fixups,
            self.uses_float_vec,
        );
        if let Some(p) = detect_patch {
            self.asm.patch_rel32(p, self.rt.simd.detect_cpu);
        }
    }

    fn emit_timers(&mut self) {
        // Linux x86-64 clock_gettime(CLOCK_MONOTONIC, &timespec) anchored to first reading in R15.
        self.rt.clock_ns = self.asm.pos();
        self.asm.alu_ri(5, RSP, 16);
        self.asm.mov_ri(RDI, 1);
        self.asm.mov_rr(RSI, RSP);
        self.asm.mov_ri(RAX, 228);
        self.asm.bytes(&[0x0F, 0x05]);
        self.asm.test_rr(RAX, RAX);
        self.asm.jcc_to(CC_NE, self.rt.trap);
        self.asm.bytes(&[0x48, 0x8B, 0x04, 0x24]);
        self.asm.imul_rri(RAX, RAX, 1_000_000_000);
        self.asm.bytes(&[0x48, 0x03, 0x44, 0x24, 0x08]);
        self.asm.alu_ri(0, RSP, 16);
        self.asm.test_rr(R15, R15);
        let has_origin = self.asm.jcc_placeholder(CC_NE);
        self.asm.mov_rr(R15, RAX);
        self.asm.patch_rel32(has_origin, self.asm.pos());
        self.asm.alu_rr(0x29, RAX, R15);
        self.asm.b(0xC3);

        // RAX seconds and RDX nanoseconds form a Linux timespec; EINTR retries remaining time.
        let nanosleep = self.asm.pos();
        self.asm.push_reg(RDX);
        self.asm.push_reg(RAX);
        let retry = self.asm.pos();
        self.asm.mov_rr(RDI, RSP);
        self.asm.mov_rr(RSI, RSP);
        self.asm.mov_ri(RAX, 35);
        self.asm.bytes(&[0x0F, 0x05]);
        self.asm.alu_ri(7, RAX, -4);
        self.asm.jcc_to(CC_E, retry);
        self.asm.test_rr(RAX, RAX);
        self.asm.jcc_to(CC_NE, self.rt.trap);
        self.asm.alu_ri(0, RSP, 16);
        self.asm.b(0xC3);

        self.rt.sleep_us = self.asm.pos();
        self.asm.test_rr(RDI, RDI);
        self.asm.jcc_to(CC_L, self.rt.trap);
        let no_wait = self.asm.jcc_placeholder(CC_E);
        self.asm.mov_rr(RAX, RDI);
        self.asm.mov_ri(RDX, 0);
        self.asm.mov_ri(RCX, 1_000_000);
        self.asm.bytes(&[0x48, 0xF7, 0xF1]);
        self.asm.imul_rri(RDX, RDX, 1000);
        self.asm.jmp_to(nanosleep);
        self.asm.patch_rel32(no_wait, self.asm.pos());
        self.asm.b(0xC3);

        self.rt.deadline_wait = self.asm.pos();
        self.asm.push_reg(RDI);
        self.asm.call_to(self.rt.clock_ns);
        self.asm.pop_reg(RDI);
        self.asm.alu_rr(0x29, RDI, RAX); // signed slack = target - now
        let representable = self.asm.jcc_placeholder(CC_NO);
        self.asm.mov_ri(RDI, i64::MIN);
        self.asm.patch_rel32(representable, self.asm.pos());
        self.asm.mov_rr(RAX, RDI);
        self.asm.test_rr(RAX, RAX);
        let expired = self.asm.jcc_placeholder(CC_LE);
        self.asm.push_reg(RAX);
        self.asm.mov_ri(RDX, 0);
        self.asm.mov_ri(RCX, 1_000_000_000);
        self.asm.bytes(&[0x48, 0xF7, 0xF1]);
        self.asm.call_to(nanosleep);
        self.asm.pop_reg(RAX);
        self.asm.patch_rel32(expired, self.asm.pos());
        self.asm.b(0xC3);
    }

    fn eval_const(expr: &Expr) -> Option<Const> {
        match expr {
            Expr::Literal(Lit::Int(v), _) => i64::try_from(*v).ok().map(Const::Int),
            Expr::Literal(Lit::Float(v), _) => Some(Const::Float(*v)),
            Expr::Literal(Lit::Bool(b), _) => Some(Const::Bool(*b)),
            Expr::Neg(inner, _) => match inner.as_ref() {
                Expr::Literal(Lit::Int(v), _) if *v == (1u64 << 63) => Some(Const::Int(i64::MIN)),
                _ => match Self::eval_const(inner)? {
                    Const::Int(n) => n.checked_neg().map(Const::Int),
                    Const::Float(x) => Some(Const::Float(-x)),
                    _ => None,
                },
            },
            Expr::Unary(UnOp::Not, inner, _) => match Self::eval_const(inner)? {
                Const::Bool(b) => Some(Const::Bool(!b)),
                _ => None,
            },
            Expr::Unary(UnOp::Neg, inner, _) => match Self::eval_const(inner)? {
                Const::Int(n) => n.checked_neg().map(Const::Int),
                Const::Float(x) => Some(Const::Float(-x)),
                _ => None,
            },
            Expr::Binary(op, l, r, _) => {
                let lv = Self::eval_const(l)?;
                let rv = Self::eval_const(r)?;
                match (lv, rv) {
                    (Const::Int(a), Const::Int(b)) => match op {
                        BinOp::Add => a.checked_add(b).map(Const::Int),
                        BinOp::Sub => a.checked_sub(b).map(Const::Int),
                        BinOp::Mul => a.checked_mul(b).map(Const::Int),
                        BinOp::Div => a.checked_div(b).map(Const::Int),
                        BinOp::Rem => a.checked_rem(b).map(Const::Int),
                        BinOp::BitAnd => Some(Const::Int(a & b)),
                        BinOp::BitOr => Some(Const::Int(a | b)),
                        BinOp::BitXor => Some(Const::Int(a ^ b)),
                        BinOp::Shl if (0..64).contains(&b) => Some(Const::Int(a << b)),
                        BinOp::Shr if (0..64).contains(&b) => Some(Const::Int(a >> b)),
                        BinOp::Eq => Some(Const::Bool(a == b)),
                        BinOp::Ne => Some(Const::Bool(a != b)),
                        BinOp::Lt => Some(Const::Bool(a < b)),
                        BinOp::Le => Some(Const::Bool(a <= b)),
                        BinOp::Gt => Some(Const::Bool(a > b)),
                        BinOp::Ge => Some(Const::Bool(a >= b)),
                        _ => None,
                    },
                    (Const::Float(a), Const::Float(b)) => match op {
                        BinOp::Add => Some(Const::Float(a + b)),
                        BinOp::Sub => Some(Const::Float(a - b)),
                        BinOp::Mul => Some(Const::Float(a * b)),
                        BinOp::Div => Some(Const::Float(a / b)),
                        BinOp::Eq => Some(Const::Bool(a == b)),
                        BinOp::Ne => Some(Const::Bool(a != b)),
                        BinOp::Lt => Some(Const::Bool(a < b)),
                        BinOp::Le => Some(Const::Bool(a <= b)),
                        BinOp::Gt => Some(Const::Bool(a > b)),
                        BinOp::Ge => Some(Const::Bool(a >= b)),
                        _ => None,
                    },
                    (Const::Bool(a), Const::Bool(b)) => match op {
                        BinOp::And => Some(Const::Bool(a && b)),
                        BinOp::Or => Some(Const::Bool(a || b)),
                        BinOp::Eq => Some(Const::Bool(a == b)),
                        BinOp::Ne => Some(Const::Bool(a != b)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn emit_load_f64_const(&mut self, xmm: u8, v: f64) {
        if v.to_bits() == 0 {
            self.asm.xorpd_rr(xmm, xmm);
        } else {
            let id = self.intern_f64(v);
            let p = self.asm.movsd_rip_placeholder(xmm);
            self.rodata_fixups.push((p, id));
        }
    }

    fn store_var(&mut self, storage: Storage, ty: ValType) {
        if ty == ValType::F64 {
            match storage {
                Storage::Stack(disp) => self.asm.movsd_store_rbp(disp, 0),
                Storage::Reg(_) => unreachable!("f64 always uses stack storage"),
            }
        } else {
            self.asm.store_storage(storage, RAX);
        }
    }

    fn load_var(&mut self, storage: Storage, ty: ValType) {
        if ty == ValType::F64 {
            match storage {
                Storage::Stack(disp) => self.asm.movsd_load_rbp(0, disp),
                Storage::Reg(_) => unreachable!("f64 always uses stack storage"),
            }
        } else {
            self.asm.load_storage(RAX, storage);
        }
    }

    fn compile_block(
        &mut self,
        block: &Block,
        st: &mut FnState,
        in_tail: bool,
    ) -> Result<ValType, String> {
        let saved_reg = st.next_reg;
        let saved_slot = st.next_stack_slot;
        st.scopes.push(Vec::new());
        let mut last_ty = ValType::Unit;
        let mut falls = true;
        let last_idx = block.stmts.len().saturating_sub(1);
        for (i, stmt) in block.stmts.iter().enumerate() {
            let keep = i == last_idx;
            let ty = self.compile_stmt(stmt, st, keep, in_tail && keep)?;
            if ty == ValType::Never {
                falls = false;
            }
            last_ty = ty;
        }
        st.scopes.pop();
        st.next_reg = saved_reg;
        st.next_stack_slot = saved_slot;
        if !falls { Ok(ValType::Never) } else { Ok(last_ty) }
    }

    fn compile_stmt(
        &mut self,
        stmt: &Stmt,
        st: &mut FnState,
        keep: bool,
        in_tail: bool,
    ) -> Result<ValType, String> {
        if self.debug.is_none() {
            return self.compile_stmt_inner(stmt, st, keep, in_tail);
        }
        let pc = self.asm.pos();
        let ty = self.compile_stmt_inner(stmt, st, keep, in_tail)?;
        if self.asm.pos() > pc {
            if let Some(debug) = &mut self.debug {
                if let Some(span) = blyxc::debug_location::statement_span(stmt) {
                    // Inner statements are recorded first when their first instruction coincides.
                    debug.row(pc, span.line);
                }
            }
        }
        Ok(ty)
    }

    fn compile_stmt_inner(
        &mut self,
        stmt: &Stmt,
        st: &mut FnState,
        keep: bool,
        in_tail: bool,
    ) -> Result<ValType, String> {
        match stmt {
            Stmt::Let { name, is_mut, ty, value, .. } => {
                let Some(expr) = value else {
                    return Err("direct build requires initialized let bindings".into());
                };
                if matches!(ty, None | Some(BlyxType::I64)) && st.next_reg < st.available_regs {
                    let target_reg = ALLOC_REGS[st.next_reg];
                    if self.try_compile_i64_into_reg(expr, target_reg, st)? {
                        let storage = st.alloc_storage_for(ValType::I64);
                        debug_assert!(matches!(storage, Storage::Reg(r) if r == target_reg));
                        st.define(name.clone(), storage, ValType::I64, *is_mut);
                        return Ok(ValType::Unit);
                    }
                }
                let val_ty = self.compile_expr(expr, st, false)?;
                if let Some(ann) = ty {
                    let ann_ty = ValType::from_ast(&Some(ann.clone()))?;
                    val_ty.require(ann_ty)?;
                }
                let storage = st.alloc_storage_for(val_ty);
                self.store_var(storage, val_ty);
                st.define(name.clone(), storage, val_ty, *is_mut);
                Ok(ValType::Unit)
            }
            Stmt::Expr(expr) => {
                let ty = self.compile_expr(expr, st, in_tail)?;
                if keep {
                    Ok(ty)
                } else {
                    Ok(if ty == ValType::Never { ValType::Never } else { ValType::Unit })
                }
            }
            Stmt::Semi(expr) => {
                let ty = self.compile_expr(expr, st, false)?;
                Ok(if ty == ValType::Never { ValType::Never } else { ValType::Unit })
            }
            Stmt::Return(opt, _) => {
                // Direct self tail-call inside `return self(args);`!
                if let Some(e) = opt {
                    if self.try_compile_self_tail_call(e, st, true)? {
                        st.has_tail_return = true;
                        return Ok(ValType::Never);
                    }
                }
                let ty = match opt {
                    Some(e) => self.compile_expr(e, st, false)?,
                    None => ValType::Unit,
                };
                ty.require(st.ret_type)?;
                let j = self.asm.jmp_placeholder();
                st.epilogue_patches.push(j);
                Ok(ValType::Never)
            }
            Stmt::Break(opt, _) => {
                let (allow_val, sp_slot) = match st.loops.last() {
                    Some(l) => (l.allow_break_value, l.sp_slot),
                    None => return Err("break outside loop".into()),
                };
                if opt.is_some() && !allow_val {
                    return Err("break with a value is only supported in loop".into());
                }
                let ty = match opt {
                    Some(e) => self.compile_expr(e, st, false)?,
                    None => ValType::Unit,
                };
                let l = st.loops.last_mut().unwrap();
                if let Some(prev) = l.break_type {
                    ty.require(prev)?;
                } else {
                    l.break_type = Some(ty);
                }
                if let Some(slot) = sp_slot {
                    self.asm.load_rbp(RSP, slot);
                }
                let j = self.asm.jmp_placeholder();
                l.break_patches.push(j);
                Ok(ValType::Never)
            }
            Stmt::Continue(_) => {
                let (target, sp_slot) = match st.loops.last() {
                    Some(l) => (l.continue_target, l.sp_slot),
                    None => return Err("continue outside loop".into()),
                };
                if let Some(slot) = sp_slot {
                    self.asm.load_rbp(RSP, slot);
                }
                if let Some(t) = target {
                    self.asm.jmp_to(t);
                } else {
                    let j = self.asm.jmp_placeholder();
                    st.loops.last_mut().unwrap().continue_patches.push(j);
                }
                Ok(ValType::Never)
            }
            Stmt::Item(_) => Err("nested items are outside the direct subset".into()),
        }
    }

    /// Direct Self Tail-Call Elimination (TCO): evaluates arguments, updates parameter
    /// storages in-place, restores RSP if invoked from a nested `return`, and jumps to `tail_entry`.
    fn try_compile_self_tail_call(
        &mut self,
        expr: &Expr,
        st: &mut FnState,
        from_return: bool,
    ) -> Result<bool, String> {
        let Some(tail_entry) = st.tail_entry else {
            return Ok(false);
        };
        let Expr::Call(callee, args, _) = expr else {
            return Ok(false);
        };
        let Expr::Ident(name, _) = callee.as_ref() else {
            return Ok(false);
        };
        if name != &st.fn_name || args.len() != st.param_storages.len() {
            return Ok(false);
        }
        let params = st.param_storages.clone();
        if args.len() == 1 {
            let (storage, expected) = params[0];
            if expected == ValType::I64 {
                if let Storage::Reg(dst_r) = storage {
                    if self.try_compile_i64_into_reg(&args[0], dst_r, st)? {
                        if from_return {
                            if let Some(disp) = st.frame_reset_disp {
                                if disp == 0 {
                                    self.asm.mov_rr(RSP, RBP);
                                } else {
                                    self.asm.lea_rbp(RSP, disp);
                                }
                            }
                        }
                        self.asm.jmp_to(tail_entry);
                        return Ok(true);
                    }
                }
            }
            let at = self.compile_expr(&args[0], st, false)?;
            at.require(expected)?;
            self.store_var(storage, expected);
        } else if args.len() == 2
            && params[0].1 != ValType::F64
            && params[1].1 != ValType::F64
            && matches!(&args[0], Expr::Ident(..) | Expr::Literal(..))
        {
            // Zero-stack-traffic 2-arg register swap/update (e.g. `gcd(b, a % b)`):
            // 1. Evaluate arg1 into RAX while all current params are untouched.
            // 2. Load arg0 straight into param0 (never clobbers RAX or param1).
            // 3. Store RAX into param1.
            let t1 = self.compile_expr(&args[1], st, false)?;
            t1.require(params[1].1)?;
            match &args[0] {
                Expr::Ident(n0, _) => {
                    let v0 = st.require_local(n0)?.clone();
                    v0.ty.require(params[0].1)?;
                    match (params[0].0, v0.storage) {
                        (Storage::Reg(dst), Storage::Reg(src)) => self.asm.mov_rr(dst, src),
                        (Storage::Reg(dst), Storage::Stack(disp)) => self.asm.load_rbp(dst, disp),
                        (Storage::Stack(dst_d), Storage::Reg(src)) => {
                            self.asm.store_rbp(dst_d, src)
                        }
                        (Storage::Stack(dst_d), Storage::Stack(src_d)) => {
                            self.asm.load_rbp(RCX, src_d);
                            self.asm.store_rbp(dst_d, RCX);
                        }
                    }
                }
                _ => {
                    let Some(Const::Int(n)) = Self::eval_const(&args[0]) else {
                        unreachable!();
                    };
                    params[0].1.require(ValType::I64)?;
                    match params[0].0 {
                        Storage::Reg(dst) => self.asm.mov_ri(dst, n),
                        Storage::Stack(dst_d) => {
                            self.asm.mov_ri(RCX, n);
                            self.asm.store_rbp(dst_d, RCX);
                        }
                    }
                }
            }
            self.asm.store_storage(params[1].0, RAX);
        } else if !args.is_empty() {
            for (arg, &(_, expected)) in args.iter().zip(&params) {
                let at = self.compile_expr(arg, st, false)?;
                at.require(expected)?;
                if expected == ValType::F64 {
                    self.asm.push_xmm(0);
                } else {
                    self.asm.push_reg(RAX);
                }
            }
            for &(storage, expected) in params.iter().rev() {
                if expected == ValType::F64 {
                    self.asm.pop_xmm(0);
                } else {
                    self.asm.pop_reg(RAX);
                }
                self.store_var(storage, expected);
            }
        }
        if from_return {
            if let Some(disp) = st.frame_reset_disp {
                if disp == 0 {
                    self.asm.mov_rr(RSP, RBP);
                } else {
                    self.asm.lea_rbp(RSP, disp);
                }
            }
        }
        self.asm.jmp_to(tail_entry);
        Ok(true)
    }

    /// Emit a conditional jump to a placeholder if `cond` is FALSE, fusing `cmp + jcc` / `ucomisd + jcc`!
    fn compile_jump_if_false(&mut self, cond: &Expr, st: &mut FnState) -> Result<usize, String> {
        if let Expr::Binary(op, left, right, _) = cond {
            if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
                let false_cc = match op {
                    BinOp::Eq => CC_NE,
                    BinOp::Ne => CC_E,
                    BinOp::Lt => CC_GE,
                    BinOp::Le => CC_G,
                    BinOp::Gt => CC_LE,
                    BinOp::Ge => CC_L,
                    _ => unreachable!(),
                };
                // Ultra-fast zero-move path: `reg_var cmp imm` / `test reg_var, reg_var` / `reg_var cmp reg_var`!
                if let Expr::Ident(lname, _) = left.as_ref() {
                    if let Some(lvar) = st.lookup(lname).cloned() {
                        if let Storage::Reg(lr) = lvar.storage {
                            if lvar.ty == ValType::I64 {
                                if let Some(Const::Int(imm)) = Self::eval_const(right) {
                                    if let Ok(imm32) = i32::try_from(imm) {
                                        if imm32 == 0 && matches!(op, BinOp::Eq | BinOp::Ne) {
                                            self.asm.test_rr(lr, lr);
                                        } else {
                                            self.asm.alu_ri(7, lr, imm32);
                                        }
                                        return Ok(self.asm.jcc_placeholder(false_cc));
                                    }
                                }
                                if let Expr::Ident(rname, _) = right.as_ref() {
                                    if let Some(rvar) = st.lookup(rname).cloned() {
                                        rvar.ty.require(ValType::I64)?;
                                        match rvar.storage {
                                            Storage::Reg(rr) => self.asm.alu_rr(0x39, lr, rr),
                                            Storage::Stack(disp) => {
                                                self.asm.alu_rm_rbp(0x3B, lr, disp)
                                            }
                                        }
                                        return Ok(self.asm.jcc_placeholder(false_cc));
                                    }
                                }
                            }
                        }
                    }
                }
                let lhs_ty = self.compile_expr(left, st, false)?;
                if lhs_ty == ValType::I64 || lhs_ty == ValType::Bool {
                    if let Some(Const::Int(imm)) = Self::eval_const(right) {
                        lhs_ty.require(ValType::I64)?;
                        if let Ok(imm32) = i32::try_from(imm) {
                            if imm32 == 0 && matches!(op, BinOp::Eq | BinOp::Ne) {
                                self.asm.test_rr(RAX, RAX);
                            } else {
                                self.asm.alu_ri(7, RAX, imm32);
                            }
                            return Ok(self.asm.jcc_placeholder(false_cc));
                        }
                    }
                    if let Expr::Ident(rname, _) = right.as_ref() {
                        if let Some(rvar) = st.lookup(rname).cloned() {
                            rvar.ty.require(lhs_ty)?;
                            if matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
                                lhs_ty.require(ValType::I64)?;
                            }
                            match rvar.storage {
                                Storage::Reg(r) => self.asm.alu_rr(0x39, RAX, r),
                                Storage::Stack(disp) => self.asm.alu_rm_rbp(0x3B, RAX, disp),
                            }
                            return Ok(self.asm.jcc_placeholder(false_cc));
                        }
                    }
                    self.asm.push_reg(RAX);
                    let rhs_ty = self.compile_expr(right, st, false)?;
                    rhs_ty.require(lhs_ty)?;
                    if matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
                        lhs_ty.require(ValType::I64)?;
                    }
                    self.asm.mov_rr(RCX, RAX);
                    self.asm.pop_reg(RAX);
                    self.asm.alu_rr(0x39, RAX, RCX);
                    return Ok(self.asm.jcc_placeholder(false_cc));
                } else if lhs_ty == ValType::F64 {
                    self.asm.push_xmm(0);
                    let rhs_ty = self.compile_expr(right, st, false)?;
                    rhs_ty.require(ValType::F64)?;
                    self.asm.movsd_rr(1, 0); // xmm1 = rhs
                    self.asm.pop_xmm(0); // xmm0 = lhs
                    match op {
                        BinOp::Gt => {
                            self.asm.ucomisd_rr(0, 1);
                            return Ok(self.asm.jcc_placeholder(CC_BE));
                        }
                        BinOp::Ge => {
                            self.asm.ucomisd_rr(0, 1);
                            return Ok(self.asm.jcc_placeholder(CC_B));
                        }
                        BinOp::Lt => {
                            self.asm.ucomisd_rr(1, 0);
                            return Ok(self.asm.jcc_placeholder(CC_BE));
                        }
                        BinOp::Le => {
                            self.asm.ucomisd_rr(1, 0);
                            return Ok(self.asm.jcc_placeholder(CC_B));
                        }
                        _ => {
                            self.emit_f64_cmp_to_rax(*op);
                            self.asm.test_rr(RAX, RAX);
                            return Ok(self.asm.jcc_placeholder(CC_E));
                        }
                    }
                } else if lhs_ty == ValType::Str && matches!(op, BinOp::Eq | BinOp::Ne) {
                    self.asm.push_reg(RAX);
                    let rhs_ty = self.compile_expr(right, st, false)?;
                    rhs_ty.require(ValType::Str)?;
                    self.asm.mov_rr(RSI, RAX);
                    self.asm.pop_reg(RDI);
                    self.asm.call_to(self.rt.str_eq);
                    self.asm.test_rr(RAX, RAX);
                    let cc = if *op == BinOp::Eq { CC_E } else { CC_NE };
                    return Ok(self.asm.jcc_placeholder(cc));
                }
            }
        }

        let ty = self.compile_expr(cond, st, false)?;
        ty.require(ValType::Bool)?;
        self.asm.test_rr(RAX, RAX);
        Ok(self.asm.jcc_placeholder(CC_E))
    }

    /// Compare `xmm0` (lhs) and `xmm1` (rhs) -> `RAX` (0 or 1), exact IEEE-754 NaN semantics.
    fn emit_f64_cmp_to_rax(&mut self, op: BinOp) {
        match op {
            BinOp::Gt => {
                self.asm.ucomisd_rr(0, 1);
                self.asm.setcc_al(CC_A);
            }
            BinOp::Ge => {
                self.asm.ucomisd_rr(0, 1);
                self.asm.setcc_al(CC_AE);
            }
            BinOp::Lt => {
                self.asm.ucomisd_rr(1, 0);
                self.asm.setcc_al(CC_A);
            }
            BinOp::Le => {
                self.asm.ucomisd_rr(1, 0);
                self.asm.setcc_al(CC_AE);
            }
            BinOp::Eq => {
                self.asm.ucomisd_rr(0, 1);
                // sete al; setnp cl; and al, cl; movzx rax, al
                self.asm.bytes(&[0x0F, 0x90 + CC_E, 0xC0]);
                self.asm.bytes(&[0x0F, 0x90 + CC_NP, 0xC1]);
                self.asm.bytes(&[0x20, 0xC8, 0x48, 0x0F, 0xB6, 0xC0]);
            }
            BinOp::Ne => {
                self.asm.ucomisd_rr(0, 1);
                // setne al; setp cl; or al, cl; movzx rax, al
                self.asm.bytes(&[0x0F, 0x90 + CC_NE, 0xC0]);
                self.asm.bytes(&[0x0F, 0x90 + CC_P, 0xC1]);
                self.asm.bytes(&[0x08, 0xC8, 0x48, 0x0F, 0xB6, 0xC0]);
            }
            _ => unreachable!(),
        }
    }

    fn emit_i64_alu_rr(&mut self, op: BinOp, dst: u8, rhs: u8) -> Result<(), String> {
        match op {
            BinOp::Add => {
                self.asm.alu_rr(0x01, dst, rhs);
                self.asm.jcc_to(CC_O, self.rt.trap);
            }
            BinOp::Sub => {
                self.asm.alu_rr(0x29, dst, rhs);
                self.asm.jcc_to(CC_O, self.rt.trap);
            }
            BinOp::Mul => {
                self.asm.imul_rr(dst, rhs);
                self.asm.jcc_to(CC_O, self.rt.trap);
            }
            BinOp::Div | BinOp::Rem => {
                if rhs != RCX {
                    self.asm.mov_rr(RCX, rhs);
                }
                if dst != RAX {
                    self.asm.mov_rr(RAX, dst);
                }
                self.asm.test_rr(RCX, RCX);
                self.asm.jcc_to(CC_E, self.rt.trap);
                // BypassSlowDivision fast path: if `(rax | rcx) >> 32 == 0`, both operands
                // are strictly in `0..=u32::MAX` (non-negative & divisor != -1), so 32-bit
                // unsigned `div ecx` is 100% bit-exact and 3x-5x faster than 64-bit `idiv`!
                self.asm.mov_rr(RDX, RAX);
                self.asm.alu_rr(0x09, RDX, RCX);
                self.asm.shift_ri(5, RDX, 32);
                let slow64 = self.asm.jcc_placeholder(CC_NE);
                self.asm.bytes(&[0x31, 0xD2, 0xF7, 0xF1]); // xor edx, edx; div ecx
                let done_div = self.asm.jmp_placeholder();
                let slow64_pos = self.asm.pos();
                self.asm.patch_rel32(slow64, slow64_pos);
                self.asm.alu_ri(7, RCX, -1);
                let ok = self.asm.jcc_placeholder(CC_NE);
                self.asm.mov_rr(RDX, RAX);
                self.asm.neg_r(RDX);
                self.asm.jcc_to(CC_O, self.rt.trap);
                let ok_pos = self.asm.pos();
                self.asm.patch_rel32(ok, ok_pos);
                self.asm.bytes(&[0x48, 0x99, 0x48, 0xF7, 0xF9]); // cqo; idiv rcx
                let done_pos = self.asm.pos();
                self.asm.patch_rel32(done_div, done_pos);
                if op == BinOp::Rem {
                    self.asm.mov_rr(dst, RDX);
                } else if dst != RAX {
                    self.asm.mov_rr(dst, RAX);
                }
            }
            BinOp::BitAnd => self.asm.alu_rr(0x21, dst, rhs),
            BinOp::BitOr => self.asm.alu_rr(0x09, dst, rhs),
            BinOp::BitXor => self.asm.alu_rr(0x31, dst, rhs),
            BinOp::Shl | BinOp::Shr => {
                if rhs != RCX {
                    self.asm.mov_rr(RCX, rhs);
                }
                self.asm.alu_ri(7, RCX, 64);
                self.asm.jcc_to(CC_AE, self.rt.trap);
                let subop = if op == BinOp::Shl { 4 } else { 7 };
                self.asm.shift_cl(subop, dst);
            }
            _ => return Err(format!("unsupported operator {op:?}")),
        }
        Ok(())
    }

    fn emit_i64_alu_imm(&mut self, op: BinOp, dst: u8, imm: i32) -> Result<bool, String> {
        match op {
            BinOp::Add => {
                if imm != 0 {
                    self.asm.alu_ri(0, dst, imm);
                    self.asm.jcc_to(CC_O, self.rt.trap);
                }
                Ok(true)
            }
            BinOp::Sub => {
                if imm != 0 {
                    self.asm.alu_ri(5, dst, imm);
                    self.asm.jcc_to(CC_O, self.rt.trap);
                }
                Ok(true)
            }
            BinOp::Mul => {
                if imm == 1 {
                    return Ok(true);
                }
                if imm == 2 {
                    self.asm.alu_rr(0x01, dst, dst);
                    self.asm.jcc_to(CC_O, self.rt.trap);
                    return Ok(true);
                }
                self.asm.imul_rri(dst, dst, imm);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(true)
            }
            // Strength reduction for positive power-of-2 signed division & remainder!
            BinOp::Div if imm > 1 && (imm as u32).is_power_of_two() => {
                let k = (imm as u32).trailing_zeros() as u8;
                // rdx = dst >> 63 (arithmetic); rdx = (rdx as u64) >> (64 - k); dst += rdx; dst >>= k
                self.asm.mov_rr(RDX, dst);
                self.asm.shift_ri(7, RDX, 63);
                self.asm.shift_ri(5, RDX, 64 - k);
                self.asm.alu_rr(0x01, dst, RDX);
                self.asm.shift_ri(7, dst, k);
                Ok(true)
            }
            BinOp::Rem if imm > 1 && (imm as u32).is_power_of_two() => {
                let k = (imm as u32).trailing_zeros() as u8;
                // q = signed_div(dst, 2^k) in rcx; dst = dst - (q << k)
                self.asm.mov_rr(RCX, dst);
                self.asm.mov_rr(RDX, dst);
                self.asm.shift_ri(7, RDX, 63);
                self.asm.shift_ri(5, RDX, 64 - k);
                self.asm.alu_rr(0x01, RCX, RDX);
                self.asm.shift_ri(7, RCX, k);
                self.asm.shift_ri(4, RCX, k);
                self.asm.alu_rr(0x29, dst, RCX);
                Ok(true)
            }
            BinOp::BitAnd => {
                if imm != -1 {
                    self.asm.alu_ri(4, dst, imm);
                }
                Ok(true)
            }
            BinOp::BitOr => {
                if imm != 0 {
                    self.asm.alu_ri(1, dst, imm);
                }
                Ok(true)
            }
            BinOp::BitXor => {
                if imm != 0 {
                    self.asm.alu_ri(6, dst, imm);
                }
                Ok(true)
            }
            BinOp::Shl | BinOp::Shr => {
                if !(0..64).contains(&imm) {
                    self.asm.jmp_to(self.rt.trap);
                } else if imm != 0 {
                    let subop = if op == BinOp::Shl { 4 } else { 7 };
                    self.asm.shift_ri(subop, dst, imm as u8);
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Evaluate a simple `i64` expression directly into `dst_reg` (eliminates `rax -> rdi` bounce!).
    fn try_compile_i64_into_reg(
        &mut self,
        expr: &Expr,
        dst: u8,
        st: &FnState,
    ) -> Result<bool, String> {
        if let Some(Const::Int(n)) = Self::eval_const(expr) {
            self.asm.mov_ri(dst, n);
            return Ok(true);
        }
        if let Expr::Ident(name, _) = expr {
            if let Some(var) = st.lookup(name) {
                if var.ty == ValType::I64 {
                    self.asm.load_storage(dst, var.storage);
                    return Ok(true);
                }
            }
        }
        if let Expr::Binary(op, l, r, _) = expr {
            if matches!(op, BinOp::Add | BinOp::Sub | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
            {
                if let (Expr::Ident(lname, _), Some(Const::Int(imm))) =
                    (l.as_ref(), Self::eval_const(r))
                {
                    if let (Some(var), Ok(imm32)) = (st.lookup(lname), i32::try_from(imm)) {
                        if var.ty == ValType::I64 {
                            self.asm.load_storage(dst, var.storage);
                            self.emit_i64_alu_imm(*op, dst, imm32)?;
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }

    fn compile_expr(
        &mut self,
        expr: &Expr,
        st: &mut FnState,
        in_tail: bool,
    ) -> Result<ValType, String> {
        if in_tail && self.try_compile_self_tail_call(expr, st, false)? {
            return Ok(ValType::Never);
        }

        // Constant folding
        if let Some(c) = Self::eval_const(expr) {
            match c {
                Const::Int(n) => {
                    self.asm.mov_ri(RAX, n);
                    return Ok(ValType::I64);
                }
                Const::Float(x) => {
                    self.emit_load_f64_const(0, x);
                    return Ok(ValType::F64);
                }
                Const::Bool(b) => {
                    self.asm.mov_ri(RAX, i64::from(b));
                    return Ok(ValType::Bool);
                }
            }
        }

        match expr {
            Expr::Literal(lit, _) => match lit {
                Lit::Int(v) => {
                    let n = i64::try_from(*v).map_err(|_| "integer literal exceeds i64 range")?;
                    self.asm.mov_ri(RAX, n);
                    Ok(ValType::I64)
                }
                Lit::Float(x) => {
                    self.emit_load_f64_const(0, *x);
                    Ok(ValType::F64)
                }
                Lit::Bool(b) => {
                    self.asm.mov_ri(RAX, i64::from(*b));
                    Ok(ValType::Bool)
                }
                Lit::String(s) => {
                    let id = self.intern_string_obj(s);
                    let p = self.asm.lea_rip_placeholder(RAX);
                    self.rodata_fixups.push((p, id));
                    Ok(ValType::Str)
                }
                Lit::Char(c) => {
                    let mut buf = [0u8; 4];
                    let id = self.intern_string_obj(c.encode_utf8(&mut buf));
                    let p = self.asm.lea_rip_placeholder(RAX);
                    self.rodata_fixups.push((p, id));
                    Ok(ValType::Str)
                }
            },
            Expr::TupleLit(items, _) if items.is_empty() => Ok(ValType::Unit),
            Expr::ArrayLit(items, _) => self.compile_array_lit(items, st),
            Expr::Ident(name, _) => {
                if let Some(var) = st.lookup(name).cloned() {
                    self.load_var(var.storage, var.ty);
                    Ok(var.ty)
                } else if let Some(cv) = self.consts.get(name).cloned() {
                    match cv {
                        blyxc::vm::ConstValue::Int(n) => {
                            self.asm.mov_ri(RAX, n);
                            Ok(ValType::I64)
                        }
                        blyxc::vm::ConstValue::Float(x) => {
                            self.emit_load_f64_const(0, x);
                            Ok(ValType::F64)
                        }
                        blyxc::vm::ConstValue::Bool(b) => {
                            self.asm.mov_ri(RAX, i64::from(b));
                            Ok(ValType::Bool)
                        }
                        blyxc::vm::ConstValue::Str(s) => {
                            let id = self.intern_string_obj(&s);
                            let p = self.asm.lea_rip_placeholder(RAX);
                            self.rodata_fixups.push((p, id));
                            Ok(ValType::Str)
                        }
                    }
                } else {
                    Err(blyxc::diagnostics::unknown_name(
                        "variable",
                        name,
                        st.scopes
                            .iter()
                            .flatten()
                            .map(|v| v.name.as_str())
                            .chain(self.consts.keys().map(String::as_str)),
                    ))
                }
            }
            Expr::Neg(inner, _) => {
                if matches!(inner.as_ref(), Expr::Literal(Lit::Int(v), _) if *v == (1u64 << 63)) {
                    self.asm.mov_ri(RAX, i64::MIN);
                    return Ok(ValType::I64);
                }
                let ty = self.compile_expr(inner, st, false)?;
                if ty == ValType::F64 {
                    let mask = self.sign_mask_id();
                    let p = self.asm.xorpd_rip_placeholder(0);
                    self.rodata_fixups.push((p, mask));
                    return Ok(ValType::F64);
                }
                ty.require(ValType::I64)?;
                self.asm.neg_r(RAX);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(ValType::I64)
            }
            Expr::Unary(UnOp::Neg, inner, _) => {
                let ty = self.compile_expr(inner, st, false)?;
                if ty == ValType::F64 {
                    let mask = self.sign_mask_id();
                    let p = self.asm.xorpd_rip_placeholder(0);
                    self.rodata_fixups.push((p, mask));
                    return Ok(ValType::F64);
                }
                ty.require(ValType::I64)?;
                self.asm.neg_r(RAX);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(ValType::I64)
            }
            Expr::Unary(UnOp::Not, inner, _) => {
                let ty = self.compile_expr(inner, st, false)?;
                ty.require(ValType::Bool)?;
                self.asm.alu_ri(6, RAX, 1);
                Ok(ValType::Bool)
            }
            Expr::Binary(BinOp::And, left, right, _) => {
                let lt = self.compile_expr(left, st, false)?;
                lt.require(ValType::Bool)?;
                self.asm.test_rr(RAX, RAX);
                let skip = self.asm.jcc_placeholder(CC_E);
                let rt = self.compile_expr(right, st, false)?;
                rt.require(ValType::Bool)?;
                let end = self.asm.pos();
                self.asm.patch_rel32(skip, end);
                Ok(ValType::Bool)
            }
            Expr::Binary(BinOp::Or, left, right, _) => {
                let lt = self.compile_expr(left, st, false)?;
                lt.require(ValType::Bool)?;
                self.asm.test_rr(RAX, RAX);
                let skip = self.asm.jcc_placeholder(CC_NE);
                let rt = self.compile_expr(right, st, false)?;
                rt.require(ValType::Bool)?;
                let end = self.asm.pos();
                self.asm.patch_rel32(skip, end);
                Ok(ValType::Bool)
            }
            Expr::Binary(op, left, right, _) => {
                let lt = self.compile_expr(left, st, false)?;
                // F64 arithmetic & comparisons
                if lt == ValType::F64 {
                    return self.compile_f64_binary(*op, right, st);
                }
                // String equality
                if lt == ValType::Str && matches!(op, BinOp::Eq | BinOp::Ne) {
                    self.asm.push_reg(RAX);
                    let rt = self.compile_expr(right, st, false)?;
                    rt.require(ValType::Str)?;
                    self.asm.mov_rr(RSI, RAX);
                    self.asm.pop_reg(RDI);
                    self.asm.call_to(self.rt.str_eq);
                    if *op == BinOp::Ne {
                        self.asm.alu_ri(6, RAX, 1);
                    }
                    return Ok(ValType::Bool);
                }
                let is_cmp = matches!(
                    op,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                );
                if let Some(Const::Int(imm)) = Self::eval_const(right) {
                    lt.require(ValType::I64)?;
                    if let Ok(imm32) = i32::try_from(imm) {
                        if is_cmp {
                            self.asm.alu_ri(7, RAX, imm32);
                            self.asm.setcc_al(cmp_cc(*op));
                            return Ok(ValType::Bool);
                        }
                        if self.emit_i64_alu_imm(*op, RAX, imm32)? {
                            return Ok(ValType::I64);
                        }
                    }
                }
                if let Expr::Ident(rname, _) = right.as_ref() {
                    if let Some(rvar) = st.lookup(rname).cloned() {
                        rvar.ty.require(lt)?;
                        if is_cmp {
                            if !matches!(op, BinOp::Eq | BinOp::Ne) {
                                lt.require(ValType::I64)?;
                            }
                            match rvar.storage {
                                Storage::Reg(r) => self.asm.alu_rr(0x39, RAX, r),
                                Storage::Stack(disp) => self.asm.alu_rm_rbp(0x3B, RAX, disp),
                            }
                            self.asm.setcc_al(cmp_cc(*op));
                            return Ok(ValType::Bool);
                        }
                        lt.require(ValType::I64)?;
                        match rvar.storage {
                            Storage::Reg(r) => {
                                self.emit_i64_alu_rr(*op, RAX, r)?;
                                return Ok(ValType::I64);
                            }
                            Storage::Stack(disp) => {
                                self.asm.load_rbp(RCX, disp);
                                self.emit_i64_alu_rr(*op, RAX, RCX)?;
                                return Ok(ValType::I64);
                            }
                        }
                    }
                }
                self.asm.push_reg(RAX);
                let rt = self.compile_expr(right, st, false)?;
                rt.require(lt)?;
                self.asm.mov_rr(RCX, RAX);
                self.asm.pop_reg(RAX);
                if is_cmp {
                    if !matches!(op, BinOp::Eq | BinOp::Ne) {
                        lt.require(ValType::I64)?;
                    }
                    self.asm.alu_rr(0x39, RAX, RCX);
                    self.asm.setcc_al(cmp_cc(*op));
                    Ok(ValType::Bool)
                } else {
                    lt.require(ValType::I64)?;
                    self.emit_i64_alu_rr(*op, RAX, RCX)?;
                    Ok(ValType::I64)
                }
            }
            Expr::Assign { target, value, .. } => {
                let Expr::Ident(name, _) = target.as_ref() else {
                    return Err("assignment target must be a variable".into());
                };
                let var = st.require_local(name)?.clone();
                if !var.is_mut {
                    return Err(format!("cannot assign to immutable variable '{name}'"));
                }
                let vt = self.compile_expr(value, st, false)?;
                vt.require(var.ty)?;
                self.store_var(var.storage, var.ty);
                Ok(ValType::Unit)
            }
            Expr::AssignOp { target, op, value, .. } => {
                let Expr::Ident(name, _) = target.as_ref() else {
                    return Err("assignment target must be a variable".into());
                };
                let var = st.require_local(name)?.clone();
                if !var.is_mut {
                    return Err(format!("cannot assign to immutable variable '{name}'"));
                }
                // F64 compound assignments (`acc += expr`, `acc -= expr`, `acc *= expr`, `acc /= expr`)
                if var.ty == ValType::F64 {
                    let Storage::Stack(disp) = var.storage else {
                        unreachable!();
                    };
                    if no_assign_to(value, name) {
                        let vt = self.compile_expr(value, st, false)?;
                        vt.require(ValType::F64)?;
                        let opcode = f64_binop_code(*op)?;
                        if matches!(op, BinOp::Add | BinOp::Mul) {
                            // Commutative: `xmm0 op= [rbp + disp]; movsd [rbp + disp], xmm0`
                            self.asm.sse_sd_rbp(opcode, 0, disp);
                            self.asm.movsd_store_rbp(disp, 0);
                        } else {
                            self.asm.movsd_rr(1, 0);
                            self.asm.movsd_load_rbp(0, disp);
                            self.asm.sse_sd_rr(opcode, 0, 1);
                            self.asm.movsd_store_rbp(disp, 0);
                        }
                        return Ok(ValType::Unit);
                    }
                    self.asm.movsd_load_rbp(0, disp);
                    self.asm.push_xmm(0);
                    let vt = self.compile_expr(value, st, false)?;
                    vt.require(ValType::F64)?;
                    self.asm.movsd_rr(1, 0);
                    self.asm.pop_xmm(0);
                    self.asm.sse_sd_rr(f64_binop_code(*op)?, 0, 1);
                    self.asm.movsd_store_rbp(disp, 0);
                    return Ok(ValType::Unit);
                }

                var.ty.require(ValType::I64)?;
                if let Storage::Reg(r) = var.storage {
                    if let Some(Const::Int(imm)) = Self::eval_const(value) {
                        if let Ok(imm32) = i32::try_from(imm) {
                            if self.emit_i64_alu_imm(*op, r, imm32)? {
                                return Ok(ValType::Unit);
                            }
                        }
                    }
                    if let Expr::Ident(vname, _) = value.as_ref() {
                        if let Some(vvar) = st.lookup(vname).cloned() {
                            if vvar.ty == ValType::I64
                                && matches!(
                                    op,
                                    BinOp::Add
                                        | BinOp::Sub
                                        | BinOp::Mul
                                        | BinOp::BitAnd
                                        | BinOp::BitOr
                                        | BinOp::BitXor
                                )
                            {
                                if let Storage::Reg(vr) = vvar.storage {
                                    self.emit_i64_alu_rr(*op, r, vr)?;
                                    return Ok(ValType::Unit);
                                }
                            }
                        }
                    }
                    // Direct in-register update whenever RHS cannot mutate `name` (includes Calls!)
                    if no_assign_to(value, name) {
                        let vt = self.compile_expr(value, st, false)?;
                        vt.require(ValType::I64)?;
                        if matches!(
                            op,
                            BinOp::Add
                                | BinOp::Sub
                                | BinOp::Mul
                                | BinOp::BitAnd
                                | BinOp::BitOr
                                | BinOp::BitXor
                        ) {
                            self.emit_i64_alu_rr(*op, r, RAX)?;
                            return Ok(ValType::Unit);
                        }
                    }
                }
                self.asm.load_storage(RAX, var.storage);
                self.asm.push_reg(RAX);
                let vt = self.compile_expr(value, st, false)?;
                vt.require(ValType::I64)?;
                self.asm.mov_rr(RCX, RAX);
                self.asm.pop_reg(RAX);
                self.emit_i64_alu_rr(*op, RAX, RCX)?;
                self.asm.store_storage(var.storage, RAX);
                Ok(ValType::Unit)
            }
            Expr::Block(b) => self.compile_block(b, st, in_tail),
            Expr::If { cond, then_branch, else_branch, .. } => {
                if let Some(Const::Bool(b)) = Self::eval_const(cond) {
                    return if b {
                        self.compile_block(then_branch, st, in_tail)
                    } else if let Some(else_e) = else_branch {
                        self.compile_expr(else_e, st, in_tail)
                    } else {
                        Ok(ValType::Unit)
                    };
                }
                let jump_else = self.compile_jump_if_false(cond, st)?;
                let yes = self.compile_block(then_branch, st, in_tail)?;
                if let Some(else_e) = else_branch {
                    let jump_end =
                        if yes == ValType::Never { None } else { Some(self.asm.jmp_placeholder()) };
                    let else_pos = self.asm.pos();
                    self.asm.patch_rel32(jump_else, else_pos);
                    let no = self.compile_expr(else_e, st, in_tail)?;
                    let end_pos = self.asm.pos();
                    if let Some(je) = jump_end {
                        self.asm.patch_rel32(je, end_pos);
                    }
                    if yes == ValType::Never {
                        Ok(no)
                    } else if no == ValType::Never {
                        Ok(yes)
                    } else {
                        yes.require(no)?;
                        Ok(yes)
                    }
                } else {
                    yes.require(ValType::Unit)?;
                    let end_pos = self.asm.pos();
                    self.asm.patch_rel32(jump_else, end_pos);
                    Ok(ValType::Unit)
                }
            }
            Expr::While { cond, body, .. } => {
                let saved_slot = st.next_stack_slot;
                let sp_slot = if loop_needs_sp_slot(body, Some(cond)) {
                    let s = st.alloc_stack_slot();
                    self.asm.store_rbp(s, RSP);
                    Some(s)
                } else {
                    None
                };
                let loop_start = self.asm.pos();
                st.loops.push(LoopState {
                    allow_break_value: false,
                    break_type: Some(ValType::Unit),
                    sp_slot,
                    continue_target: Some(loop_start),
                    continue_patches: Vec::new(),
                    break_patches: Vec::new(),
                });
                let jump_exit = self.compile_jump_if_false(cond, st)?;
                self.compile_block(body, st, false)?;
                self.asm.jmp_to(loop_start);
                let end_pos = self.asm.pos();
                self.asm.patch_rel32(jump_exit, end_pos);
                let l = st.loops.pop().unwrap();
                for bp in l.break_patches {
                    self.asm.patch_rel32(bp, end_pos);
                }
                st.next_stack_slot = saved_slot;
                Ok(ValType::Unit)
            }
            Expr::Loop { body, label: None, .. } => {
                let saved_slot = st.next_stack_slot;
                let sp_slot = if loop_needs_sp_slot(body, None) {
                    let s = st.alloc_stack_slot();
                    self.asm.store_rbp(s, RSP);
                    Some(s)
                } else {
                    None
                };
                self.asm.align_code(16);
                let loop_start = self.asm.pos();
                st.loops.push(LoopState {
                    allow_break_value: true,
                    break_type: None,
                    sp_slot,
                    continue_target: Some(loop_start),
                    continue_patches: Vec::new(),
                    break_patches: Vec::new(),
                });

                // Inverted loop-exit optimization: if the last statement is `if cond { break opt; }`,
                // branch directly back to `loop_start` when `!cond` (1 branch instead of 2!).
                if let Some((prefix, exit_cond, break_opt)) = match_tail_if_break(body) {
                    let saved_reg = st.next_reg;
                    let body_slot = st.next_stack_slot;
                    st.scopes.push(Vec::new());
                    for stmt in prefix {
                        self.compile_stmt(stmt, st, false, false)?;
                    }
                    let back_patch = self.compile_jump_if_false(exit_cond, st)?;
                    self.asm.patch_rel32(back_patch, loop_start);
                    let ty = match break_opt {
                        Some(e) => self.compile_expr(e, st, false)?,
                        None => ValType::Unit,
                    };
                    let l = st.loops.last_mut().unwrap();
                    if let Some(prev) = l.break_type {
                        ty.require(prev)?;
                    } else {
                        l.break_type = Some(ty);
                    }
                    st.scopes.pop();
                    st.next_reg = saved_reg;
                    st.next_stack_slot = body_slot;
                } else {
                    self.compile_block(body, st, false)?;
                    self.asm.jmp_to(loop_start);
                }

                let end_pos = self.asm.pos();
                let l = st.loops.pop().unwrap();
                for bp in l.break_patches {
                    self.asm.patch_rel32(bp, end_pos);
                }
                st.next_stack_slot = saved_slot;
                Ok(l.break_type.unwrap_or(ValType::Never))
            }
            Expr::For { binding, start, end, inclusive, body, .. } => {
                let saved_reg = st.next_reg;
                let saved_slot = st.next_stack_slot;
                st.scopes.push(Vec::new());
                let sp_slot = if loop_needs_sp_slot(body, None) {
                    let s = st.alloc_stack_slot();
                    self.asm.store_rbp(s, RSP);
                    Some(s)
                } else {
                    None
                };
                let cursor_st = st.alloc_storage_for(ValType::I64);
                let bound_st = st.alloc_storage_for(ValType::I64);

                let s_ty = self.compile_expr(start, st, false)?;
                s_ty.require(ValType::I64)?;
                self.asm.store_storage(cursor_st, RAX);

                let e_ty = self.compile_expr(end, st, false)?;
                e_ty.require(ValType::I64)?;
                match cursor_st {
                    Storage::Reg(r) => self.asm.alu_rr(0x39, RAX, r), // cmp end, start
                    Storage::Stack(disp) => self.asm.alu_rm_rbp(0x3B, RAX, disp),
                }
                let empty = self.asm.jcc_placeholder(if *inclusive { CC_L } else { CC_LE });
                self.asm.store_storage(bound_st, RAX);
                st.define(binding.clone(), cursor_st, ValType::I64, false);

                if !*inclusive {
                    // Exclusive range `start..end`: since cursor < end <= i64::MAX on every
                    // iteration, `cursor += 1` can NEVER overflow! Emit an optimal 16-byte aligned
                    // bottom-tested loop with full-flags `add reg, 1` + macro-fused `cmp/jne`.
                    self.asm.align_code(16);
                    let body_pos = self.asm.pos();
                    st.loops.push(LoopState {
                        allow_break_value: false,
                        break_type: Some(ValType::Unit),
                        sp_slot,
                        continue_target: None,
                        continue_patches: Vec::new(),
                        break_patches: Vec::new(),
                    });
                    self.compile_block(body, st, false)?;
                    let step_pos = self.asm.pos();
                    let l = st.loops.pop().unwrap();
                    for cp in l.continue_patches {
                        self.asm.patch_rel32(cp, step_pos);
                    }
                    match (cursor_st, bound_st) {
                        (Storage::Reg(c), Storage::Reg(e)) => {
                            self.asm.alu_ri(0, c, 1); // add c, 1 (full flags, no stall)
                            self.asm.alu_rr(0x39, c, e); // cmp c, end (macro-fused with jne!)
                            self.asm.jcc_to(CC_NE, body_pos);
                        }
                        _ => {
                            self.asm.load_storage(RAX, cursor_st);
                            self.asm.alu_ri(0, RAX, 1);
                            self.asm.store_storage(cursor_st, RAX);
                            match bound_st {
                                Storage::Reg(e) => self.asm.alu_rr(0x39, RAX, e),
                                Storage::Stack(disp) => self.asm.alu_rm_rbp(0x3B, RAX, disp),
                            }
                            self.asm.jcc_to(CC_NE, body_pos);
                        }
                    }
                    let end_pos = self.asm.pos();
                    self.asm.patch_rel32(empty, end_pos);
                    for bp in l.break_patches {
                        self.asm.patch_rel32(bp, end_pos);
                    }
                } else {
                    // Inclusive range `start..=end`: i64::MAX-safe single-branch loop!
                    let enter_body = self.asm.jmp_placeholder();
                    self.asm.align_code(16);
                    let loop_inc = self.asm.pos();
                    match cursor_st {
                        Storage::Reg(c) => self.asm.alu_ri(0, c, 1),
                        Storage::Stack(disp) => {
                            self.asm.load_rbp(RAX, disp);
                            self.asm.alu_ri(0, RAX, 1);
                            self.asm.store_rbp(disp, RAX);
                        }
                    }
                    let body_pos = self.asm.pos();
                    self.asm.patch_rel32(enter_body, body_pos);

                    st.loops.push(LoopState {
                        allow_break_value: false,
                        break_type: Some(ValType::Unit),
                        sp_slot,
                        continue_target: None,
                        continue_patches: Vec::new(),
                        break_patches: Vec::new(),
                    });
                    self.compile_block(body, st, false)?;
                    let step_pos = self.asm.pos();
                    let l = st.loops.pop().unwrap();
                    for cp in l.continue_patches {
                        self.asm.patch_rel32(cp, step_pos);
                    }
                    match (cursor_st, bound_st) {
                        (Storage::Reg(c), Storage::Reg(e)) => {
                            self.asm.alu_rr(0x39, c, e);
                            self.asm.jcc_to(CC_NE, loop_inc);
                        }
                        _ => {
                            self.asm.load_storage(RAX, cursor_st);
                            match bound_st {
                                Storage::Reg(e) => self.asm.alu_rr(0x39, RAX, e),
                                Storage::Stack(disp) => self.asm.alu_rm_rbp(0x3B, RAX, disp),
                            }
                            self.asm.jcc_to(CC_NE, loop_inc);
                        }
                    }
                    let end_pos = self.asm.pos();
                    self.asm.patch_rel32(empty, end_pos);
                    for bp in l.break_patches {
                        self.asm.patch_rel32(bp, end_pos);
                    }
                }
                st.scopes.pop();
                st.next_reg = saved_reg;
                st.next_stack_slot = saved_slot;
                Ok(ValType::Unit)
            }
            Expr::Match { expr: subject, arms, .. } => {
                let subj_ty = self.compile_expr(subject, st, false)?;
                if !matches!(subj_ty, ValType::I64 | ValType::Bool | ValType::Str) {
                    return Err("unsupported match subject in direct backend".into());
                }
                let saved_reg = st.next_reg;
                let saved_slot = st.next_stack_slot;
                let subj_storage = st.alloc_storage_for(subj_ty);
                self.store_var(subj_storage, subj_ty);

                let mut result_ty = ValType::Never;
                let mut end_jumps = Vec::with_capacity(arms.len());
                let mut exhaustive = false;

                for arm in arms {
                    st.scopes.push(Vec::new());
                    let arm_reg = st.next_reg;
                    let arm_slot = st.next_stack_slot;
                    let mut miss_jumps = Vec::new();
                    match &arm.pat {
                        Pattern::Wildcard(_) => {
                            if arm.guard.is_none() {
                                exhaustive = true;
                            }
                        }
                        Pattern::Ident(n, _) => {
                            st.define(n.clone(), subj_storage, subj_ty, false);
                            if arm.guard.is_none() {
                                exhaustive = true;
                            }
                        }
                        Pattern::NegInt(v, _) => {
                            subj_ty.require(ValType::I64)?;
                            self.asm.load_storage(RAX, subj_storage);
                            if let Ok(imm32) = i32::try_from(*v) {
                                self.asm.alu_ri(7, RAX, imm32);
                            } else {
                                self.asm.mov_ri(RCX, *v);
                                self.asm.alu_rr(0x39, RAX, RCX);
                            }
                            miss_jumps.push(self.asm.jcc_placeholder(CC_NE));
                        }
                        Pattern::Literal(lit, _) => match lit {
                            Lit::Int(v) => {
                                subj_ty.require(ValType::I64)?;
                                let n = i64::try_from(*v)
                                    .map_err(|_| "integer literal exceeds i64 range")?;
                                self.asm.load_storage(RAX, subj_storage);
                                if let Ok(imm32) = i32::try_from(n) {
                                    self.asm.alu_ri(7, RAX, imm32);
                                } else {
                                    self.asm.mov_ri(RCX, n);
                                    self.asm.alu_rr(0x39, RAX, RCX);
                                }
                                miss_jumps.push(self.asm.jcc_placeholder(CC_NE));
                            }
                            Lit::Bool(b) => {
                                subj_ty.require(ValType::Bool)?;
                                self.asm.load_storage(RAX, subj_storage);
                                self.asm.alu_ri(7, RAX, i32::from(*b));
                                miss_jumps.push(self.asm.jcc_placeholder(CC_NE));
                            }
                            Lit::String(s) => {
                                subj_ty.require(ValType::Str)?;
                                let id = self.intern_string_obj(s);
                                let p = self.asm.lea_rip_placeholder(RSI);
                                self.rodata_fixups.push((p, id));
                                self.asm.load_storage(RDI, subj_storage);
                                self.asm.call_to(self.rt.str_eq);
                                self.asm.test_rr(RAX, RAX);
                                miss_jumps.push(self.asm.jcc_placeholder(CC_E));
                            }
                            _ => return Err("unsupported match literal in direct backend".into()),
                        },
                        _ => return Err("unsupported match pattern in direct backend".into()),
                    }
                    if let Some(guard) = &arm.guard {
                        miss_jumps.push(self.compile_jump_if_false(guard, st)?);
                    }
                    let arm_ty = self.compile_expr(&arm.body, st, in_tail)?;
                    if result_ty == ValType::Never {
                        result_ty = arm_ty;
                    } else {
                        arm_ty.require(result_ty)?;
                    }
                    if arm_ty != ValType::Never {
                        end_jumps.push(self.asm.jmp_placeholder());
                    }
                    let next_pos = self.asm.pos();
                    for mj in miss_jumps {
                        self.asm.patch_rel32(mj, next_pos);
                    }
                    st.scopes.pop();
                    st.next_reg = arm_reg;
                    st.next_stack_slot = arm_slot;
                }
                if !exhaustive {
                    self.asm.jmp_to(self.rt.trap);
                }
                let end_pos = self.asm.pos();
                for ej in end_jumps {
                    self.asm.patch_rel32(ej, end_pos);
                }
                st.next_reg = saved_reg;
                st.next_stack_slot = saved_slot;
                Ok(result_ty)
            }
            Expr::Call(callee, args, _) => self.compile_call(callee, args, st),
            _ => Err("expression requires the full native backend".into()),
        }
    }

    fn compile_f64_binary(
        &mut self,
        op: BinOp,
        right: &Expr,
        st: &mut FnState,
    ) -> Result<ValType, String> {
        let is_cmp =
            matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
        // Fast path: RHS is a local f64 variable (avoids stack push/pop!)
        if let Expr::Ident(rname, _) = right {
            if let Some(rvar) = st.lookup(rname).cloned() {
                rvar.ty.require(ValType::F64)?;
                let Storage::Stack(disp) = rvar.storage else {
                    unreachable!();
                };
                if is_cmp {
                    self.asm.movsd_load_rbp(1, disp);
                    self.emit_f64_cmp_to_rax(op);
                    return Ok(ValType::Bool);
                }
                self.asm.sse_sd_rbp(f64_binop_code(op)?, 0, disp);
                return Ok(ValType::F64);
            }
        }
        // Fast path: RHS is a constant f64
        if let Some(Const::Float(rv)) = Self::eval_const(right) {
            self.emit_load_f64_const(1, rv);
            if is_cmp {
                self.emit_f64_cmp_to_rax(op);
                return Ok(ValType::Bool);
            }
            self.asm.sse_sd_rr(f64_binop_code(op)?, 0, 1);
            return Ok(ValType::F64);
        }
        self.asm.push_xmm(0);
        let rt = self.compile_expr(right, st, false)?;
        rt.require(ValType::F64)?;
        self.asm.movsd_rr(1, 0);
        self.asm.pop_xmm(0);
        if is_cmp {
            self.emit_f64_cmp_to_rax(op);
            Ok(ValType::Bool)
        } else {
            self.asm.sse_sd_rr(f64_binop_code(op)?, 0, 1);
            Ok(ValType::F64)
        }
    }

    fn compile_array_lit(&mut self, items: &[Expr], st: &mut FnState) -> Result<ValType, String> {
        // Ultra-fast zero-allocation path: all elements are numeric constants -> 32-byte aligned .rodata!
        let mut const_vals = Vec::with_capacity(items.len());
        let mut all_const = true;
        for item in items {
            match Self::eval_const(item) {
                Some(Const::Float(x)) => const_vals.push(x),
                Some(Const::Int(n)) => const_vals.push(n as f64),
                Some(Const::Bool(_)) => return Err("vector literal expected a number".into()),
                None => {
                    all_const = false;
                    break;
                }
            }
        }
        if all_const {
            let id = self.intern_const_vec_f64(&const_vals);
            let p = self.asm.lea_rip_placeholder(RAX);
            self.rodata_fixups.push((p, id));
            return Ok(ValType::VecF64);
        }

        // Dynamic vector literal: allocate via `rt.simd.alloc_vec` and fill elements left-to-right
        self.asm.mov_ri(RDI, items.len() as i64);
        self.asm.call_to(self.rt.simd.alloc_vec);
        self.asm.push_reg(RAX);
        for (i, item) in items.iter().enumerate() {
            let ty = self.compile_expr(item, st, false)?;
            match ty {
                ValType::F64 => {}
                ValType::I64 => self.asm.cvtsi2sd(0, RAX),
                _ => return Err("vector literal expected a number".into()),
            }
            // mov rcx, [rsp]; movsd [rcx + 32 + i*8], xmm0
            self.asm.bytes(&[0x48, 0x8B, 0x0C, 0x24]);
            self.asm.movsd_store_mem(RCX, 32 + (i as i32) * 8, 0);
        }
        self.asm.pop_reg(RAX);
        Ok(ValType::VecF64)
    }

    /// Evaluate two `VecF64` arguments into `(RDI, RSI)` with zero stack traffic when identifiers!
    fn compile_two_vec_args(&mut self, a: &Expr, b: &Expr, st: &mut FnState) -> Result<(), String> {
        if let (Expr::Ident(na, _), Expr::Ident(nb, _)) = (a, b) {
            if let (Some(va), Some(vb)) = (st.lookup(na).cloned(), st.lookup(nb).cloned()) {
                va.ty.require(ValType::VecF64)?;
                vb.ty.require(ValType::VecF64)?;
                self.asm.load_storage(RDI, va.storage);
                self.asm.load_storage(RSI, vb.storage);
                return Ok(());
            }
        }
        let ta = self.compile_expr(a, st, false)?;
        ta.require(ValType::VecF64)?;
        if let Expr::Ident(nb, _) = b {
            if let Some(vb) = st.lookup(nb).cloned() {
                vb.ty.require(ValType::VecF64)?;
                self.asm.mov_rr(RDI, RAX);
                self.asm.load_storage(RSI, vb.storage);
                return Ok(());
            }
        }
        self.asm.push_reg(RAX);
        let tb = self.compile_expr(b, st, false)?;
        tb.require(ValType::VecF64)?;
        self.asm.mov_rr(RSI, RAX);
        self.asm.pop_reg(RDI);
        Ok(())
    }

    fn compile_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        st: &mut FnState,
    ) -> Result<ValType, String> {
        let Expr::Ident(name, _) = callee else {
            return Err("direct calls require a function name".into());
        };
        if name == "print!" || name == "println!" {
            if args.len() > 1 {
                return Err("print accepts at most one expression".into());
            }
            let nl = i64::from(name == "println!");
            if let Some(arg) = args.first() {
                if let Expr::Literal(Lit::String(s), _) = arg {
                    let full = if nl != 0 { format!("{s}\n") } else { s.clone() };
                    let id = self.intern_string_obj(&full);
                    let p = self.asm.lea_rip_placeholder(RDI);
                    self.rodata_fixups.push((p, id));
                    self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
                    self.asm.call_to(self.rt.write_all);
                    return Ok(ValType::Unit);
                }
                let ty = self.compile_expr(arg, st, false)?;
                match ty {
                    ValType::I64 => {
                        self.asm.mov_rr(RDI, RAX);
                        self.asm.mov_ri(RSI, nl);
                        self.asm.call_to(self.rt.print_int);
                    }
                    ValType::F64 => {
                        self.asm.mov_ri(RDI, nl);
                        self.asm.call_to(self.rt.simd.print_f64);
                    }
                    ValType::Str => {
                        self.asm.mov_rr(RDI, RAX);
                        self.asm.mov_ri(RSI, nl);
                        self.asm.call_to(self.rt.print_str);
                    }
                    ValType::Bool => {
                        self.asm.mov_rr(RDI, RAX);
                        self.asm.mov_ri(RSI, nl);
                        self.asm.call_to(self.rt.print_bool);
                    }
                    ValType::Unit => {
                        if nl != 0 {
                            let id = self.intern_string_obj("\n");
                            let p = self.asm.lea_rip_placeholder(RDI);
                            self.rodata_fixups.push((p, id));
                            self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
                            self.asm.call_to(self.rt.write_all);
                        }
                    }
                    ValType::VecF64 => {
                        return Err("printing raw vectors requires full native backend".into());
                    }
                    ValType::Never => {}
                }
            } else if nl != 0 {
                let id = self.intern_string_obj("\n");
                let p = self.asm.lea_rip_placeholder(RDI);
                self.rodata_fixups.push((p, id));
                self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
                self.asm.call_to(self.rt.write_all);
            }
            return Ok(ValType::Unit);
        }
        if name == "assert!" {
            if args.is_empty() || args.len() > 2 {
                return Err("assert! expects one boolean condition and an optional message".into());
            }
            let cond_ty = self.compile_expr(&args[0], st, false)?;
            cond_ty.require(ValType::Bool)?;
            if let Some(msg) = args.get(1) {
                self.asm.push_reg(RAX);
                let msg_ty = self.compile_expr(msg, st, false)?;
                msg_ty.require(ValType::Str)?;
                self.asm.pop_reg(RAX);
            }
            self.asm.test_rr(RAX, RAX);
            self.asm.jcc_to(CC_E, self.rt.trap);
            return Ok(ValType::Unit);
        }
        if name == "assert_eq!" {
            if args.len() != 2 {
                return Err("assert_eq! expects two expressions".into());
            }
            let eq = Expr::Binary(
                BinOp::Eq,
                Box::new(args[0].clone()),
                Box::new(args[1].clone()),
                blyx_ast::Span::default(),
            );
            let eq_ty = self.compile_expr(&eq, st, false)?;
            eq_ty.require(ValType::Bool)?;
            self.asm.test_rr(RAX, RAX);
            self.asm.jcc_to(CC_E, self.rt.trap);
            return Ok(ValType::Unit);
        }

        // `std::rt` bare-metal real-time builtins
        if self.uses_rt && !self.fns.contains_key(name) {
            match (name.as_str(), args.len()) {
                ("clock_ns", 0) => {
                    self.asm.call_to(self.rt.clock_ns);
                    return Ok(ValType::I64);
                }
                ("sleep_us", 1) => {
                    let t = self.compile_expr(&args[0], st, false)?;
                    t.require(ValType::I64)?;
                    self.asm.mov_rr(RDI, RAX);
                    self.asm.call_to(self.rt.sleep_us);
                    return Ok(ValType::Unit);
                }
                ("deadline_wait", 1) => {
                    let t = self.compile_expr(&args[0], st, false)?;
                    t.require(ValType::I64)?;
                    self.asm.mov_rr(RDI, RAX);
                    self.asm.call_to(self.rt.deadline_wait);
                    return Ok(ValType::I64);
                }
                _ => {}
            }
        }

        // Native AVX2+FMA vector builtins (unless shadowed by a user function)
        if !self.fns.contains_key(name) {
            match (name.as_str(), args.len()) {
                ("sum", 1) => {
                    let t = self.compile_expr(&args[0], st, false)?;
                    t.require(ValType::VecF64)?;
                    self.asm.mov_rr(RDI, RAX);
                    self.asm.call_to(self.rt.simd.vec_sum);
                    return Ok(ValType::F64);
                }
                ("vec_norm", 1) => {
                    let t = self.compile_expr(&args[0], st, false)?;
                    t.require(ValType::VecF64)?;
                    self.asm.mov_rr(RDI, RAX);
                    self.asm.call_to(self.rt.simd.vec_norm);
                    return Ok(ValType::F64);
                }
                ("vec_len", 1) => {
                    let t = self.compile_expr(&args[0], st, false)?;
                    t.require(ValType::VecF64)?;
                    self.asm.bytes(&[0x48, 0x8B, 0x00]); // mov rax, [rax]
                    return Ok(ValType::I64);
                }
                ("dot", 2) => {
                    self.compile_two_vec_args(&args[0], &args[1], st)?;
                    self.asm.call_to(self.rt.simd.vec_dot);
                    return Ok(ValType::F64);
                }
                ("squared_distance", 2) => {
                    self.compile_two_vec_args(&args[0], &args[1], st)?;
                    self.asm.call_to(self.rt.simd.vec_sq_dist);
                    return Ok(ValType::F64);
                }
                ("cosine_similarity", 2) => {
                    self.compile_two_vec_args(&args[0], &args[1], st)?;
                    self.asm.call_to(self.rt.simd.vec_cosine);
                    return Ok(ValType::F64);
                }
                ("vec_add", 2) => {
                    self.compile_two_vec_args(&args[0], &args[1], st)?;
                    self.asm.call_to(self.rt.simd.vec_add);
                    return Ok(ValType::VecF64);
                }
                ("vec_sub", 2) => {
                    self.compile_two_vec_args(&args[0], &args[1], st)?;
                    self.asm.call_to(self.rt.simd.vec_sub);
                    return Ok(ValType::VecF64);
                }
                ("vec_scale", 2) => {
                    let tv = self.compile_expr(&args[0], st, false)?;
                    tv.require(ValType::VecF64)?;
                    self.asm.push_reg(RAX);
                    let ts = self.compile_expr(&args[1], st, false)?;
                    match ts {
                        ValType::F64 => {}
                        ValType::I64 => self.asm.cvtsi2sd(0, RAX),
                        _ => return Err("vec_scale expects a numeric scale factor".into()),
                    }
                    self.asm.pop_reg(RDI);
                    self.asm.call_to(self.rt.simd.vec_scale);
                    return Ok(ValType::VecF64);
                }
                ("at", 2) => {
                    let tv = self.compile_expr(&args[0], st, false)?;
                    tv.require(ValType::VecF64)?;
                    self.asm.push_reg(RAX);
                    let ti = self.compile_expr(&args[1], st, false)?;
                    ti.require(ValType::I64)?;
                    self.asm.mov_rr(RSI, RAX);
                    self.asm.pop_reg(RDI);
                    self.asm.call_to(self.rt.simd.vec_at);
                    return Ok(ValType::F64);
                }
                _ => {}
            }
        }

        // User function call (System V AMD64 ABI: GPRs in rdi..r9, f64s in xmm0..xmm7)
        let Some(sig) = self.fns.get(name).cloned() else {
            return Err(blyxc::diagnostics::unknown_name(
                "function",
                name,
                self.fns.keys().map(String::as_str).chain(["print!", "println!"]),
            ));
        };
        if args.len() != sig.params.len() {
            return Err(format!("argument count mismatch calling '{name}'"));
        }
        if args.len() == 1 {
            let expected = sig.params[0];
            if expected == ValType::I64 && self.try_compile_i64_into_reg(&args[0], RDI, st)? {
                // Evaluated directly into RDI with zero rax bounce!
            } else {
                let at = self.compile_expr(&args[0], st, false)?;
                at.require(expected)?;
                if expected != ValType::F64 {
                    self.asm.mov_rr(RDI, RAX);
                }
            }
        } else if !args.is_empty() {
            let mut arg_locs = Vec::with_capacity(args.len());
            let mut gpr_i = 0usize;
            let mut xmm_i = 0usize;
            let last_idx = args.len() - 1;
            for (idx, (arg, &expected)) in args.iter().zip(&sig.params).enumerate() {
                let at = self.compile_expr(arg, st, false)?;
                at.require(expected)?;
                let (is_xmm, reg) = if expected == ValType::F64 {
                    let r = xmm_i as u8;
                    xmm_i += 1;
                    (true, r)
                } else {
                    let r = ARG_REGS[gpr_i];
                    gpr_i += 1;
                    (false, r)
                };
                if idx == last_idx {
                    if is_xmm {
                        self.asm.movsd_rr(reg, 0);
                    } else {
                        self.asm.mov_rr(reg, RAX);
                    }
                } else {
                    if is_xmm {
                        self.asm.push_xmm(0);
                    } else {
                        self.asm.push_reg(RAX);
                    }
                    arg_locs.push((is_xmm, reg));
                }
            }
            for &(is_xmm, reg) in arg_locs.iter().rev() {
                if is_xmm {
                    self.asm.pop_xmm(reg);
                } else {
                    self.asm.pop_reg(reg);
                }
            }
        }
        let call_pos = self.asm.call_placeholder();
        self.call_fixups.push((call_pos, name.clone()));
        Ok(sig.ret)
    }

    /// Detect shrink-wrappable leaf base-case fast path:
    /// `fn f(p0..pk) -> i64|bool { if leaf_cond(params) { leaf_expr(params) } else { slow } }`
    /// where `leaf_cond` and `leaf_expr` use only incoming GPR param regs (0 pushes, 0 stack!).
    fn match_shrink_wrap<'a>(f: &'a FnDef) -> Option<(&'a Expr, &'a Expr, &'a Expr)> {
        if f.params.iter().any(|p| p.ty == BlyxType::F64) {
            return None;
        }
        if matches!(f.return_type, Some(BlyxType::F64)) {
            return None;
        }
        if f.body.stmts.len() != 1 {
            return None;
        }
        let Stmt::Expr(Expr::If { cond, then_branch, else_branch: Some(else_e), .. }) =
            &f.body.stmts[0]
        else {
            return None;
        };
        if then_branch.stmts.len() != 1 {
            return None;
        }
        let Stmt::Expr(then_expr) = &then_branch.stmts[0] else {
            return None;
        };
        if is_leaf_gpr_expr(cond) && is_leaf_gpr_expr(then_expr) {
            Some((cond, then_expr, else_e))
        } else {
            None
        }
    }

    /// Two-pass function compilation with 16-byte alignment, Shrink-Wrapping + TCO, and exact minimal prologues.
    fn compile_all_functions(&mut self, fns: &[OptFn]) -> Result<(), String> {
        for opt in fns {
            let f = &opt.def;
            let shrink = if self.debug.is_none() { Self::match_shrink_wrap(f) } else { None };
            let shrink_has_tco =
                shrink.is_some_and(|(_, _, else_e)| expr_has_tail_self_call(else_e, &f.name));
            let (max_regs, max_stack_slots, has_early_return, has_tail_return) =
                self.measure_function(opt, shrink.is_some(), shrink_has_tco)?;

            self.asm.align_code(16);
            let fn_start = self.asm.pos();
            self.fns.get_mut(&f.name).unwrap().code_offset = fn_start;
            if let Some(debug) = &mut self.debug {
                debug.begin(&f.name, fn_start, f.span.line);
            }

            let ret_type = ValType::from_ast(&f.return_type)?;
            let mut slow_entry_patch = None;

            // Emit shrink-wrapped leaf fast path BEFORE pushing any callee-saved registers!
            if let Some((cond, then_expr, _)) = shrink {
                let mut leaf_st = FnState::new(f.name.clone(), ret_type, 0, self.uses_rt);
                for (i, p) in f.params.iter().enumerate() {
                    let pty = ValType::from_ast(&Some(p.ty.clone()))?;
                    leaf_st.define(p.name.clone(), Storage::Reg(ARG_REGS[i]), pty, false);
                }
                let jump_slow = self.compile_jump_if_false(cond, &mut leaf_st)?;
                let then_ty = self.compile_expr(then_expr, &mut leaf_st, false)?;
                then_ty.require(ret_type)?;
                self.asm.b(0xC3); // immediate `ret` with ZERO pushes or pops!
                slow_entry_patch = Some(jump_slow);
            }

            let slow_start = self.asm.pos();
            if let Some(p) = slow_entry_patch {
                self.asm.patch_rel32(p, slow_start);
            }

            let mut st = FnState::new(f.name.clone(), ret_type, max_regs, self.uses_rt);
            let needs_frame = max_stack_slots > 0 || has_early_return || has_tail_return;
            let saved_regs = &ALLOC_REGS[..max_regs];

            if needs_frame {
                self.asm.push_reg(RBP);
                self.asm.mov_rr(RBP, RSP);
            }
            for &r in saved_regs {
                self.asm.push_reg(r);
            }
            if max_stack_slots > 0 {
                self.asm.alu_ri(5, RSP, (max_stack_slots * 8) as i32);
            }
            if needs_frame {
                st.frame_reset_disp = Some(-(((max_regs + max_stack_slots) * 8) as i32));
            }

            // Bind parameters into their allocated storages (System V ABI: GPRs & XMMs independent)
            let mut gpr_i = 0usize;
            let mut xmm_i = 0usize;
            for p in &f.params {
                let pty = ValType::from_ast(&Some(p.ty.clone()))?;
                let storage = st.alloc_storage_for(pty);
                let is_mut = opt.mut_params.contains(&p.name);
                st.define(p.name.clone(), storage, pty, is_mut);
                st.param_storages.push((storage, pty));
                if pty == ValType::F64 {
                    let Storage::Stack(disp) = storage else {
                        unreachable!();
                    };
                    self.asm.movsd_store_rbp(disp, xmm_i as u8);
                    xmm_i += 1;
                } else {
                    self.asm.store_storage(storage, ARG_REGS[gpr_i]);
                    gpr_i += 1;
                }
            }

            let body_ty = if let Some((cond, then_expr, else_e)) = shrink {
                if shrink_has_tco {
                    // Simultaneous Shrink-Wrapping + TCO: skip redundant base check on entry 0,
                    // re-check base condition cleanly on tail-recursive back-edges!
                    let skip_check = self.asm.jmp_placeholder();
                    self.asm.align_code(16);
                    st.tail_entry = Some(self.asm.pos());
                    let enter_else = self.compile_jump_if_false(cond, &mut st)?;
                    let then_ty = self.compile_expr(then_expr, &mut st, false)?;
                    then_ty.require(ret_type)?;
                    let to_epi = self.asm.jmp_placeholder();
                    st.epilogue_patches.push(to_epi);
                    let else_start = self.asm.pos();
                    self.asm.patch_rel32(skip_check, else_start);
                    self.asm.patch_rel32(enter_else, else_start);
                }
                self.compile_expr(else_e, &mut st, true)?
            } else {
                self.asm.align_code(16);
                st.tail_entry = Some(self.asm.pos());
                self.compile_block(&f.body, &mut st, true)?
            };
            body_ty.require(ret_type)?;

            let epi_pos = self.asm.pos();
            for ep in &st.epilogue_patches {
                self.asm.patch_rel32(*ep, epi_pos);
            }
            if needs_frame {
                let saved_disp = -((max_regs * 8) as i32);
                if saved_disp == 0 {
                    self.asm.mov_rr(RSP, RBP);
                } else {
                    self.asm.lea_rbp(RSP, saved_disp);
                }
            }
            for &r in saved_regs.iter().rev() {
                self.asm.pop_reg(r);
            }
            if needs_frame {
                self.asm.pop_reg(RBP);
            }
            self.asm.b(0xC3);
            if let Some(debug) = &mut self.debug {
                debug.end(self.asm.pos());
            }
        }
        Ok(())
    }

    fn measure_function(
        &self,
        opt: &OptFn,
        shrink_wrapped: bool,
        shrink_has_tco: bool,
    ) -> Result<(usize, usize, bool, bool), String> {
        let f = &opt.def;
        let mut probe = DirectCompiler::new(self.uses_rt, self.uses_float_vec, self.consts.clone());
        probe.fns = self.fns.clone();
        let ret_type = ValType::from_ast(&f.return_type)?;
        let mut st = FnState::new(f.name.clone(), ret_type, 0, self.uses_rt);
        for p in &f.params {
            let pty = ValType::from_ast(&Some(p.ty.clone()))?;
            let storage = st.alloc_storage_for(pty);
            let is_mut = opt.mut_params.contains(&p.name);
            st.define(p.name.clone(), storage, pty, is_mut);
            st.param_storages.push((storage, pty));
        }
        if !shrink_wrapped || shrink_has_tco {
            st.tail_entry = Some(0);
        }
        let body_ty = if shrink_wrapped {
            let (_, _, else_e) = Self::match_shrink_wrap(f).unwrap();
            probe.compile_expr(else_e, &mut st, true)?
        } else {
            probe.compile_block(&f.body, &mut st, true)?
        };
        body_ty.require(ret_type)?;
        Ok((st.max_regs, st.max_stack_slots, !st.epilogue_patches.is_empty(), st.has_tail_return))
    }

    fn finalize_elf(mut self) -> Result<Vec<u8>, String> {
        for (patch_pos, name) in self.call_fixups {
            let target = self
                .fns
                .get(&name)
                .ok_or_else(|| format!("unresolved function '{name}'"))?
                .code_offset;
            self.asm.patch_rel32(patch_pos, target);
        }

        // Append aligned .rodata blobs right after machine code
        let text_size = self.asm.pos();
        let mut blob_offsets = Vec::with_capacity(self.rodata_blobs.len());
        for (align, blob) in &self.rodata_blobs {
            let align = (*align).max(8);
            while self.asm.pos() % align != 0 {
                self.asm.b(0);
            }
            blob_offsets.push(self.asm.pos());
            self.asm.bytes(blob);
        }
        for (patch_pos, blob_idx) in self.rodata_fixups {
            self.asm.patch_rel32(patch_pos, blob_offsets[blob_idx]);
        }
        for (patch_pos, blob_idx) in self.simd_fixups.rodata_fixups {
            self.asm.patch_rel32(patch_pos, blob_offsets[blob_idx]);
        }

        // Compute ELF layout:
        // Segment 1: PT_LOAD (RX) [BASE_VADDR .. BASE_VADDR + CODE_OFFSET + code_len]
        // Segment 2 (if uses_float_vec): PT_LOAD (RW .bss) [bss_vaddr .. bss_vaddr + 0x1000], 0 bytes on disk!
        // Segment 3: PT_GNU_STACK (RW)
        const BASE_VADDR: u64 = 0x40_0000;
        const CODE_OFFSET: u64 = 0x1000;
        let code_len = self.asm.code.len() as u64;
        let file_size = CODE_OFFSET + code_len;
        let bss_vaddr = (BASE_VADDR + file_size + 0xFFF) & !0xFFF;
        let bss_code_off = (bss_vaddr - (BASE_VADDR + CODE_OFFSET)) as usize;

        for (patch_pos, bss_off) in self.simd_fixups.bss_fixups {
            self.asm.patch_rel32(patch_pos, bss_code_off + bss_off as usize);
        }

        let phnum: u16 = if self.uses_float_vec { 3 } else { 2 };
        let mut elf = Vec::with_capacity(file_size as usize);
        // ELF64 header (64 bytes)
        elf.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        elf.extend_from_slice(&2u16.to_le_bytes()); // ET_EXEC
        elf.extend_from_slice(&62u16.to_le_bytes()); // EM_X86_64
        elf.extend_from_slice(&1u32.to_le_bytes()); // e_version
        elf.extend_from_slice(&(BASE_VADDR + CODE_OFFSET).to_le_bytes()); // e_entry
        elf.extend_from_slice(&64u64.to_le_bytes()); // e_phoff
        elf.extend_from_slice(&0u64.to_le_bytes()); // e_shoff
        elf.extend_from_slice(&0u32.to_le_bytes()); // e_flags
        elf.extend_from_slice(&64u16.to_le_bytes()); // e_ehsize
        elf.extend_from_slice(&56u16.to_le_bytes()); // e_phentsize
        elf.extend_from_slice(&phnum.to_le_bytes());
        elf.extend_from_slice(&0u16.to_le_bytes());
        elf.extend_from_slice(&0u16.to_le_bytes());
        elf.extend_from_slice(&0u16.to_le_bytes());

        // Program Header 1: PT_LOAD (RX)
        elf.extend_from_slice(&1u32.to_le_bytes());
        elf.extend_from_slice(&5u32.to_le_bytes()); // PF_R | PF_X
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&BASE_VADDR.to_le_bytes());
        elf.extend_from_slice(&BASE_VADDR.to_le_bytes());
        elf.extend_from_slice(&file_size.to_le_bytes());
        elf.extend_from_slice(&file_size.to_le_bytes());
        elf.extend_from_slice(&0x1000u64.to_le_bytes());

        // Program Header 2 (optional): PT_LOAD (RW zero-initialized .bss, 0 bytes in file!)
        if self.uses_float_vec {
            elf.extend_from_slice(&1u32.to_le_bytes()); // PT_LOAD
            elf.extend_from_slice(&6u32.to_le_bytes()); // PF_R | PF_W
            elf.extend_from_slice(&0u64.to_le_bytes()); // p_offset = 0 (aligned to 0x1000)
            elf.extend_from_slice(&bss_vaddr.to_le_bytes());
            elf.extend_from_slice(&bss_vaddr.to_le_bytes());
            elf.extend_from_slice(&0u64.to_le_bytes()); // p_filesz = 0!
            elf.extend_from_slice(&0x1000u64.to_le_bytes()); // p_memsz = 4096
            elf.extend_from_slice(&0x1000u64.to_le_bytes());
        }

        // Last Program Header: PT_GNU_STACK (RW, non-executable stack)
        elf.extend_from_slice(&0x6474_E551u32.to_le_bytes());
        elf.extend_from_slice(&6u32.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&16u64.to_le_bytes());

        elf.resize(CODE_OFFSET as usize, 0);
        elf.extend_from_slice(&self.asm.code);
        if let Some(debug) = self.debug {
            debug.append(&mut elf, BASE_VADDR + CODE_OFFSET, CODE_OFFSET, text_size)?;
        }
        Ok(elf)
    }
}

fn cmp_cc(op: BinOp) -> u8 {
    match op {
        BinOp::Eq => CC_E,
        BinOp::Ne => CC_NE,
        BinOp::Lt => CC_L,
        BinOp::Le => CC_LE,
        BinOp::Gt => CC_G,
        BinOp::Ge => CC_GE,
        _ => unreachable!(),
    }
}

fn f64_binop_code(op: BinOp) -> Result<u8, String> {
    match op {
        BinOp::Add => Ok(0x58),
        BinOp::Sub => Ok(0x5C),
        BinOp::Mul => Ok(0x59),
        BinOp::Div => Ok(0x5E),
        other => Err(format!("unsupported floating-point operator {other:?}")),
    }
}

/// True iff `e` cannot mutate local variable `var_name` (function calls in Blyx cannot alias locals!).
fn no_assign_to(e: &Expr, var_name: &str) -> bool {
    match e {
        Expr::Literal(..) | Expr::Ident(..) => true,
        Expr::TupleLit(xs, _) | Expr::ArrayLit(xs, _) | Expr::Call(_, xs, _) => {
            xs.iter().all(|x| no_assign_to(x, var_name))
        }
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => no_assign_to(x, var_name),
        Expr::Binary(_, a, b, _) => no_assign_to(a, var_name) && no_assign_to(b, var_name),
        Expr::Assign { target, value, .. } | Expr::AssignOp { target, value, .. } => {
            let hits = matches!(target.as_ref(), Expr::Ident(n, _) if n == var_name);
            !hits && no_assign_to(value, var_name)
        }
        Expr::Block(b) => no_assign_to_block(b, var_name),
        Expr::If { cond, then_branch, else_branch, .. } => {
            no_assign_to(cond, var_name)
                && no_assign_to_block(then_branch, var_name)
                && else_branch.as_ref().is_none_or(|eb| no_assign_to(eb, var_name))
        }
        _ => false,
    }
}

fn no_assign_to_block(b: &Block, var_name: &str) -> bool {
    b.stmts.iter().all(|s| match s {
        Stmt::Let { value, .. } => value.as_ref().is_none_or(|v| no_assign_to(v, var_name)),
        Stmt::Expr(e) | Stmt::Semi(e) => no_assign_to(e, var_name),
        _ => false,
    })
}

fn expr_has_tail_self_call(e: &Expr, fn_name: &str) -> bool {
    match e {
        Expr::Call(callee, _, _) => matches!(callee.as_ref(), Expr::Ident(n, _) if n == fn_name),
        Expr::Block(b) => block_has_tail_self_call(b, fn_name),
        Expr::If { then_branch, else_branch, .. } => {
            block_has_tail_self_call(then_branch, fn_name)
                || else_branch.as_ref().is_some_and(|eb| expr_has_tail_self_call(eb, fn_name))
        }
        Expr::Match { arms, .. } => arms.iter().any(|a| expr_has_tail_self_call(&a.body, fn_name)),
        _ => false,
    }
}

fn block_has_tail_self_call(b: &Block, fn_name: &str) -> bool {
    if b.stmts
        .iter()
        .any(|s| matches!(s, Stmt::Return(Some(e), _) if expr_has_tail_self_call(e, fn_name)))
    {
        return true;
    }
    match b.stmts.last() {
        Some(Stmt::Expr(e)) => expr_has_tail_self_call(e, fn_name),
        _ => false,
    }
}

/// Check if an expression is a pure GPR-only leaf expression safe to emit before callee-saved pushes.
fn is_leaf_gpr_expr(e: &Expr) -> bool {
    match e {
        Expr::Literal(Lit::Int(_) | Lit::Bool(_), _) | Expr::Ident(..) => true,
        Expr::Neg(x, _) | Expr::Unary(UnOp::Neg | UnOp::Not, x, _) => is_leaf_gpr_expr(x),
        Expr::Binary(op, a, b, _)
            if !matches!(op, BinOp::And | BinOp::Or)
                && is_leaf_gpr_expr(a)
                && is_leaf_gpr_expr(b) =>
        {
            // Keep leaf check super-fast: avoid pushing intermediate stack values on binary expressions
            matches!(b.as_ref(), Expr::Literal(..) | Expr::Ident(..))
        }
        _ => false,
    }
}

/// Match `loop { prefix...; if cond { break opt; } }` for 1-branch inverted loop exit.
fn match_tail_if_break(body: &Block) -> Option<(&[Stmt], &Expr, &Option<Expr>)> {
    let last = body.stmts.last()?;
    let if_expr = match last {
        Stmt::Semi(e) | Stmt::Expr(e) => e,
        _ => return None,
    };
    let Expr::If { cond, then_branch, else_branch: None, .. } = if_expr else {
        return None;
    };
    if then_branch.stmts.len() != 1 {
        return None;
    }
    let Stmt::Break(opt, _) = &then_branch.stmts[0] else {
        return None;
    };
    Some((&body.stmts[..body.stmts.len() - 1], cond, opt))
}

/// True iff `break`/`continue` targeting this loop occurs inside an expression that may have
/// pending stack pushes (binary/call/assign-op/array-lit). If false, the loop needs NO `sp_slot`!
fn loop_needs_sp_slot(body: &Block, cond: Option<&Expr>) -> bool {
    if let Some(c) = cond {
        if expr_has_loop_ctrl(c, true) {
            return true;
        }
    }
    block_has_nested_loop_ctrl(body, false)
}

fn block_has_nested_loop_ctrl(b: &Block, pushed: bool) -> bool {
    b.stmts.iter().any(|s| match s {
        Stmt::Break(opt, _) => {
            pushed || opt.as_ref().is_some_and(|e| expr_has_loop_ctrl(e, pushed))
        }
        Stmt::Continue(_) => pushed,
        Stmt::Let { value, .. } => value.as_ref().is_some_and(|e| expr_has_loop_ctrl(e, pushed)),
        Stmt::Expr(e) | Stmt::Semi(e) => expr_has_loop_ctrl(e, pushed),
        Stmt::Return(opt, _) => opt.as_ref().is_some_and(|e| expr_has_loop_ctrl(e, pushed)),
        Stmt::Item(_) => false,
    })
}

fn expr_has_loop_ctrl(e: &Expr, pushed: bool) -> bool {
    match e {
        Expr::Block(b) => block_has_nested_loop_ctrl(b, pushed),
        Expr::If { cond, then_branch, else_branch, .. } => {
            expr_has_loop_ctrl(cond, pushed)
                || block_has_nested_loop_ctrl(then_branch, pushed)
                || else_branch.as_ref().is_some_and(|eb| expr_has_loop_ctrl(eb, pushed))
        }
        Expr::Match { expr, arms, .. } => {
            expr_has_loop_ctrl(expr, pushed)
                || arms.iter().any(|a| {
                    a.guard.as_ref().is_some_and(|g| expr_has_loop_ctrl(g, pushed))
                        || expr_has_loop_ctrl(&a.body, pushed)
                })
        }
        // Inner loops capture their own break/continue, so don't recurse into their bodies!
        Expr::While { cond, .. } => expr_has_loop_ctrl(cond, pushed),
        Expr::For { start, end, .. } => {
            expr_has_loop_ctrl(start, pushed) || expr_has_loop_ctrl(end, pushed)
        }
        Expr::Loop { .. } => false,
        // Expressions that push onto RSP before evaluating sub-expressions:
        Expr::Binary(_, a, b, _) => expr_has_loop_ctrl(a, pushed) || expr_has_loop_ctrl(b, true),
        Expr::Call(_, args, _) | Expr::ArrayLit(args, _) | Expr::TupleLit(args, _) => {
            args.iter().any(|a| expr_has_loop_ctrl(a, true))
        }
        Expr::Assign { value, .. } => expr_has_loop_ctrl(value, pushed),
        Expr::AssignOp { value, .. } => expr_has_loop_ctrl(value, true),
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => expr_has_loop_ctrl(x, pushed),
        _ => false,
    }
}

fn file_uses_float_or_vec(fns: &[OptFn]) -> bool {
    fns.iter().any(|o| {
        let f = &o.def;
        f.params.iter().any(|p| {
            matches!(p.ty, BlyxType::F64) || matches!(&p.ty, BlyxType::Named(n, _) if n == "vector")
        }) || matches!(f.return_type, Some(BlyxType::F64))
            || matches!(&f.return_type, Some(BlyxType::Named(n, _)) if n == "vector")
            || block_uses_float_or_vec(&f.body)
    })
}

fn block_uses_float_or_vec(b: &Block) -> bool {
    b.stmts.iter().any(|s| match s {
        Stmt::Let { ty, value, .. } => {
            matches!(ty, Some(BlyxType::F64))
                || matches!(ty, Some(BlyxType::Named(n, _)) if n == "vector")
                || value.as_ref().is_some_and(expr_uses_float_or_vec)
        }
        Stmt::Expr(e) | Stmt::Semi(e) => expr_uses_float_or_vec(e),
        Stmt::Return(Some(e), _) | Stmt::Break(Some(e), _) => expr_uses_float_or_vec(e),
        _ => false,
    })
}

fn expr_uses_float_or_vec(e: &Expr) -> bool {
    match e {
        Expr::Literal(Lit::Float(_), _) | Expr::ArrayLit(..) => true,
        Expr::Call(callee, args, _) => {
            let is_vec_fn = matches!(
                callee.as_ref(),
                Expr::Ident(n, _)
                    if matches!(
                        n.as_str(),
                        "sum"
                            | "dot"
                            | "squared_distance"
                            | "cosine_similarity"
                            | "vec_norm"
                            | "vec_len"
                            | "vec_add"
                            | "vec_sub"
                            | "vec_scale"
                            | "at"
                    )
            );
            is_vec_fn || args.iter().any(expr_uses_float_or_vec)
        }
        Expr::Block(b) | Expr::Loop { body: b, .. } => block_uses_float_or_vec(b),
        Expr::If { cond, then_branch, else_branch, .. } => {
            expr_uses_float_or_vec(cond)
                || block_uses_float_or_vec(then_branch)
                || else_branch.as_ref().is_some_and(|eb| expr_uses_float_or_vec(eb))
        }
        Expr::While { cond, body, .. } => {
            expr_uses_float_or_vec(cond) || block_uses_float_or_vec(body)
        }
        Expr::For { start, end, body, .. } => {
            expr_uses_float_or_vec(start)
                || expr_uses_float_or_vec(end)
                || block_uses_float_or_vec(body)
        }
        Expr::Match { expr, arms, .. } => {
            expr_uses_float_or_vec(expr)
                || arms.iter().any(|a| {
                    a.guard.as_ref().is_some_and(expr_uses_float_or_vec)
                        || expr_uses_float_or_vec(&a.body)
                })
        }
        Expr::Binary(_, a, b, _) => expr_uses_float_or_vec(a) || expr_uses_float_or_vec(b),
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => expr_uses_float_or_vec(x),
        Expr::Assign { value, .. } | Expr::AssignOp { value, .. } => expr_uses_float_or_vec(value),
        _ => false,
    }
}

/// Attempt to compile `file` directly into a standalone Linux x86-64 ELF64 binary.
/// Returns `Err(reason)` if the program uses features outside the direct subset
/// (e.g., external modules or host CLI/FS/buffer modules).
pub fn try_build_elf(file: &BlyxFile, output: &Path, source: Option<&Path>) -> Result<(), String> {
    let mut raw_fns: Vec<&FnDef> = Vec::new();
    let mut uses_rt = false;
    let mut has_main = false;

    let consts = blyxc::vm::collect_consts(file)?;
    for item in &file.items {
        match item {
            Item::Fn(f) | Item::Function(f) if !f.is_async && f.generics.is_empty() => {
                let gpr_params = f.params.iter().filter(|p| p.ty != BlyxType::F64).count();
                let xmm_params = f.params.iter().filter(|p| p.ty == BlyxType::F64).count();
                if gpr_params > ARG_REGS.len() || xmm_params > 8 {
                    return Err("parameter count exceeds register ABI in direct backend".into());
                }
                if f.name == "main" {
                    if !f.params.is_empty() || !matches!(f.return_type, None | Some(BlyxType::Unit))
                    {
                        return Err("main() must take 0 arguments and return unit".into());
                    }
                    has_main = true;
                }
                raw_fns.push(f);
            }
            Item::Const(_) => {}
            Item::Use(u) if u.path == "std::rt" => {
                uses_rt = true;
            }
            _ => return Err("program uses imports or items outside the direct subset".into()),
        }
    }
    if !has_main {
        return Err("direct build requires fn main()".into());
    }

    // Run general-purpose AST optimizer (small-fn inlining, TRL, algebraic simplification)
    let opt_fns = if source.is_some() {
        raw_fns.iter().map(|f| OptFn { def: (**f).clone(), mut_params: HashSet::new() }).collect()
    } else {
        direct_opt::optimize_functions(&raw_fns)
    };
    let uses_float_vec = file_uses_float_or_vec(&opt_fns)
        || consts.values().any(|v| matches!(v, blyxc::vm::ConstValue::Float(_)));

    let mut compiler = DirectCompiler::new(uses_rt, uses_float_vec, consts);
    compiler.debug = source.map(SourceMap::new);
    let mut seen = HashSet::new();
    for opt in &opt_fns {
        let f = &opt.def;
        if !seen.insert(f.name.clone()) {
            return Err(format!("duplicate function '{}'", f.name));
        }
        let mut params = Vec::with_capacity(f.params.len());
        for p in &f.params {
            params.push(ValType::from_ast(&Some(p.ty.clone()))?);
        }
        let ret = ValType::from_ast(&f.return_type)?;
        compiler.fns.insert(f.name.clone(), FnSig { params, ret, code_offset: 0 });
    }

    compiler.emit_runtime();
    compiler.compile_all_functions(&opt_fns)?;
    let elf = compiler.finalize_elf()?;

    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let temp = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let exe_tmp = temp.path().join("program");
    fs::write(&exe_tmp, &elf).map_err(|e| format!("cannot write direct executable: {e}"))?;
    #[cfg(unix)]
    fs::set_permissions(&exe_tmp, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("cannot chmod executable: {e}"))?;
    crate::build_cache::install_executable(&exe_tmp, output)
}
