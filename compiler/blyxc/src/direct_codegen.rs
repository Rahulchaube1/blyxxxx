//! Optimizing direct x86-64 Linux ELF64 machine-code compiler for Blyx.
//!
//! Compiles Blyx AST directly to a standalone, zero-libc, ~4.5 KiB ELF64
//! executable in sub-millisecond time without invoking `rustc` or an external
//! linker.
//!
//! Codegen optimizations:
//! - System V register calling convention (`rdi`, `rsi`, `rdx`, `rcx`, `r8`, `r9`)
//! - Hardware callee-saved register allocation (`rbx`, `r12`..`r15`) for params & locals
//! - Lexical slot reuse for stack-allocated locals beyond 5 registers
//! - Compile-time constant folding & dead-branch elimination
//! - Direct x86-64 immediate ALU operands (`add/sub/cmp/and/or/xor/imul reg, imm`)
//! - Macro-fused `cmp + jcc` conditional branches (no `setcc`/`movzx`/`test` round-trip)
//! - Single-syscall bulk `write(1, ptr, len)` for `print!`/`println!`
//! - Direct `clock_gettime(CLOCK_MONOTONIC)` syscall for `clock_ns()`
//! - Full checked `i64` arithmetic overflow, div-by-zero, and shift-range (0..=63) traps

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use blyx_ast::{BinOp, Block, BlyxFile, BlyxType, Expr, FnDef, Item, Lit, Pattern, Stmt, UnOp};
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

// x86-64 register numbers
const RAX: u8 = 0;
const RCX: u8 = 1;
const RDX: u8 = 2;
const RBX: u8 = 3;
const RSP: u8 = 4;
const RBP: u8 = 5;
const RSI: u8 = 6;
const RDI: u8 = 7;
const R8: u8 = 8;
const R9: u8 = 9;
const R10: u8 = 10;
const R12: u8 = 12;
const R13: u8 = 13;
const R14: u8 = 14;
const R15: u8 = 15;

const ARG_REGS: [u8; 6] = [RDI, RSI, RDX, RCX, R8, R9];
const ALLOC_REGS: [u8; 5] = [RBX, R12, R13, R14, R15];

// Condition codes for x86-64 Jcc (0x0F 0x80 + cc) and SETcc (0x0F 0x90 + cc)
const CC_O: u8 = 0x0; // overflow
const CC_NO: u8 = 0x1; // no overflow
const CC_AE: u8 = 0x3; // unsigned >=
const CC_E: u8 = 0x4; // ==
const CC_NE: u8 = 0x5; // !=
const CC_NS: u8 = 0x9; // non-negative
const CC_L: u8 = 0xC; // signed <
const CC_GE: u8 = 0xD; // signed >=
const CC_LE: u8 = 0xE; // signed <=
const CC_G: u8 = 0xF; // signed >

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValType {
    Unit,
    I64,
    Bool,
    Str,
    Never,
}

impl ValType {
    fn from_ast(ty: &Option<BlyxType>) -> Result<Self, String> {
        match ty {
            None | Some(BlyxType::Unit) => Ok(ValType::Unit),
            Some(BlyxType::I64) => Ok(ValType::I64),
            Some(BlyxType::Bool) => Ok(ValType::Bool),
            Some(BlyxType::Str | BlyxType::String) => Ok(ValType::Str),
            Some(other) => Err(format!("type {other:?} requires the full native backend")),
        }
    }

    fn require(self, expected: ValType) -> Result<(), String> {
        if self == expected || self == ValType::Never || expected == ValType::Never {
            Ok(())
        } else {
            Err(format!("type mismatch: expected {expected:?}, got {self:?}"))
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
    sp_slot: i32,
    continue_target: Option<usize>,
    continue_patches: Vec<usize>,
    break_patches: Vec<usize>,
}

struct X64Asm {
    code: Vec<u8>,
}

impl X64Asm {
    fn new() -> Self {
        Self { code: Vec::with_capacity(4096) }
    }

    #[inline]
    fn pos(&self) -> usize {
        self.code.len()
    }

    #[inline]
    fn b(&mut self, byte: u8) {
        self.code.push(byte);
    }

    #[inline]
    fn bytes(&mut self, slice: &[u8]) {
        self.code.extend_from_slice(slice);
    }

    #[inline]
    fn u32(&mut self, v: u32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    fn i32(&mut self, v: i32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    fn i64(&mut self, v: i64) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    fn rex(w: bool, reg: u8, rm: u8) -> u8 {
        0x40 | (if w { 8 } else { 0 }) | (((reg >> 3) & 1) << 2) | ((rm >> 3) & 1)
    }

    #[inline]
    fn modrm(m: u8, reg: u8, rm: u8) -> u8 {
        ((m & 3) << 6) | ((reg & 7) << 3) | (rm & 7)
    }

    fn patch_rel32(&mut self, patch_pos: usize, target: usize) {
        let rel = (target as isize - (patch_pos as isize + 4)) as i32;
        self.code[patch_pos..patch_pos + 4].copy_from_slice(&rel.to_le_bytes());
    }

    fn lea_rbp(&mut self, dst: u8, disp: i32) {
        self.b(Self::rex(true, dst, RBP));
        self.b(0x8D);
        self.emit_rbp_modrm(dst, disp);
    }

    fn push_reg(&mut self, r: u8) {
        if r >= 8 {
            self.b(0x41);
        }
        self.b(0x50 + (r & 7));
    }

    fn pop_reg(&mut self, r: u8) {
        if r >= 8 {
            self.b(0x41);
        }
        self.b(0x58 + (r & 7));
    }

    fn mov_rr(&mut self, dst: u8, src: u8) {
        if dst == src {
            return;
        }
        self.b(Self::rex(true, src, dst));
        self.b(0x89);
        self.b(Self::modrm(3, src, dst));
    }

    fn mov_ri(&mut self, dst: u8, imm: i64) {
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

    fn emit_rbp_modrm(&mut self, reg: u8, disp: i32) {
        if (-128..=127).contains(&disp) {
            self.b(Self::modrm(1, reg, RBP));
            self.b(disp as i8 as u8);
        } else {
            self.b(Self::modrm(2, reg, RBP));
            self.i32(disp);
        }
    }

    fn load_rbp(&mut self, dst: u8, disp: i32) {
        self.b(Self::rex(true, dst, RBP));
        self.b(0x8B);
        self.emit_rbp_modrm(dst, disp);
    }

    fn store_rbp(&mut self, disp: i32, src: u8) {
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
    fn alu_rr(&mut self, opcode: u8, dst: u8, src: u8) {
        self.b(Self::rex(true, src, dst));
        self.b(opcode);
        self.b(Self::modrm(3, src, dst));
    }

    /// `dst op= imm` (fits in i32) for subop: `0=add, 1=or, 4=and, 5=sub, 6=xor, 7=cmp`
    fn alu_ri(&mut self, subop: u8, dst: u8, imm: i32) {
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
    fn alu_rm_rbp(&mut self, opcode: u8, dst: u8, disp: i32) {
        self.b(Self::rex(true, dst, RBP));
        self.b(opcode);
        self.emit_rbp_modrm(dst, disp);
    }

    fn imul_rr(&mut self, dst: u8, src: u8) {
        self.b(Self::rex(true, dst, src));
        self.b(0x0F);
        self.b(0xAF);
        self.b(Self::modrm(3, dst, src));
    }

    fn imul_rri(&mut self, dst: u8, src: u8, imm: i32) {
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

    fn shift_ri(&mut self, subop: u8, dst: u8, count: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xC1);
        self.b(Self::modrm(3, subop, dst));
        self.b(count);
    }

    fn shift_cl(&mut self, subop: u8, dst: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xD3);
        self.b(Self::modrm(3, subop, dst));
    }

    fn inc_r(&mut self, dst: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xFF);
        self.b(Self::modrm(3, 0, dst));
    }

    fn dec_r(&mut self, dst: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xFF);
        self.b(Self::modrm(3, 1, dst));
    }

    fn neg_r(&mut self, dst: u8) {
        self.b(Self::rex(true, 0, dst));
        self.b(0xF7);
        self.b(Self::modrm(3, 3, dst));
    }

    fn test_rr(&mut self, a: u8, b: u8) {
        self.b(Self::rex(true, b, a));
        self.b(0x85);
        self.b(Self::modrm(3, b, a));
    }

    fn setcc_al(&mut self, cc: u8) {
        self.b(0x0F);
        self.b(0x90 + cc);
        self.b(0xC0);
        // movzx rax, al
        self.bytes(&[0x48, 0x0F, 0xB6, 0xC0]);
    }

    fn jmp_placeholder(&mut self) -> usize {
        self.b(0xE9);
        let p = self.pos();
        self.u32(0);
        p
    }

    fn jcc_placeholder(&mut self, cc: u8) -> usize {
        self.b(0x0F);
        self.b(0x80 + cc);
        let p = self.pos();
        self.u32(0);
        p
    }

    fn call_placeholder(&mut self) -> usize {
        self.b(0xE8);
        let p = self.pos();
        self.u32(0);
        p
    }

    fn jmp_to(&mut self, target: usize) {
        let p = self.jmp_placeholder();
        self.patch_rel32(p, target);
    }

    fn jcc_to(&mut self, cc: u8, target: usize) {
        let p = self.jcc_placeholder(cc);
        self.patch_rel32(p, target);
    }

    fn call_to(&mut self, target: usize) {
        let p = self.call_placeholder();
        self.patch_rel32(p, target);
    }

    fn lea_rip_placeholder(&mut self, dst: u8) -> usize {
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
}

struct DirectCompiler {
    asm: X64Asm,
    rt: RuntimeSyms,
    fns: HashMap<String, FnSig>,
    call_fixups: Vec<(usize, String)>,
    rodata_blobs: Vec<Vec<u8>>,
    rodata_fixups: Vec<(usize, usize)>, // (rip_disp_pos, blob_idx)
    uses_rt: bool,
}

struct FnState {
    ret_type: ValType,
    scopes: Vec<Vec<LocalVar>>,
    next_reg: usize,
    max_regs: usize,
    reg_save_slots: usize,
    available_regs: usize,
    next_stack_slot: usize,
    max_stack_slots: usize,
    loops: Vec<LoopState>,
    epilogue_patches: Vec<usize>,
}

impl FnState {
    fn new(ret_type: ValType, reg_save_slots: usize, uses_rt: bool) -> Self {
        Self {
            ret_type,
            scopes: vec![Vec::new()],
            next_reg: 0,
            max_regs: 0,
            reg_save_slots,
            available_regs: ALLOC_REGS.len() - usize::from(uses_rt),
            next_stack_slot: 0,
            max_stack_slots: 0,
            loops: Vec::new(),
            epilogue_patches: Vec::new(),
        }
    }

    fn alloc_storage(&mut self) -> Storage {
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
}

#[derive(Clone, Copy)]
enum Const {
    Int(i64),
    Bool(bool),
}

impl DirectCompiler {
    fn new(uses_rt: bool) -> Self {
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
            },
            fns: HashMap::new(),
            call_fixups: Vec::new(),
            rodata_blobs: Vec::new(),
            rodata_fixups: Vec::new(),
            uses_rt,
        }
    }

    fn intern_string_obj(&mut self, s: &str) -> usize {
        let mut blob = Vec::with_capacity(8 + s.len());
        blob.extend_from_slice(&(s.len() as u64).to_le_bytes());
        blob.extend_from_slice(s.as_bytes());
        let idx = self.rodata_blobs.len();
        self.rodata_blobs.push(blob);
        idx
    }

    fn emit_runtime(&mut self) {
        // Entry trampoline: call main; mov edi, 0; mov eax, 60; syscall
        if self.uses_rt {
            // R15 holds the first monotonic clock reading across Blyx calls.
            self.asm.mov_ri(R15, 0);
        }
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
        // Clobbers: rax, rdi, rsi, rdx, rcx, r11.
        self.rt.write_all = self.asm.pos();
        self.asm.test_rr(RDX, RDX);
        let done = self.asm.jcc_placeholder(CC_E);
        let loop_top = self.asm.pos();
        self.asm.mov_ri(RDI, 1);
        self.asm.mov_ri(RAX, 1);
        self.asm.bytes(&[0x0F, 0x05]); // syscall write(1, rsi, rdx)
        // Check -EINTR (-4)
        self.asm.alu_ri(7, RAX, -4);
        self.asm.jcc_to(CC_E, loop_top);
        // If rax <= 0 -> trap
        self.asm.test_rr(RAX, RAX);
        self.asm.jcc_to(CC_LE, self.rt.trap);
        // rsi += rax; rdx -= rax; if rdx > 0 goto loop_top
        self.asm.alu_rr(0x01, RSI, RAX);
        self.asm.alu_rr(0x29, RDX, RAX);
        self.asm.jcc_to(CC_NE, loop_top);
        let end_write = self.asm.pos();
        self.asm.patch_rel32(done, end_write);
        self.asm.b(0xC3); // ret

        // print_int(rdi = value, rsi = newline_flag): formats into 32-byte stack buffer, 1 write syscall!
        self.rt.print_int = self.asm.pos();
        // sub rsp, 32
        self.asm.alu_ri(5, RSP, 32);
        // r8 = end pointer (rsp + 32), r9 = cursor
        self.asm.bytes(&[0x4C, 0x8D, 0x44, 0x24, 32]); // lea r8, [rsp + 32]
        self.asm.mov_rr(R9, R8);
        // if rsi != 0: dec r9; mov byte [r9], '\n'
        self.asm.test_rr(RSI, RSI);
        let no_nl = self.asm.jcc_placeholder(CC_E);
        self.asm.dec_r(R9);
        self.asm.bytes(&[0x41, 0xC6, 0x01, 0x0A]); // mov byte ptr [r9], 10
        let after_nl = self.asm.pos();
        self.asm.patch_rel32(no_nl, after_nl);
        // r10 = sign bit (rdi < 0), rax = unsigned magnitude
        self.asm.mov_rr(R10, RDI);
        self.asm.mov_rr(RAX, RDI);
        self.asm.test_rr(RAX, RAX);
        let non_neg = self.asm.jcc_placeholder(CC_NS);
        self.asm.neg_r(RAX); // works for i64::MIN too as unsigned 2^63!
        let pos_lbl = self.asm.pos();
        self.asm.patch_rel32(non_neg, pos_lbl);
        // rcx = 10
        self.asm.mov_ri(RCX, 10);
        let digit_loop = self.asm.pos();
        // xor edx, edx; div rcx (unsigned 64-bit divide: rax = q, rdx = r)
        self.asm.bytes(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]);
        // add dl, '0'; dec r9; mov [r9], dl
        self.asm.bytes(&[0x80, 0xC2, 0x30]);
        self.asm.dec_r(R9);
        self.asm.bytes(&[0x41, 0x88, 0x11]); // mov byte ptr [r9], dl
        self.asm.test_rr(RAX, RAX);
        self.asm.jcc_to(CC_NE, digit_loop);
        // if r10 < 0: dec r9; mov byte [r9], '-'
        self.asm.test_rr(R10, R10);
        let no_minus = self.asm.jcc_placeholder(CC_NS);
        self.asm.dec_r(R9);
        self.asm.bytes(&[0x41, 0xC6, 0x01, 0x2D]); // mov byte ptr [r9], '-'
        let emit_int = self.asm.pos();
        self.asm.patch_rel32(no_minus, emit_int);
        // rsi = r9, rdx = r8 - r9
        self.asm.mov_rr(RSI, R9);
        self.asm.mov_rr(RDX, R8);
        self.asm.alu_rr(0x29, RDX, R9);
        self.asm.call_to(self.rt.write_all);
        // add rsp, 32; ret
        self.asm.alu_ri(0, RSP, 32);
        self.asm.b(0xC3);

        // print_str(rdi = str_obj_ptr, rsi = newline_flag): bulk write in 1 (or 2 if nl) syscall
        self.rt.print_str = self.asm.pos();
        self.asm.push_reg(RSI); // save newline_flag
        // rdx = [rdi], rsi = rdi + 8
        self.asm.bytes(&[0x48, 0x8B, 0x17]); // mov rdx, [rdi]
        self.asm.bytes(&[0x48, 0x8D, 0x77, 0x08]); // lea rsi, [rdi + 8]
        self.asm.call_to(self.rt.write_all);
        self.asm.pop_reg(RAX);
        self.asm.test_rr(RAX, RAX);
        let str_no_nl = self.asm.jcc_placeholder(CC_E);
        // push 10; mov rsi, rsp; mov edx, 1; call write_all; add rsp, 8
        self.asm.bytes(&[0x6A, 0x0A]);
        self.asm.mov_rr(RSI, RSP);
        self.asm.mov_ri(RDX, 1);
        self.asm.call_to(self.rt.write_all);
        self.asm.alu_ri(0, RSP, 8);
        let str_done = self.asm.pos();
        self.asm.patch_rel32(str_no_nl, str_done);
        self.asm.b(0xC3);

        // print_bool(rdi = bool, rsi = newline_flag): single write syscall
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
        // rdx = [rdi], rsi = rdi + 8; jmp write_all (tail call!)
        self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
        self.asm.jmp_to(self.rt.write_all);

        // str_eq(rdi = a, rsi = b) -> rax (0 or 1)
        self.rt.str_eq = self.asm.pos();
        // mov rcx, [rdi]; cmp rcx, [rsi]; jne unequal
        self.asm.bytes(&[0x48, 0x8B, 0x0F, 0x48, 0x3B, 0x0E]);
        let unequal = self.asm.jcc_placeholder(CC_NE);
        // lea rdi, [rdi+8]; lea rsi, [rsi+8]; cld; repe cmpsb; sete al; movzx rax, al; ret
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
    }

    fn emit_timers(&mut self) {
        // Linux x86-64 clock_gettime(CLOCK_MONOTONIC, &timespec).
        self.rt.clock_ns = self.asm.pos();
        self.asm.alu_ri(5, RSP, 16); // sub rsp, 16
        self.asm.mov_ri(RDI, 1); // CLOCK_MONOTONIC
        self.asm.mov_rr(RSI, RSP);
        self.asm.mov_ri(RAX, 228); // SYS_clock_gettime
        self.asm.bytes(&[0x0F, 0x05]);
        self.asm.test_rr(RAX, RAX);
        self.asm.jcc_to(CC_NE, self.rt.trap);
        // mov rax, [rsp]; imul rax, rax, 1_000_000_000; add rax, [rsp+8]; add rsp, 16; ret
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

        // RAX seconds and RDX nanoseconds form a Linux timespec. An
        // interrupted nanosleep writes its remaining time back to this buffer.
        let nanosleep = self.asm.pos();
        self.asm.push_reg(RDX);
        self.asm.push_reg(RAX);
        let retry = self.asm.pos();
        self.asm.mov_rr(RDI, RSP);
        self.asm.mov_rr(RSI, RSP);
        self.asm.mov_ri(RAX, 35); // SYS_nanosleep
        self.asm.bytes(&[0x0F, 0x05]);
        self.asm.alu_ri(7, RAX, -4); // -EINTR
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
        self.asm.bytes(&[0x48, 0xF7, 0xF1]); // div rcx; quotient RAX, remainder RDX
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
        self.asm.push_reg(RAX); // Preserve slack at entry for the return value.
        self.asm.mov_ri(RDX, 0);
        self.asm.mov_ri(RCX, 1_000_000_000);
        self.asm.bytes(&[0x48, 0xF7, 0xF1]); // div rcx
        self.asm.call_to(nanosleep);
        self.asm.pop_reg(RAX);
        self.asm.patch_rel32(expired, self.asm.pos());
        self.asm.b(0xC3);
    }

    fn eval_const(expr: &Expr) -> Option<Const> {
        match expr {
            Expr::Literal(Lit::Int(v), _) => i64::try_from(*v).ok().map(Const::Int),
            Expr::Literal(Lit::Bool(b), _) => Some(Const::Bool(*b)),
            Expr::Neg(inner, _) => match inner.as_ref() {
                Expr::Literal(Lit::Int(v), _) if *v == (1u64 << 63) => Some(Const::Int(i64::MIN)),
                _ => match Self::eval_const(inner)? {
                    Const::Int(n) => n.checked_neg().map(Const::Int),
                    _ => None,
                },
            },
            Expr::Unary(UnOp::Not, inner, _) => match Self::eval_const(inner)? {
                Const::Bool(b) => Some(Const::Bool(!b)),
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

    fn compile_block(&mut self, block: &Block, st: &mut FnState) -> Result<ValType, String> {
        let saved_reg = st.next_reg;
        let saved_slot = st.next_stack_slot;
        st.scopes.push(Vec::new());
        let mut last_ty = ValType::Unit;
        let mut falls = true;
        let last_idx = block.stmts.len().saturating_sub(1);
        for (i, stmt) in block.stmts.iter().enumerate() {
            let keep = i == last_idx;
            let ty = self.compile_stmt(stmt, st, keep)?;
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
    ) -> Result<ValType, String> {
        match stmt {
            Stmt::Let { name, is_mut, ty, value, .. } => {
                let Some(expr) = value else {
                    return Err("direct build requires initialized let bindings".into());
                };
                let val_ty = self.compile_expr(expr, st)?;
                if let Some(ann) = ty {
                    let ann_ty = ValType::from_ast(&Some(ann.clone()))?;
                    val_ty.require(ann_ty)?;
                }
                let storage = st.alloc_storage();
                self.asm.store_storage(storage, RAX);
                st.define(name.clone(), storage, val_ty, *is_mut);
                Ok(ValType::Unit)
            }
            Stmt::Expr(expr) => {
                let ty = self.compile_expr(expr, st)?;
                if keep {
                    Ok(ty)
                } else {
                    Ok(if ty == ValType::Never { ValType::Never } else { ValType::Unit })
                }
            }
            Stmt::Semi(expr) => {
                let ty = self.compile_expr(expr, st)?;
                Ok(if ty == ValType::Never { ValType::Never } else { ValType::Unit })
            }
            Stmt::Return(opt, _) => {
                let ty = match opt {
                    Some(e) => self.compile_expr(e, st)?,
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
                    Some(e) => self.compile_expr(e, st)?,
                    None => ValType::Unit,
                };
                let l = st.loops.last_mut().unwrap();
                if let Some(prev) = l.break_type {
                    ty.require(prev)?;
                } else {
                    l.break_type = Some(ty);
                }
                self.asm.load_rbp(RSP, sp_slot);
                let j = self.asm.jmp_placeholder();
                l.break_patches.push(j);
                Ok(ValType::Never)
            }
            Stmt::Continue(_) => {
                let (target, sp_slot) = match st.loops.last() {
                    Some(l) => (l.continue_target, l.sp_slot),
                    None => return Err("continue outside loop".into()),
                };
                self.asm.load_rbp(RSP, sp_slot);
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

    /// Emit a conditional jump to a placeholder if `cond` is FALSE, fusing `cmp + jcc`!
    fn compile_jump_if_false(&mut self, cond: &Expr, st: &mut FnState) -> Result<usize, String> {
        if let Expr::Binary(op, left, right, _) = cond {
            if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
                // Check if this is an i64/bool comparison (not string)
                let lhs_ty = self.compile_expr(left, st)?;
                if lhs_ty == ValType::I64 || lhs_ty == ValType::Bool {
                    let false_cc = match op {
                        BinOp::Eq => CC_NE,
                        BinOp::Ne => CC_E,
                        BinOp::Lt => CC_GE,
                        BinOp::Le => CC_G,
                        BinOp::Gt => CC_LE,
                        BinOp::Ge => CC_L,
                        _ => unreachable!(),
                    };
                    // Fast path: RHS is a constant i32
                    if let Some(Const::Int(imm)) = Self::eval_const(right) {
                        lhs_ty.require(ValType::I64)?;
                        if let Ok(imm32) = i32::try_from(imm) {
                            self.asm.alu_ri(7, RAX, imm32);
                            return Ok(self.asm.jcc_placeholder(false_cc));
                        }
                    }
                    // Fast path: RHS is a local variable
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
                    // General RHS
                    self.asm.push_reg(RAX);
                    let rhs_ty = self.compile_expr(right, st)?;
                    rhs_ty.require(lhs_ty)?;
                    if matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
                        lhs_ty.require(ValType::I64)?;
                    }
                    self.asm.mov_rr(RCX, RAX);
                    self.asm.pop_reg(RAX);
                    self.asm.alu_rr(0x39, RAX, RCX);
                    return Ok(self.asm.jcc_placeholder(false_cc));
                } else if lhs_ty == ValType::Str && matches!(op, BinOp::Eq | BinOp::Ne) {
                    self.asm.push_reg(RAX);
                    let rhs_ty = self.compile_expr(right, st)?;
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

        let ty = self.compile_expr(cond, st)?;
        ty.require(ValType::Bool)?;
        self.asm.test_rr(RAX, RAX);
        Ok(self.asm.jcc_placeholder(CC_E))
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
                // Move dst->RAX, rhs->RCX if needed
                if rhs != RCX {
                    self.asm.mov_rr(RCX, rhs);
                }
                if dst != RAX {
                    self.asm.mov_rr(RAX, dst);
                }
                // Check div-by-zero
                self.asm.test_rr(RCX, RCX);
                self.asm.jcc_to(CC_E, self.rt.trap);
                // Check i64::MIN / -1 overflow
                self.asm.alu_ri(7, RCX, -1);
                let ok = self.asm.jcc_placeholder(CC_NE);
                self.asm.mov_rr(RDX, RAX);
                self.asm.neg_r(RDX);
                self.asm.jcc_to(CC_O, self.rt.trap);
                let ok_pos = self.asm.pos();
                self.asm.patch_rel32(ok, ok_pos);
                // cqo; idiv rcx
                self.asm.bytes(&[0x48, 0x99, 0x48, 0xF7, 0xF9]);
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
                self.asm.alu_ri(0, dst, imm);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(true)
            }
            BinOp::Sub => {
                self.asm.alu_ri(5, dst, imm);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(true)
            }
            BinOp::Mul => {
                self.asm.imul_rri(dst, dst, imm);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(true)
            }
            BinOp::BitAnd => {
                self.asm.alu_ri(4, dst, imm);
                Ok(true)
            }
            BinOp::BitOr => {
                self.asm.alu_ri(1, dst, imm);
                Ok(true)
            }
            BinOp::BitXor => {
                self.asm.alu_ri(6, dst, imm);
                Ok(true)
            }
            BinOp::Shl | BinOp::Shr => {
                if !(0..64).contains(&imm) {
                    self.asm.jmp_to(self.rt.trap);
                } else {
                    let subop = if op == BinOp::Shl { 4 } else { 7 };
                    self.asm.shift_ri(subop, dst, imm as u8);
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn compile_expr(&mut self, expr: &Expr, st: &mut FnState) -> Result<ValType, String> {
        // Constant folding
        if let Some(c) = Self::eval_const(expr) {
            match c {
                Const::Int(n) => {
                    self.asm.mov_ri(RAX, n);
                    return Ok(ValType::I64);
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
                Lit::Float(_) => Err("floating-point literals require full native backend".into()),
            },
            Expr::TupleLit(items, _) if items.is_empty() => Ok(ValType::Unit),
            Expr::Ident(name, _) => {
                let var =
                    st.lookup(name).ok_or_else(|| format!("unknown variable '{name}'"))?.clone();
                self.asm.load_storage(RAX, var.storage);
                Ok(var.ty)
            }
            Expr::Neg(inner, _) => {
                if matches!(inner.as_ref(), Expr::Literal(Lit::Int(v), _) if *v == (1u64 << 63)) {
                    self.asm.mov_ri(RAX, i64::MIN);
                    return Ok(ValType::I64);
                }
                let ty = self.compile_expr(inner, st)?;
                ty.require(ValType::I64)?;
                self.asm.neg_r(RAX);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(ValType::I64)
            }
            Expr::Unary(UnOp::Neg, inner, _) => {
                let ty = self.compile_expr(inner, st)?;
                ty.require(ValType::I64)?;
                self.asm.neg_r(RAX);
                self.asm.jcc_to(CC_O, self.rt.trap);
                Ok(ValType::I64)
            }
            Expr::Unary(UnOp::Not, inner, _) => {
                let ty = self.compile_expr(inner, st)?;
                ty.require(ValType::Bool)?;
                self.asm.alu_ri(6, RAX, 1); // xor rax, 1
                Ok(ValType::Bool)
            }
            Expr::Binary(BinOp::And, left, right, _) => {
                let lt = self.compile_expr(left, st)?;
                lt.require(ValType::Bool)?;
                self.asm.test_rr(RAX, RAX);
                let skip = self.asm.jcc_placeholder(CC_E);
                let rt = self.compile_expr(right, st)?;
                rt.require(ValType::Bool)?;
                let end = self.asm.pos();
                self.asm.patch_rel32(skip, end);
                Ok(ValType::Bool)
            }
            Expr::Binary(BinOp::Or, left, right, _) => {
                let lt = self.compile_expr(left, st)?;
                lt.require(ValType::Bool)?;
                self.asm.test_rr(RAX, RAX);
                let skip = self.asm.jcc_placeholder(CC_NE);
                let rt = self.compile_expr(right, st)?;
                rt.require(ValType::Bool)?;
                let end = self.asm.pos();
                self.asm.patch_rel32(skip, end);
                Ok(ValType::Bool)
            }
            Expr::Binary(op, left, right, _) => {
                let lt = self.compile_expr(left, st)?;
                // String equality
                if lt == ValType::Str && matches!(op, BinOp::Eq | BinOp::Ne) {
                    self.asm.push_reg(RAX);
                    let rt = self.compile_expr(right, st)?;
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
                // Fast path: RHS is immediate i32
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
                // Fast path: RHS is a local variable (avoids push/pop!)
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
                // General fallback: push LHS, evaluate RHS, pop LHS
                self.asm.push_reg(RAX);
                let rt = self.compile_expr(right, st)?;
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
                let var =
                    st.lookup(name).ok_or_else(|| format!("unknown variable '{name}'"))?.clone();
                if !var.is_mut {
                    return Err(format!("cannot assign to immutable variable '{name}'"));
                }
                let vt = self.compile_expr(value, st)?;
                vt.require(var.ty)?;
                self.asm.store_storage(var.storage, RAX);
                Ok(ValType::Unit)
            }
            Expr::AssignOp { target, op, value, .. } => {
                let Expr::Ident(name, _) = target.as_ref() else {
                    return Err("assignment target must be a variable".into());
                };
                let var =
                    st.lookup(name).ok_or_else(|| format!("unknown variable '{name}'"))?.clone();
                if !var.is_mut {
                    return Err(format!("cannot assign to immutable variable '{name}'"));
                }
                var.ty.require(ValType::I64)?;
                // Ultra-fast direct register immediate update for `total += 1`, `i -= 1`, etc.!
                if let Storage::Reg(r) = var.storage {
                    if let Some(Const::Int(imm)) = Self::eval_const(value) {
                        if let Ok(imm32) = i32::try_from(imm) {
                            if self.emit_i64_alu_imm(*op, r, imm32)? {
                                return Ok(ValType::Unit);
                            }
                        }
                    }
                    // If RHS is pure (doesn't mutate var), compute into RAX and directly update `r`!
                    if is_pure_no_assign(value) {
                        let vt = self.compile_expr(value, st)?;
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
                // General left-to-right semantics: snapshot old LHS before evaluating RHS
                self.asm.load_storage(RAX, var.storage);
                self.asm.push_reg(RAX);
                let vt = self.compile_expr(value, st)?;
                vt.require(ValType::I64)?;
                self.asm.mov_rr(RCX, RAX);
                self.asm.pop_reg(RAX);
                self.emit_i64_alu_rr(*op, RAX, RCX)?;
                self.asm.store_storage(var.storage, RAX);
                Ok(ValType::Unit)
            }
            Expr::Block(b) => self.compile_block(b, st),
            Expr::If { cond, then_branch, else_branch, .. } => {
                if let Some(Const::Bool(b)) = Self::eval_const(cond) {
                    return if b {
                        self.compile_block(then_branch, st)
                    } else if let Some(else_e) = else_branch {
                        self.compile_expr(else_e, st)
                    } else {
                        Ok(ValType::Unit)
                    };
                }
                let jump_else = self.compile_jump_if_false(cond, st)?;
                let yes = self.compile_block(then_branch, st)?;
                if let Some(else_e) = else_branch {
                    let jump_end = self.asm.jmp_placeholder();
                    let else_pos = self.asm.pos();
                    self.asm.patch_rel32(jump_else, else_pos);
                    let no = self.compile_expr(else_e, st)?;
                    let end_pos = self.asm.pos();
                    self.asm.patch_rel32(jump_end, end_pos);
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
                let sp_slot = st.alloc_stack_slot();
                self.asm.store_rbp(sp_slot, RSP);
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
                self.compile_block(body, st)?;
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
                let sp_slot = st.alloc_stack_slot();
                self.asm.store_rbp(sp_slot, RSP);
                let loop_start = self.asm.pos();
                st.loops.push(LoopState {
                    allow_break_value: true,
                    break_type: None,
                    sp_slot,
                    continue_target: Some(loop_start),
                    continue_patches: Vec::new(),
                    break_patches: Vec::new(),
                });
                self.compile_block(body, st)?;
                self.asm.jmp_to(loop_start);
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
                let sp_slot = st.alloc_stack_slot();
                self.asm.store_rbp(sp_slot, RSP);
                let cursor_st = st.alloc_storage();
                let last_st = st.alloc_storage();

                let s_ty = self.compile_expr(start, st)?;
                s_ty.require(ValType::I64)?;
                self.asm.store_storage(cursor_st, RAX);

                let e_ty = self.compile_expr(end, st)?;
                e_ty.require(ValType::I64)?;
                // Compare end (RAX) against start (cursor_st)
                match cursor_st {
                    Storage::Reg(r) => self.asm.alu_rr(0x39, RAX, r), // cmp end, start
                    Storage::Stack(disp) => self.asm.alu_rm_rbp(0x3B, RAX, disp),
                }
                let empty = self.asm.jcc_placeholder(if *inclusive { CC_L } else { CC_LE });
                if !*inclusive {
                    self.asm.dec_r(RAX);
                }
                self.asm.store_storage(last_st, RAX);
                st.define(binding.clone(), cursor_st, ValType::I64, false);

                let body_pos = self.asm.pos();
                st.loops.push(LoopState {
                    allow_break_value: false,
                    break_type: Some(ValType::Unit),
                    sp_slot,
                    continue_target: None,
                    continue_patches: Vec::new(),
                    break_patches: Vec::new(),
                });
                self.compile_block(body, st)?;
                let step_pos = self.asm.pos();
                let l = st.loops.pop().unwrap();
                for cp in l.continue_patches {
                    self.asm.patch_rel32(cp, step_pos);
                }
                // Check cursor == last; if equal exit, else inc cursor & jump body_pos
                match (cursor_st, last_st) {
                    (Storage::Reg(c), Storage::Reg(e)) => {
                        self.asm.alu_rr(0x39, c, e);
                        let done = self.asm.jcc_placeholder(CC_E);
                        self.asm.inc_r(c);
                        self.asm.jmp_to(body_pos);
                        let end_pos = self.asm.pos();
                        self.asm.patch_rel32(empty, end_pos);
                        self.asm.patch_rel32(done, end_pos);
                        for bp in l.break_patches {
                            self.asm.patch_rel32(bp, end_pos);
                        }
                    }
                    _ => {
                        self.asm.load_storage(RAX, cursor_st);
                        match last_st {
                            Storage::Reg(e) => self.asm.alu_rr(0x39, RAX, e),
                            Storage::Stack(disp) => self.asm.alu_rm_rbp(0x3B, RAX, disp),
                        }
                        let done = self.asm.jcc_placeholder(CC_E);
                        self.asm.inc_r(RAX);
                        self.asm.store_storage(cursor_st, RAX);
                        self.asm.jmp_to(body_pos);
                        let end_pos = self.asm.pos();
                        self.asm.patch_rel32(empty, end_pos);
                        self.asm.patch_rel32(done, end_pos);
                        for bp in l.break_patches {
                            self.asm.patch_rel32(bp, end_pos);
                        }
                    }
                }
                st.scopes.pop();
                st.next_reg = saved_reg;
                st.next_stack_slot = saved_slot;
                Ok(ValType::Unit)
            }
            Expr::Match { expr: subject, arms, .. } => {
                let subj_ty = self.compile_expr(subject, st)?;
                if !matches!(subj_ty, ValType::I64 | ValType::Bool | ValType::Str) {
                    return Err("unsupported match subject in direct backend".into());
                }
                let saved_reg = st.next_reg;
                let saved_slot = st.next_stack_slot;
                let subj_storage = st.alloc_storage();
                self.asm.store_storage(subj_storage, RAX);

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
                    let arm_ty = self.compile_expr(&arm.body, st)?;
                    if result_ty == ValType::Never {
                        result_ty = arm_ty;
                    } else {
                        arm_ty.require(result_ty)?;
                    }
                    end_jumps.push(self.asm.jmp_placeholder());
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
            Expr::Call(callee, args, _) => {
                let Expr::Ident(name, _) = callee.as_ref() else {
                    return Err("direct calls require a function name".into());
                };
                if name == "print!" || name == "println!" {
                    if args.len() > 1 {
                        return Err("print accepts at most one expression".into());
                    }
                    let nl = i64::from(name == "println!");
                    if let Some(arg) = args.first() {
                        // Ultra-fast single-syscall path for `println!("literal")`!
                        if let Expr::Literal(Lit::String(s), _) = arg {
                            let full = if nl != 0 { format!("{s}\n") } else { s.clone() };
                            let id = self.intern_string_obj(&full);
                            let p = self.asm.lea_rip_placeholder(RDI);
                            self.rodata_fixups.push((p, id));
                            self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
                            self.asm.call_to(self.rt.write_all);
                            return Ok(ValType::Unit);
                        }
                        let ty = self.compile_expr(arg, st)?;
                        self.asm.mov_rr(RDI, RAX);
                        self.asm.mov_ri(RSI, nl);
                        match ty {
                            ValType::I64 => self.asm.call_to(self.rt.print_int),
                            ValType::Str => self.asm.call_to(self.rt.print_str),
                            ValType::Bool => self.asm.call_to(self.rt.print_bool),
                            ValType::Unit => {
                                if nl != 0 {
                                    let id = self.intern_string_obj("\n");
                                    let p = self.asm.lea_rip_placeholder(RDI);
                                    self.rodata_fixups.push((p, id));
                                    self.asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]);
                                    self.asm.call_to(self.rt.write_all);
                                }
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
                if name == "clock_ns" && self.uses_rt && args.is_empty() {
                    self.asm.call_to(self.rt.clock_ns);
                    return Ok(ValType::I64);
                }
                if self.uses_rt
                    && args.len() == 1
                    && matches!(name.as_str(), "sleep_us" | "deadline_wait")
                {
                    self.compile_expr(&args[0], st)?.require(ValType::I64)?;
                    self.asm.mov_rr(RDI, RAX);
                    let (entry, result) = if name == "sleep_us" {
                        (self.rt.sleep_us, ValType::Unit)
                    } else {
                        (self.rt.deadline_wait, ValType::I64)
                    };
                    self.asm.call_to(entry);
                    return Ok(result);
                }
                let Some(sig) = self.fns.get(name).cloned() else {
                    return Err(format!("unknown function '{name}' in direct backend"));
                };
                if args.len() != sig.params.len() {
                    return Err(format!("argument count mismatch calling '{name}'"));
                }
                // Fast path for 1-arg call: evaluate directly into RAX -> RDI (zero push/pop!)
                if args.len() == 1 {
                    let at = self.compile_expr(&args[0], st)?;
                    at.require(sig.params[0])?;
                    self.asm.mov_rr(RDI, RAX);
                } else if !args.is_empty() {
                    // Evaluate args left-to-right onto stack, then pop into ABI arg registers
                    for (arg, expected) in args.iter().zip(&sig.params) {
                        let at = self.compile_expr(arg, st)?;
                        at.require(*expected)?;
                        self.asm.push_reg(RAX);
                    }
                    for i in (0..args.len()).rev() {
                        self.asm.pop_reg(ARG_REGS[i]);
                    }
                }
                let call_pos = self.asm.call_placeholder();
                self.call_fixups.push((call_pos, name.clone()));
                Ok(sig.ret)
            }
            _ => Err("expression requires the full native backend".into()),
        }
    }

    /// Two-pass function compilation with exact prologue sizing & zero relocation drift!
    fn compile_all_functions(&mut self, fns: &[&FnDef]) -> Result<(), String> {
        for f in fns {
            // Pass 1 (dry run): determine exact `max_regs`, `max_stack_slots`, and early returns
            let (max_regs, max_stack_slots, has_early_return) = self.measure_function(f)?;
            let fn_start = self.asm.pos();
            self.fns.get_mut(&f.name).unwrap().code_offset = fn_start;

            let ret_type = ValType::from_ast(&f.return_type)?;
            let mut st = FnState::new(ret_type, max_regs, self.uses_rt);
            let needs_frame = max_stack_slots > 0 || has_early_return;
            let saved_regs = &ALLOC_REGS[..max_regs];

            // Emit exact minimal prologue:
            // [rbp] -> saved rbp; [rbp - 8..rbp - 8*max_regs] -> saved regs;
            // [rbp - 8*(max_regs+1)..] -> local stack slots.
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

            // Bind parameters into their allocated registers/slots
            for (i, p) in f.params.iter().enumerate() {
                let pty = ValType::from_ast(&Some(p.ty.clone()))?;
                let storage = st.alloc_storage();
                st.define(p.name.clone(), storage, pty, false);
                self.asm.store_storage(storage, ARG_REGS[i]);
            }

            let body_ty = self.compile_block(&f.body, &mut st)?;
            body_ty.require(ret_type)?;

            // Shared epilogue: cleanly unwinds any pending expression pushes on early return!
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
            self.asm.b(0xC3); // ret
        }
        Ok(())
    }

    fn measure_function(&self, f: &FnDef) -> Result<(usize, usize, bool), String> {
        let mut probe = DirectCompiler {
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
            },
            fns: self.fns.clone(),
            call_fixups: Vec::new(),
            rodata_blobs: Vec::new(),
            rodata_fixups: Vec::new(),
            uses_rt: self.uses_rt,
        };
        let ret_type = ValType::from_ast(&f.return_type)?;
        let mut st = FnState::new(ret_type, 0, self.uses_rt);
        for p in &f.params {
            let pty = ValType::from_ast(&Some(p.ty.clone()))?;
            let storage = st.alloc_storage();
            st.define(p.name.clone(), storage, pty, false);
        }
        let body_ty = probe.compile_block(&f.body, &mut st)?;
        body_ty.require(ret_type)?;
        Ok((st.max_regs, st.max_stack_slots, !st.epilogue_patches.is_empty()))
    }

    fn finalize_elf(mut self) -> Result<Vec<u8>, String> {
        // Resolve all function call fixups
        for (patch_pos, name) in self.call_fixups {
            let target = self
                .fns
                .get(&name)
                .ok_or_else(|| format!("unresolved function '{name}'"))?
                .code_offset;
            self.asm.patch_rel32(patch_pos, target);
        }

        // Append rodata blobs right after machine code (8-byte aligned)
        while self.asm.pos() % 8 != 0 {
            self.asm.b(0x90);
        }
        let mut blob_offsets = Vec::with_capacity(self.rodata_blobs.len());
        for blob in &self.rodata_blobs {
            while self.asm.pos() % 8 != 0 {
                self.asm.b(0);
            }
            blob_offsets.push(self.asm.pos());
            self.asm.bytes(blob);
        }
        for (patch_pos, blob_idx) in self.rodata_fixups {
            self.asm.patch_rel32(patch_pos, blob_offsets[blob_idx]);
        }

        // Build minimal standalone 64-bit Linux ELF executable (zero libc, zero dynamic linker!)
        const BASE_VADDR: u64 = 0x40_0000;
        const CODE_OFFSET: u64 = 0x1000;
        let code_len = self.asm.code.len() as u64;
        let file_size = CODE_OFFSET + code_len;

        let mut elf = Vec::with_capacity(file_size as usize);
        // ELF64 header (64 bytes)
        elf.extend_from_slice(&[
            0x7F, b'E', b'L', b'F', // magic
            2,    // ELFCLASS64
            1,    // ELFDATA2LSB
            1,    // EV_CURRENT
            0,    // ELFOSABI_NONE
            0, 0, 0, 0, 0, 0, 0, 0, // padding
        ]);
        elf.extend_from_slice(&2u16.to_le_bytes()); // ET_EXEC
        elf.extend_from_slice(&62u16.to_le_bytes()); // EM_X86_64
        elf.extend_from_slice(&1u32.to_le_bytes()); // e_version
        elf.extend_from_slice(&(BASE_VADDR + CODE_OFFSET).to_le_bytes()); // e_entry
        elf.extend_from_slice(&64u64.to_le_bytes()); // e_phoff
        elf.extend_from_slice(&0u64.to_le_bytes()); // e_shoff
        elf.extend_from_slice(&0u32.to_le_bytes()); // e_flags
        elf.extend_from_slice(&64u16.to_le_bytes()); // e_ehsize
        elf.extend_from_slice(&56u16.to_le_bytes()); // e_phentsize
        elf.extend_from_slice(&2u16.to_le_bytes()); // e_phnum (PT_LOAD + PT_GNU_STACK)
        elf.extend_from_slice(&0u16.to_le_bytes()); // e_shentsize
        elf.extend_from_slice(&0u16.to_le_bytes()); // e_shnum
        elf.extend_from_slice(&0u16.to_le_bytes()); // e_shstrndx

        // Program Header 1: PT_LOAD (RX) covering headers + code + rodata
        elf.extend_from_slice(&1u32.to_le_bytes()); // PT_LOAD
        elf.extend_from_slice(&5u32.to_le_bytes()); // PF_R | PF_X
        elf.extend_from_slice(&0u64.to_le_bytes()); // p_offset
        elf.extend_from_slice(&BASE_VADDR.to_le_bytes()); // p_vaddr
        elf.extend_from_slice(&BASE_VADDR.to_le_bytes()); // p_paddr
        elf.extend_from_slice(&file_size.to_le_bytes()); // p_filesz
        elf.extend_from_slice(&file_size.to_le_bytes()); // p_memsz
        elf.extend_from_slice(&0x1000u64.to_le_bytes()); // p_align

        // Program Header 2: PT_GNU_STACK (RW, non-executable stack)
        elf.extend_from_slice(&0x6474_E551u32.to_le_bytes()); // PT_GNU_STACK
        elf.extend_from_slice(&6u32.to_le_bytes()); // PF_R | PF_W
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&0u64.to_le_bytes());
        elf.extend_from_slice(&16u64.to_le_bytes());

        elf.resize(CODE_OFFSET as usize, 0);
        elf.extend_from_slice(&self.asm.code);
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

fn is_pure_no_assign(e: &Expr) -> bool {
    match e {
        Expr::Literal(..) | Expr::Ident(..) => true,
        Expr::Neg(x, _) | Expr::Unary(_, x, _) => is_pure_no_assign(x),
        Expr::Binary(_, a, b, _) => is_pure_no_assign(a) && is_pure_no_assign(b),
        _ => false,
    }
}

/// Attempt to compile `file` directly into a standalone Linux x86-64 ELF64 binary.
/// Returns `Err(reason)` if the program uses features outside the direct subset
/// (e.g., floats, vectors, external modules, or host CLI/FS modules).
pub fn try_build_elf(file: &BlyxFile, output: &Path) -> Result<(), String> {
    let mut fns: Vec<&FnDef> = Vec::new();
    let mut uses_rt = false;
    let mut has_main = false;

    for item in &file.items {
        match item {
            Item::Fn(f) | Item::Function(f) if !f.is_async && f.generics.is_empty() => {
                if f.params.len() > ARG_REGS.len() {
                    return Err("more than 6 parameters requires full native backend".into());
                }
                if f.name == "main" {
                    if !f.params.is_empty() || !matches!(f.return_type, None | Some(BlyxType::Unit))
                    {
                        return Err("main() must take 0 arguments and return unit".into());
                    }
                    has_main = true;
                }
                fns.push(f);
            }
            Item::Use(u) if u.path == "std::rt" => {
                uses_rt = true;
            }
            _ => return Err("program uses imports or items outside the direct subset".into()),
        }
    }
    if !has_main {
        return Err("direct build requires fn main()".into());
    }

    let mut compiler = DirectCompiler::new(uses_rt);
    for f in &fns {
        if compiler.fns.contains_key(&f.name) {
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
    compiler.compile_all_functions(&fns)?;
    let elf = compiler.finalize_elf()?;

    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let temp = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let exe_tmp = temp.path().join("program");
    fs::write(&exe_tmp, &elf).map_err(|e| format!("cannot write direct executable: {e}"))?;
    fs::set_permissions(&exe_tmp, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("cannot chmod executable: {e}"))?;
    fs::rename(&exe_tmp, output).map_err(|e| format!("cannot install executable: {e}"))
}
