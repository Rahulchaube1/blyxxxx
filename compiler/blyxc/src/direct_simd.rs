//! Bare-metal x86-64 SSE2 + AVX2/FMA floating-point and vector runtime emitter
//! for Blyx's direct ELF64 compiler.
//!
//! Emits:
//! - Runtime CPUID + XGETBV feature detection for AVX2 + FMA
//! - Fast `SYS_mmap` 32-byte aligned bump allocator for dynamic vectors
//! - 16-`f64`/iteration 4-accumulator AVX2+FMA kernels (with clean SSE2 fallback) for:
//!   `sum`, `dot`, `squared_distance`, `cosine_similarity` (single-pass fused!),
//!   `vec_norm`, `vec_add`, `vec_sub`, `vec_scale`, `at`
//! - Single-syscall `print_f64` formatter matching Rust/Blyx `Display`

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use super::direct_codegen::{
    CC_AE, CC_E, CC_L, CC_LE, CC_NE, CC_NS, R8, R9, R10, R11, RAX, RBP, RBX, RCX, RDI, RDX, RSI,
    RSP, X64Asm,
};

pub const BSS_OFF_HAS_AVX2: i32 = 0;
pub const BSS_OFF_ARENA_CUR: i32 = 8;
pub const BSS_OFF_ARENA_END: i32 = 16;

#[derive(Default)]
pub struct SimdRuntimeSyms {
    pub detect_cpu: usize,
    pub alloc_vec: usize,
    pub print_f64: usize,
    pub vec_sum: usize,
    pub vec_dot: usize,
    pub vec_sq_dist: usize,
    pub vec_norm: usize,
    pub vec_cosine: usize,
    pub vec_add: usize,
    pub vec_sub: usize,
    pub vec_scale: usize,
    pub vec_at: usize,
}

pub struct SimdFixups {
    /// `(rip_disp_pos, bss_byte_offset)` patched against `bss_vaddr` in `finalize_elf`.
    pub bss_fixups: Vec<(usize, i32)>,
    /// `(rip_disp_pos, blob_idx)` patched against `.rodata` blobs in `finalize_elf`.
    pub rodata_fixups: Vec<(usize, usize)>,
}

impl SimdFixups {
    pub fn new() -> Self {
        Self { bss_fixups: Vec::new(), rodata_fixups: Vec::new() }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Low-level SSE2 & 3-byte VEX (AVX2 + FMA) encoder helpers on X64Asm
// ─────────────────────────────────────────────────────────────────────────────

impl X64Asm {
    pub fn lea_rip_bss(&mut self, dst: u8, bss_off: i32, fixups: &mut SimdFixups) {
        let p = self.lea_rip_placeholder(dst);
        fixups.bss_fixups.push((p, bss_off));
    }

    /// `movsd xmm_dst, [rip + disp32]` (for 8-byte f64 constant in `.rodata`).
    pub fn movsd_rip_placeholder(&mut self, dst: u8) -> usize {
        self.b(0xF2);
        if dst >= 8 {
            self.b(0x44);
        }
        self.b(0x0F);
        self.b(0x10);
        self.b(Self::modrm(0, dst, 5));
        let p = self.pos();
        self.u32(0);
        p
    }

    /// `xorpd xmm_dst, [rip + disp32]` (for exact IEEE-754 sign-bit flip).
    pub fn xorpd_rip_placeholder(&mut self, dst: u8) -> usize {
        self.b(0x66);
        if dst >= 8 {
            self.b(0x44);
        }
        self.b(0x0F);
        self.b(0x57);
        self.b(Self::modrm(0, dst, 5));
        let p = self.pos();
        self.u32(0);
        p
    }

    pub fn movsd_rr(&mut self, dst: u8, src: u8) {
        if dst == src {
            return;
        }
        self.b(0xF2);
        if dst >= 8 || src >= 8 {
            self.b(Self::rex(false, dst, src));
        }
        self.b(0x0F);
        self.b(0x10);
        self.b(Self::modrm(3, dst, src));
    }

    pub fn movsd_load_rbp(&mut self, dst: u8, disp: i32) {
        self.b(0xF2);
        if dst >= 8 {
            self.b(0x44);
        }
        self.b(0x0F);
        self.b(0x10);
        self.emit_rbp_modrm(dst, disp);
    }

    pub fn movsd_store_rbp(&mut self, disp: i32, src: u8) {
        self.b(0xF2);
        if src >= 8 {
            self.b(0x44);
        }
        self.b(0x0F);
        self.b(0x11);
        self.emit_rbp_modrm(src, disp);
    }

    /// `movsd xmm, [base + disp]` (base must not be RSP/R12 or RBP/R13 when disp==0).
    pub fn movsd_load_mem(&mut self, dst: u8, base: u8, disp: i32) {
        self.b(0xF2);
        if dst >= 8 || base >= 8 {
            self.b(Self::rex(false, dst, base));
        }
        self.b(0x0F);
        self.b(0x10);
        self.emit_base_disp_modrm(dst, base, disp);
    }

    /// `movsd [base + disp], xmm`.
    pub fn movsd_store_mem(&mut self, base: u8, disp: i32, src: u8) {
        self.b(0xF2);
        if src >= 8 || base >= 8 {
            self.b(Self::rex(false, src, base));
        }
        self.b(0x0F);
        self.b(0x11);
        self.emit_base_disp_modrm(src, base, disp);
    }

    /// Push `xmm` (8 bytes) onto stack (`sub rsp, 8; movsd [rsp], xmm`).
    pub fn push_xmm(&mut self, xmm: u8) {
        self.alu_ri(5, RSP, 8);
        self.b(0xF2);
        if xmm >= 8 {
            self.b(0x44);
        }
        self.b(0x0F);
        self.b(0x11);
        self.b(Self::modrm(0, xmm, 4));
        self.b(0x24); // SIB: [rsp]
    }

    /// Pop 8 bytes from stack into `xmm` (`movsd xmm, [rsp]; add rsp, 8`).
    pub fn pop_xmm(&mut self, xmm: u8) {
        self.b(0xF2);
        if xmm >= 8 {
            self.b(0x44);
        }
        self.b(0x0F);
        self.b(0x10);
        self.b(Self::modrm(0, xmm, 4));
        self.b(0x24); // SIB: [rsp]
        self.alu_ri(0, RSP, 8);
    }

    /// SSE2 scalar double op: `0x58=addsd, 0x5C=subsd, 0x59=mulsd, 0x5E=divsd, 0x51=sqrtsd`.
    pub fn sse_sd_rr(&mut self, opcode: u8, dst: u8, src: u8) {
        self.b(0xF2);
        if dst >= 8 || src >= 8 {
            self.b(Self::rex(false, dst, src));
        }
        self.b(0x0F);
        self.b(opcode);
        self.b(Self::modrm(3, dst, src));
    }

    /// SSE2 scalar double op with `[rbp + disp]`.
    pub fn sse_sd_rbp(&mut self, opcode: u8, dst: u8, disp: i32) {
        self.b(0xF2);
        if dst >= 8 {
            self.b(0x44);
        }
        self.b(0x0F);
        self.b(opcode);
        self.emit_rbp_modrm(dst, disp);
    }

    /// SSE2 scalar double op with `[base + disp]`.
    pub fn sse_sd_mem(&mut self, opcode: u8, dst: u8, base: u8, disp: i32) {
        self.b(0xF2);
        if dst >= 8 || base >= 8 {
            self.b(Self::rex(false, dst, base));
        }
        self.b(0x0F);
        self.b(opcode);
        self.emit_base_disp_modrm(dst, base, disp);
    }

    pub fn xorpd_rr(&mut self, dst: u8, src: u8) {
        self.b(0x66);
        if dst >= 8 || src >= 8 {
            self.b(Self::rex(false, dst, src));
        }
        self.b(0x0F);
        self.b(0x57);
        self.b(Self::modrm(3, dst, src));
    }

    pub fn ucomisd_rr(&mut self, a: u8, b: u8) {
        self.b(0x66);
        if a >= 8 || b >= 8 {
            self.b(Self::rex(false, a, b));
        }
        self.b(0x0F);
        self.b(0x2E);
        self.b(Self::modrm(3, a, b));
    }

    pub fn movq_gpr_xmm(&mut self, gpr: u8, xmm: u8) {
        self.b(0x66);
        self.b(Self::rex(true, xmm, gpr));
        self.b(0x0F);
        self.b(0x7E);
        self.b(Self::modrm(3, xmm, gpr));
    }

    pub fn movq_xmm_gpr(&mut self, xmm: u8, gpr: u8) {
        self.b(0x66);
        self.b(Self::rex(true, xmm, gpr));
        self.b(0x0F);
        self.b(0x6E);
        self.b(Self::modrm(3, xmm, gpr));
    }

    pub fn cvtsi2sd(&mut self, xmm: u8, gpr64: u8) {
        self.b(0xF2);
        self.b(Self::rex(true, xmm, gpr64));
        self.b(0x0F);
        self.b(0x2A);
        self.b(Self::modrm(3, xmm, gpr64));
    }

    pub fn cvttsd2si(&mut self, gpr64: u8, xmm: u8) {
        self.b(0xF2);
        self.b(Self::rex(true, gpr64, xmm));
        self.b(0x0F);
        self.b(0x2C);
        self.b(Self::modrm(3, gpr64, xmm));
    }

    fn emit_base_disp_modrm(&mut self, reg: u8, base: u8, disp: i32) {
        debug_assert!((base & 7) != 4, "base must not require SIB");
        if disp == 0 && (base & 7) != 5 {
            self.b(Self::modrm(0, reg, base));
        } else if (-128..=127).contains(&disp) {
            self.b(Self::modrm(1, reg, base));
            self.b(disp as i8 as u8);
        } else {
            self.b(Self::modrm(2, reg, base));
            self.i32(disp);
        }
    }

    /// 3-byte VEX prefix (`C4`).
    fn vex3(&mut self, mmmmm: u8, w: u8, l: u8, pp: u8, reg: u8, vvvv: u8, rm: u8) {
        let r_inv = if reg < 8 { 1 } else { 0 };
        let x_inv = 1u8;
        let b_inv = if rm < 8 { 1 } else { 0 };
        let b1 = (r_inv << 7) | (x_inv << 6) | (b_inv << 5) | (mmmmm & 0x1F);
        let b2 = ((w & 1) << 7) | (((!vvvv) & 0x0F) << 3) | ((l & 1) << 2) | (pp & 3);
        self.b(0xC4);
        self.b(b1);
        self.b(b2);
    }

    /// `vxorpd ymm_d, ymm_s, ymm_s` (zero 256-bit YMM register).
    fn vxorpd_ymm(&mut self, dst: u8, src: u8) {
        self.vex3(1, 0, 1, 1, dst, src, src);
        self.b(0x57);
        self.b(Self::modrm(3, dst, src));
    }

    /// `vmovupd ymm_d, [base + disp]`.
    fn vmovupd_load(&mut self, dst: u8, base: u8, disp: i32) {
        self.vex3(1, 0, 1, 1, dst, 0, base);
        self.b(0x10);
        self.emit_base_disp_modrm(dst, base, disp);
    }

    /// `vmovupd [base + disp], ymm_s`.
    fn vmovupd_store(&mut self, base: u8, disp: i32, src: u8) {
        self.vex3(1, 0, 1, 1, src, 0, base);
        self.b(0x11);
        self.emit_base_disp_modrm(src, base, disp);
    }

    /// `vaddpd`/`vsubpd`/`vmulpd` `ymm_d, ymm_v, [base + disp]`.
    fn vpd_mem(&mut self, opcode: u8, dst: u8, vvvv: u8, base: u8, disp: i32) {
        self.vex3(1, 0, 1, 1, dst, vvvv, base);
        self.b(opcode);
        self.emit_base_disp_modrm(dst, base, disp);
    }

    /// `vaddpd`/`vsubpd`/`vmulpd` `ymm_d, ymm_v, ymm_s`.
    fn vpd_rr(&mut self, opcode: u8, dst: u8, vvvv: u8, src: u8) {
        self.vex3(1, 0, 1, 1, dst, vvvv, src);
        self.b(opcode);
        self.b(Self::modrm(3, dst, src));
    }

    /// `vfmadd231pd ymm_acc, ymm_a, [base + disp]` (`acc += a * [base + disp]`).
    fn vfmadd231pd_mem(&mut self, acc: u8, a: u8, base: u8, disp: i32) {
        self.vex3(2, 1, 1, 1, acc, a, base);
        self.b(0xB8);
        self.emit_base_disp_modrm(acc, base, disp);
    }

    /// `vfmadd231pd ymm_acc, ymm_a, ymm_b` (`acc += a * b`).
    fn vfmadd231pd_rr(&mut self, acc: u8, a: u8, b: u8) {
        self.vex3(2, 1, 1, 1, acc, a, b);
        self.b(0xB8);
        self.b(Self::modrm(3, acc, b));
    }

    /// `vbroadcastsd ymm_d, xmm_s`.
    fn vbroadcastsd(&mut self, dst: u8, src: u8) {
        self.vex3(2, 0, 1, 1, dst, 0, src);
        self.b(0x19);
        self.b(Self::modrm(3, dst, src));
    }

    /// Horizontal sum of 4 `f64` lanes in `ymm_src` -> scalar `xmm_dst` (clobbers `xmm_tmp`).
    fn hsum_ymm_to_xmm(&mut self, dst: u8, src: u8, tmp: u8) {
        // vextractf128 xmm_tmp, ymm_src, 1
        self.vex3(3, 0, 1, 1, src, 0, tmp);
        self.b(0x19);
        self.b(Self::modrm(3, src, tmp));
        self.b(1);
        // vaddpd xmm_dst, xmm_src, xmm_tmp
        self.vex3(1, 0, 0, 1, dst, src, tmp);
        self.b(0x58);
        self.b(Self::modrm(3, dst, tmp));
        // vunpckhpd xmm_tmp, xmm_dst, xmm_dst
        self.vex3(1, 0, 0, 1, tmp, dst, dst);
        self.b(0x15);
        self.b(Self::modrm(3, tmp, dst));
        // vaddsd xmm_dst, xmm_dst, xmm_tmp
        self.vex3(1, 0, 0, 3, dst, dst, tmp);
        self.b(0x58);
        self.b(Self::modrm(3, dst, tmp));
    }

    /// `vzeroupper` (mandatory before exiting AVX2 code into SSE2 code).
    fn vzeroupper(&mut self) {
        self.bytes(&[0xC5, 0xF8, 0x77]);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Emit all SIMD / Float / Real-Time Bare-Metal Runtime Routines
// ─────────────────────────────────────────────────────────────────────────────

pub fn emit_simd_runtime(
    asm: &mut X64Asm,
    trap: usize,
    write_all: usize,
    rodata_blobs: &mut Vec<(usize, Vec<u8>)>,
    fixups: &mut SimdFixups,
    emit_float_vec: bool,
) -> SimdRuntimeSyms {
    let mut syms = SimdRuntimeSyms::default();
    if !emit_float_vec {
        return syms;
    }

    // 1. CPUID + XGETBV runtime detection for AVX2 + FMA
    syms.detect_cpu = asm.pos();
    asm.push_reg(RBX);
    // Leaf 1: check OSXSAVE (bit 27) | AVX (bit 28) | FMA (bit 12) = 0x1800_1000
    asm.mov_ri(RAX, 1);
    asm.bytes(&[0x0F, 0xA2]); // cpuid
    asm.bytes(&[0x81, 0xE1]); // and ecx, 0x1800_1000
    asm.u32(0x1800_1000);
    asm.bytes(&[0x81, 0xF9]); // cmp ecx, 0x1800_1000
    asm.u32(0x1800_1000);
    let no_avx1 = asm.jcc_placeholder(CC_NE);
    // Check XGETBV(0) bits 1 & 2 (XMM + YMM state enabled by OS)
    asm.mov_ri(RCX, 0);
    asm.bytes(&[0x0F, 0x01, 0xD0]); // xgetbv
    asm.bytes(&[0x83, 0xE0, 0x06, 0x83, 0xF8, 0x06]); // and eax, 6; cmp eax, 6
    let no_avx2 = asm.jcc_placeholder(CC_NE);
    // Leaf 7, subleaf 0: check AVX2 (EBX bit 5 = 0x20)
    asm.mov_ri(RAX, 7);
    asm.mov_ri(RCX, 0);
    asm.bytes(&[0x0F, 0xA2]); // cpuid
    asm.bytes(&[0xF6, 0xC3, 0x20]); // test bl, 0x20
    let no_avx3 = asm.jcc_placeholder(CC_E);
    // Set [bss + BSS_OFF_HAS_AVX2] = 1
    asm.lea_rip_bss(RAX, BSS_OFF_HAS_AVX2, fixups);
    asm.bytes(&[0x48, 0xC7, 0x00, 0x01, 0x00, 0x00, 0x00]); // mov qword [rax], 1
    let detect_done = asm.pos();
    asm.patch_rel32(no_avx1, detect_done);
    asm.patch_rel32(no_avx2, detect_done);
    asm.patch_rel32(no_avx3, detect_done);
    asm.pop_reg(RBX);
    asm.b(0xC3);

    // 2. Fast 32-byte aligned bump allocator backed by SYS_mmap
    // alloc_vec(rdi = len) -> rax = vec_ptr (with [rax] = len, data at [rax + 32])
    syms.alloc_vec = asm.pos();
    // rsi = ((rdi << 3) + 63) & !31  (header 32 + 8*len, 32-byte aligned)
    asm.mov_rr(RSI, RDI);
    asm.shift_ri(4, RSI, 3); // shl rsi, 3
    asm.alu_ri(0, RSI, 63);
    asm.alu_ri(4, RSI, -32); // and rsi, -32
    // r8 = &bss.arena_cur, r9 = &bss.arena_end
    asm.lea_rip_bss(R8, BSS_OFF_ARENA_CUR, fixups);
    asm.lea_rip_bss(R9, BSS_OFF_ARENA_END, fixups);
    asm.bytes(&[0x49, 0x8B, 0x00]); // mov rax, [r8]
    asm.test_rr(RAX, RAX);
    let need_mmap1 = asm.jcc_placeholder(CC_E);
    asm.mov_rr(RCX, RAX);
    asm.alu_rr(0x01, RCX, RSI); // rcx = cur + bytes
    asm.bytes(&[0x49, 0x3B, 0x09]); // cmp rcx, [r9]
    let need_mmap2 = asm.jcc_placeholder(CC_AE); // if cur + bytes >= end -> slow path (strictly > is ok, >= is conservative)
    // Fast path!
    asm.bytes(&[0x49, 0x89, 0x08]); // mov [r8], rcx
    asm.bytes(&[0x48, 0x89, 0x38]); // mov [rax], rdi (store len)
    asm.b(0xC3);
    // Slow path: mmap(0, max(bytes, 262144), PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS, -1, 0)
    let mmap_pos = asm.pos();
    asm.patch_rel32(need_mmap1, mmap_pos);
    asm.patch_rel32(need_mmap2, mmap_pos);
    asm.push_reg(RDI); // save len
    asm.push_reg(RSI); // save bytes
    // chunk = max(bytes, 262144)
    asm.mov_ri(RAX, 262_144);
    asm.alu_rr(0x39, RSI, RAX); // cmp rsi, 262144
    let big_enough = asm.jcc_placeholder(CC_AE);
    asm.mov_rr(RSI, RAX);
    let do_mmap = asm.pos();
    asm.patch_rel32(big_enough, do_mmap);
    asm.push_reg(RSI); // save chunk_size
    asm.mov_ri(RDI, 0);
    // rsi already holds chunk_size
    asm.mov_ri(RDX, 3); // PROT_READ | PROT_WRITE
    asm.mov_ri(R10, 0x22); // MAP_PRIVATE | MAP_ANONYMOUS
    asm.mov_ri(R8, -1);
    asm.mov_ri(R9, 0);
    asm.mov_ri(RAX, 9); // SYS_mmap
    asm.bytes(&[0x0F, 0x05]);
    // Check error (rax < 0 or rax == 0)
    asm.test_rr(RAX, RAX);
    asm.jcc_to(CC_LE, trap);
    asm.pop_reg(RDX); // chunk_size
    asm.pop_reg(RSI); // bytes
    asm.pop_reg(RDI); // len
    asm.lea_rip_bss(R8, BSS_OFF_ARENA_CUR, fixups);
    asm.lea_rip_bss(R9, BSS_OFF_ARENA_END, fixups);
    asm.mov_rr(RCX, RAX);
    asm.alu_rr(0x01, RCX, RSI);
    asm.bytes(&[0x49, 0x89, 0x08]); // arena_cur = rax + bytes
    asm.mov_rr(RCX, RAX);
    asm.alu_rr(0x01, RCX, RDX);
    asm.bytes(&[0x49, 0x89, 0x09]); // arena_end = rax + chunk_size
    asm.bytes(&[0x48, 0x89, 0x38]); // [rax] = len
    asm.b(0xC3);

    // 3. vec_sum(rdi = a) -> xmm0
    syms.vec_sum = emit_vec_sum(asm, fixups);

    // 4. vec_dot(rdi = a, rsi = b) -> xmm0
    syms.vec_dot = emit_vec_dot(asm, trap, fixups);

    // 5. vec_sq_dist(rdi = a, rsi = b) -> xmm0
    syms.vec_sq_dist = emit_vec_sq_dist(asm, trap, fixups);

    // 6. vec_norm(rdi = a) -> xmm0: sqrt(dot(a, a))
    syms.vec_norm = asm.pos();
    asm.mov_rr(RSI, RDI);
    asm.call_to(syms.vec_dot);
    asm.sse_sd_rr(0x51, 0, 0); // sqrtsd xmm0, xmm0
    asm.b(0xC3);

    // 7. vec_cosine(rdi = a, rsi = b) -> xmm0 (single-pass fused dot + na + nb!)
    syms.vec_cosine = emit_vec_cosine(asm, trap, fixups);

    // 8. vec_add(rdi = a, rsi = b) -> rax
    syms.vec_add = emit_vec_binop(asm, trap, syms.alloc_vec, 0x58, fixups);

    // 9. vec_sub(rdi = a, rsi = b) -> rax
    syms.vec_sub = emit_vec_binop(asm, trap, syms.alloc_vec, 0x5C, fixups);

    // 10. vec_scale(rdi = a, xmm0 = factor) -> rax
    syms.vec_scale = emit_vec_scale(asm, syms.alloc_vec, fixups);

    // 11. vec_at(rdi = a, rsi = idx) -> xmm0
    syms.vec_at = asm.pos();
    // Unsigned compare: catches both idx < 0 and idx >= len in ONE instruction!
    asm.bytes(&[0x48, 0x3B, 0x37]); // cmp rsi, [rdi]
    asm.jcc_to(CC_AE, trap);
    // movsd xmm0, [rdi + rsi*8 + 32]
    asm.bytes(&[0xF2, 0x0F, 0x10, 0x44, 0xF7, 0x20]);
    asm.b(0xC3);

    // 12. print_f64(xmm0 = val, rdi = newline_flag)
    syms.print_f64 = emit_print_f64(asm, write_all, rodata_blobs, fixups);

    syms
}

/// Emit `test qword [rip + bss.has_avx2], 1; jz sse_fallback`. Returns placeholder for `sse_fallback`.
fn emit_avx2_dispatch(asm: &mut X64Asm, fixups: &mut SimdFixups) -> usize {
    asm.lea_rip_bss(RAX, BSS_OFF_HAS_AVX2, fixups);
    asm.bytes(&[0x48, 0x83, 0x38, 0x00]); // cmp qword [rax], 0
    asm.jcc_placeholder(CC_E)
}

fn emit_vec_sum(asm: &mut X64Asm, fixups: &mut SimdFixups) -> usize {
    let start = asm.pos();
    // rcx = [rdi] (len), rsi = rdi + 32
    asm.bytes(&[0x48, 0x8B, 0x0F]); // mov rcx, [rdi]
    asm.bytes(&[0x48, 0x8D, 0x77, 0x20]); // lea rsi, [rdi + 32]
    let sse_fb = emit_avx2_dispatch(asm, fixups);

    // === AVX2 path: 4x YMM accumulators = 16 f64s/iter ===
    asm.vxorpd_ymm(0, 0);
    asm.vxorpd_ymm(1, 1);
    asm.vxorpd_ymm(2, 2);
    asm.vxorpd_ymm(3, 3);

    let loop16 = asm.pos();
    asm.alu_ri(7, RCX, 16);
    let tail4 = asm.jcc_placeholder(CC_L);
    asm.vpd_mem(0x58, 0, 0, RSI, 0);
    asm.vpd_mem(0x58, 1, 1, RSI, 32);
    asm.vpd_mem(0x58, 2, 2, RSI, 64);
    asm.vpd_mem(0x58, 3, 3, RSI, 96);
    asm.alu_ri(0, RSI, 128);
    asm.alu_ri(5, RCX, 16);
    asm.jmp_to(loop16);

    let tail4_pos = asm.pos();
    asm.patch_rel32(tail4, tail4_pos);
    asm.vpd_rr(0x58, 0, 0, 1);
    asm.vpd_rr(0x58, 2, 2, 3);
    asm.vpd_rr(0x58, 0, 0, 2);

    let loop4 = asm.pos();
    asm.alu_ri(7, RCX, 4);
    let hreduce = asm.jcc_placeholder(CC_L);
    asm.vpd_mem(0x58, 0, 0, RSI, 0);
    asm.alu_ri(0, RSI, 32);
    asm.alu_ri(5, RCX, 4);
    asm.jmp_to(loop4);

    let hr_pos = asm.pos();
    asm.patch_rel32(hreduce, hr_pos);
    asm.hsum_ymm_to_xmm(0, 0, 1);
    asm.vzeroupper();
    let tail1_jump = asm.jmp_placeholder();

    // === SSE2 fallback ===
    let sse_pos = asm.pos();
    asm.patch_rel32(sse_fb, sse_pos);
    asm.xorpd_rr(0, 0);

    // Shared scalar tail (rcx remaining, rsi ptr, xmm0 acc)
    let tail1 = asm.pos();
    asm.patch_rel32(tail1_jump, tail1);
    asm.test_rr(RCX, RCX);
    let done = asm.jcc_placeholder(CC_E);
    asm.sse_sd_mem(0x58, 0, RSI, 0);
    asm.alu_ri(0, RSI, 8);
    asm.dec_r(RCX);
    asm.jmp_to(tail1);

    let end = asm.pos();
    asm.patch_rel32(done, end);
    asm.b(0xC3);
    start
}

fn emit_vec_dot(asm: &mut X64Asm, trap: usize, fixups: &mut SimdFixups) -> usize {
    let start = asm.pos();
    // rcx = [rdi]; cmp rcx, [rsi]; jne trap
    asm.bytes(&[0x48, 0x8B, 0x0F, 0x48, 0x3B, 0x0E]);
    asm.jcc_to(CC_NE, trap);
    asm.bytes(&[0x48, 0x83, 0xC7, 0x20]); // add rdi, 32
    asm.bytes(&[0x48, 0x83, 0xC6, 0x20]); // add rsi, 32
    let sse_fb = emit_avx2_dispatch(asm, fixups);

    // === AVX2 + FMA path: 4x YMM accumulators = 16 f64s/iter ===
    asm.vxorpd_ymm(0, 0);
    asm.vxorpd_ymm(1, 1);
    asm.vxorpd_ymm(2, 2);
    asm.vxorpd_ymm(3, 3);

    let loop16 = asm.pos();
    asm.alu_ri(7, RCX, 16);
    let tail4 = asm.jcc_placeholder(CC_L);
    asm.vmovupd_load(4, RDI, 0);
    asm.vfmadd231pd_mem(0, 4, RSI, 0);
    asm.vmovupd_load(5, RDI, 32);
    asm.vfmadd231pd_mem(1, 5, RSI, 32);
    asm.vmovupd_load(6, RDI, 64);
    asm.vfmadd231pd_mem(2, 6, RSI, 64);
    asm.vmovupd_load(7, RDI, 96);
    asm.vfmadd231pd_mem(3, 7, RSI, 96);
    asm.alu_ri(0, RDI, 128);
    asm.alu_ri(0, RSI, 128);
    asm.alu_ri(5, RCX, 16);
    asm.jmp_to(loop16);

    let tail4_pos = asm.pos();
    asm.patch_rel32(tail4, tail4_pos);
    asm.vpd_rr(0x58, 0, 0, 1);
    asm.vpd_rr(0x58, 2, 2, 3);
    asm.vpd_rr(0x58, 0, 0, 2);

    let loop4 = asm.pos();
    asm.alu_ri(7, RCX, 4);
    let hreduce = asm.jcc_placeholder(CC_L);
    asm.vmovupd_load(4, RDI, 0);
    asm.vfmadd231pd_mem(0, 4, RSI, 0);
    asm.alu_ri(0, RDI, 32);
    asm.alu_ri(0, RSI, 32);
    asm.alu_ri(5, RCX, 4);
    asm.jmp_to(loop4);

    let hr_pos = asm.pos();
    asm.patch_rel32(hreduce, hr_pos);
    asm.hsum_ymm_to_xmm(0, 0, 1);
    asm.vzeroupper();
    let tail1_jump = asm.jmp_placeholder();

    // === SSE2 fallback ===
    let sse_pos = asm.pos();
    asm.patch_rel32(sse_fb, sse_pos);
    asm.xorpd_rr(0, 0);

    let tail1 = asm.pos();
    asm.patch_rel32(tail1_jump, tail1);
    asm.test_rr(RCX, RCX);
    let done = asm.jcc_placeholder(CC_E);
    asm.movsd_load_mem(1, RDI, 0);
    asm.sse_sd_mem(0x59, 1, RSI, 0);
    asm.sse_sd_rr(0x58, 0, 1);
    asm.alu_ri(0, RDI, 8);
    asm.alu_ri(0, RSI, 8);
    asm.dec_r(RCX);
    asm.jmp_to(tail1);

    let end = asm.pos();
    asm.patch_rel32(done, end);
    asm.b(0xC3);
    start
}

fn emit_vec_sq_dist(asm: &mut X64Asm, trap: usize, fixups: &mut SimdFixups) -> usize {
    let start = asm.pos();
    asm.bytes(&[0x48, 0x8B, 0x0F, 0x48, 0x3B, 0x0E]);
    asm.jcc_to(CC_NE, trap);
    asm.bytes(&[0x48, 0x83, 0xC7, 0x20]);
    asm.bytes(&[0x48, 0x83, 0xC6, 0x20]);
    let sse_fb = emit_avx2_dispatch(asm, fixups);

    // === AVX2 + FMA path: 4x YMM accumulators = 16 f64s/iter ===
    asm.vxorpd_ymm(0, 0);
    asm.vxorpd_ymm(1, 1);
    asm.vxorpd_ymm(2, 2);
    asm.vxorpd_ymm(3, 3);

    let loop16 = asm.pos();
    asm.alu_ri(7, RCX, 16);
    let tail4 = asm.jcc_placeholder(CC_L);
    asm.vmovupd_load(4, RDI, 0);
    asm.vpd_mem(0x5C, 4, 4, RSI, 0);
    asm.vfmadd231pd_rr(0, 4, 4);
    asm.vmovupd_load(5, RDI, 32);
    asm.vpd_mem(0x5C, 5, 5, RSI, 32);
    asm.vfmadd231pd_rr(1, 5, 5);
    asm.vmovupd_load(6, RDI, 64);
    asm.vpd_mem(0x5C, 6, 6, RSI, 64);
    asm.vfmadd231pd_rr(2, 6, 6);
    asm.vmovupd_load(7, RDI, 96);
    asm.vpd_mem(0x5C, 7, 7, RSI, 96);
    asm.vfmadd231pd_rr(3, 7, 7);
    asm.alu_ri(0, RDI, 128);
    asm.alu_ri(0, RSI, 128);
    asm.alu_ri(5, RCX, 16);
    asm.jmp_to(loop16);

    let tail4_pos = asm.pos();
    asm.patch_rel32(tail4, tail4_pos);
    asm.vpd_rr(0x58, 0, 0, 1);
    asm.vpd_rr(0x58, 2, 2, 3);
    asm.vpd_rr(0x58, 0, 0, 2);

    let loop4 = asm.pos();
    asm.alu_ri(7, RCX, 4);
    let hreduce = asm.jcc_placeholder(CC_L);
    asm.vmovupd_load(4, RDI, 0);
    asm.vpd_mem(0x5C, 4, 4, RSI, 0);
    asm.vfmadd231pd_rr(0, 4, 4);
    asm.alu_ri(0, RDI, 32);
    asm.alu_ri(0, RSI, 32);
    asm.alu_ri(5, RCX, 4);
    asm.jmp_to(loop4);

    let hr_pos = asm.pos();
    asm.patch_rel32(hreduce, hr_pos);
    asm.hsum_ymm_to_xmm(0, 0, 1);
    asm.vzeroupper();
    let tail1_jump = asm.jmp_placeholder();

    let sse_pos = asm.pos();
    asm.patch_rel32(sse_fb, sse_pos);
    asm.xorpd_rr(0, 0);

    let tail1 = asm.pos();
    asm.patch_rel32(tail1_jump, tail1);
    asm.test_rr(RCX, RCX);
    let done = asm.jcc_placeholder(CC_E);
    asm.movsd_load_mem(1, RDI, 0);
    asm.sse_sd_mem(0x5C, 1, RSI, 0);
    asm.sse_sd_rr(0x59, 1, 1);
    asm.sse_sd_rr(0x58, 0, 1);
    asm.alu_ri(0, RDI, 8);
    asm.alu_ri(0, RSI, 8);
    asm.dec_r(RCX);
    asm.jmp_to(tail1);

    let end = asm.pos();
    asm.patch_rel32(done, end);
    asm.b(0xC3);
    start
}

/// Single-pass fused `cosine_similarity(a, b)`: reads `a` and `b` once!
fn emit_vec_cosine(asm: &mut X64Asm, trap: usize, fixups: &mut SimdFixups) -> usize {
    let start = asm.pos();
    asm.bytes(&[0x48, 0x8B, 0x0F, 0x48, 0x3B, 0x0E]);
    asm.jcc_to(CC_NE, trap);
    asm.test_rr(RCX, RCX);
    asm.jcc_to(CC_E, trap);
    asm.bytes(&[0x48, 0x83, 0xC7, 0x20]);
    asm.bytes(&[0x48, 0x83, 0xC6, 0x20]);
    let sse_fb = emit_avx2_dispatch(asm, fixups);

    // AVX2+FMA fused single-pass: ymm0 = dot, ymm1 = na, ymm2 = nb
    asm.vxorpd_ymm(0, 0);
    asm.vxorpd_ymm(1, 1);
    asm.vxorpd_ymm(2, 2);

    let loop4 = asm.pos();
    asm.alu_ri(7, RCX, 4);
    let hr = asm.jcc_placeholder(CC_L);
    asm.vmovupd_load(4, RDI, 0);
    asm.vmovupd_load(5, RSI, 0);
    asm.vfmadd231pd_rr(0, 4, 5);
    asm.vfmadd231pd_rr(1, 4, 4);
    asm.vfmadd231pd_rr(2, 5, 5);
    asm.alu_ri(0, RDI, 32);
    asm.alu_ri(0, RSI, 32);
    asm.alu_ri(5, RCX, 4);
    asm.jmp_to(loop4);

    let hr_pos = asm.pos();
    asm.patch_rel32(hr, hr_pos);
    asm.hsum_ymm_to_xmm(0, 0, 3);
    asm.hsum_ymm_to_xmm(1, 1, 3);
    asm.hsum_ymm_to_xmm(2, 2, 3);
    asm.vzeroupper();
    let tail_jmp = asm.jmp_placeholder();

    let sse_pos = asm.pos();
    asm.patch_rel32(sse_fb, sse_pos);
    asm.xorpd_rr(0, 0);
    asm.xorpd_rr(1, 1);
    asm.xorpd_rr(2, 2);

    let tail1 = asm.pos();
    asm.patch_rel32(tail_jmp, tail1);
    asm.test_rr(RCX, RCX);
    let finish = asm.jcc_placeholder(CC_E);
    asm.movsd_load_mem(3, RDI, 0);
    asm.movsd_load_mem(4, RSI, 0);
    // xmm0 += a*b
    asm.movsd_rr(5, 3);
    asm.sse_sd_rr(0x59, 5, 4);
    asm.sse_sd_rr(0x58, 0, 5);
    // xmm1 += a*a
    asm.sse_sd_rr(0x59, 3, 3);
    asm.sse_sd_rr(0x58, 1, 3);
    // xmm2 += b*b
    asm.sse_sd_rr(0x59, 4, 4);
    asm.sse_sd_rr(0x58, 2, 4);
    asm.alu_ri(0, RDI, 8);
    asm.alu_ri(0, RSI, 8);
    asm.dec_r(RCX);
    asm.jmp_to(tail1);

    let fin_pos = asm.pos();
    asm.patch_rel32(finish, fin_pos);
    // denom = sqrt(na * nb); if denom == 0 -> trap
    asm.sse_sd_rr(0x59, 1, 2);
    asm.sse_sd_rr(0x51, 1, 1);
    asm.xorpd_rr(3, 3);
    asm.ucomisd_rr(1, 3);
    asm.jcc_to(CC_E, trap);
    asm.sse_sd_rr(0x5E, 0, 1); // divsd xmm0, xmm1
    asm.b(0xC3);
    start
}

/// Emit `vec_add` (`0x58`) or `vec_sub` (`0x5C`): `(rdi = a, rsi = b) -> rax`.
fn emit_vec_binop(
    asm: &mut X64Asm,
    trap: usize,
    alloc_vec: usize,
    op: u8,
    fixups: &mut SimdFixups,
) -> usize {
    let start = asm.pos();
    asm.bytes(&[0x48, 0x8B, 0x0F, 0x48, 0x3B, 0x0E]); // rcx = [rdi]; cmp rcx, [rsi]
    asm.jcc_to(CC_NE, trap);
    asm.push_reg(RDI);
    asm.push_reg(RSI);
    asm.push_reg(RCX);
    asm.mov_rr(RDI, RCX);
    asm.call_to(alloc_vec); // rax = out_vec
    asm.pop_reg(RCX);
    asm.pop_reg(RSI);
    asm.pop_reg(RDI);
    asm.push_reg(RAX); // save return ptr
    asm.mov_rr(RDX, RAX);
    asm.bytes(&[0x48, 0x83, 0xC7, 0x20]); // rdi += 32
    asm.bytes(&[0x48, 0x83, 0xC6, 0x20]); // rsi += 32
    asm.bytes(&[0x48, 0x83, 0xC2, 0x20]); // rdx += 32

    let sse_fb = emit_avx2_dispatch(asm, fixups);
    let loop4 = asm.pos();
    asm.alu_ri(7, RCX, 4);
    let end_avx = asm.jcc_placeholder(CC_L);
    asm.vmovupd_load(0, RDI, 0);
    asm.vpd_mem(op, 0, 0, RSI, 0);
    asm.vmovupd_store(RDX, 0, 0);
    asm.alu_ri(0, RDI, 32);
    asm.alu_ri(0, RSI, 32);
    asm.alu_ri(0, RDX, 32);
    asm.alu_ri(5, RCX, 4);
    asm.jmp_to(loop4);
    let end_avx_pos = asm.pos();
    asm.patch_rel32(end_avx, end_avx_pos);
    asm.vzeroupper();

    let tail1 = asm.pos();
    asm.patch_rel32(sse_fb, tail1);
    asm.test_rr(RCX, RCX);
    let done = asm.jcc_placeholder(CC_E);
    asm.movsd_load_mem(0, RDI, 0);
    asm.sse_sd_mem(op, 0, RSI, 0);
    asm.movsd_store_mem(RDX, 0, 0);
    asm.alu_ri(0, RDI, 8);
    asm.alu_ri(0, RSI, 8);
    asm.alu_ri(0, RDX, 8);
    asm.dec_r(RCX);
    asm.jmp_to(tail1);

    let end = asm.pos();
    asm.patch_rel32(done, end);
    asm.pop_reg(RAX);
    asm.b(0xC3);
    start
}

/// Emit `vec_scale(rdi = a, xmm0 = factor) -> rax`.
fn emit_vec_scale(asm: &mut X64Asm, alloc_vec: usize, fixups: &mut SimdFixups) -> usize {
    let start = asm.pos();
    asm.bytes(&[0x48, 0x8B, 0x0F]); // rcx = [rdi]
    asm.push_reg(RDI);
    asm.push_reg(RCX);
    asm.push_xmm(0);
    asm.mov_rr(RDI, RCX);
    asm.call_to(alloc_vec);
    asm.pop_xmm(0);
    asm.pop_reg(RCX);
    asm.pop_reg(RDI);
    asm.push_reg(RAX);
    asm.mov_rr(RDX, RAX);
    asm.bytes(&[0x48, 0x83, 0xC7, 0x20]);
    asm.bytes(&[0x48, 0x83, 0xC2, 0x20]);

    let sse_fb = emit_avx2_dispatch(asm, fixups);
    asm.vbroadcastsd(4, 0);
    let loop4 = asm.pos();
    asm.alu_ri(7, RCX, 4);
    let end_avx = asm.jcc_placeholder(CC_L);
    asm.vpd_mem(0x59, 1, 4, RDI, 0);
    asm.vmovupd_store(RDX, 0, 1);
    asm.alu_ri(0, RDI, 32);
    asm.alu_ri(0, RDX, 32);
    asm.alu_ri(5, RCX, 4);
    asm.jmp_to(loop4);
    let end_avx_pos = asm.pos();
    asm.patch_rel32(end_avx, end_avx_pos);
    asm.vzeroupper();

    let tail1 = asm.pos();
    asm.patch_rel32(sse_fb, tail1);
    asm.test_rr(RCX, RCX);
    let done = asm.jcc_placeholder(CC_E);
    asm.movsd_load_mem(1, RDI, 0);
    asm.sse_sd_rr(0x59, 1, 0);
    asm.movsd_store_mem(RDX, 0, 1);
    asm.alu_ri(0, RDI, 8);
    asm.alu_ri(0, RDX, 8);
    asm.dec_r(RCX);
    asm.jmp_to(tail1);

    let end = asm.pos();
    asm.patch_rel32(done, end);
    asm.pop_reg(RAX);
    asm.b(0xC3);
    start
}

fn push_str_blob(rodata_blobs: &mut Vec<(usize, Vec<u8>)>, s: &str) -> usize {
    let id = rodata_blobs.len();
    let mut blob = Vec::with_capacity(8 + s.len());
    blob.extend_from_slice(&(s.len() as u64).to_le_bytes());
    blob.extend_from_slice(s.as_bytes());
    rodata_blobs.push((8, blob));
    id
}

fn push_f64_blob(rodata_blobs: &mut Vec<(usize, Vec<u8>)>, v: f64) -> usize {
    let id = rodata_blobs.len();
    rodata_blobs.push((8, v.to_le_bytes().to_vec()));
    id
}

/// Emit `print_f64(xmm0 = val, rdi = newline_flag)` matching Rust/Blyx `Display`
/// in a single `write(1, buf, len)` syscall.
fn emit_print_f64(
    asm: &mut X64Asm,
    write_all: usize,
    rodata_blobs: &mut Vec<(usize, Vec<u8>)>,
    fixups: &mut SimdFixups,
) -> usize {
    let s_nan_nl = push_str_blob(rodata_blobs, "NaN\n");
    let s_nan = push_str_blob(rodata_blobs, "NaN");
    let s_inf_nl = push_str_blob(rodata_blobs, "inf\n");
    let s_inf = push_str_blob(rodata_blobs, "inf");
    let s_ninf_nl = push_str_blob(rodata_blobs, "-inf\n");
    let s_ninf = push_str_blob(rodata_blobs, "-inf");
    let c_scale_1e12 = push_f64_blob(rodata_blobs, 1_000_000_000_000.0);
    let c_half = push_f64_blob(rodata_blobs, 0.5);
    let c_max_exact = push_f64_blob(rodata_blobs, 9_007_199_254_740_992.0); // 2^53

    let start = asm.pos();
    asm.push_reg(RBP);
    asm.mov_rr(RBP, RSP);
    asm.push_reg(RBX);
    asm.alu_ri(5, RSP, 80); // 64-byte output buffer at [rbp - 80 .. rbp - 16]
    asm.mov_rr(RBX, RDI); // rbx = newline_flag

    // Check NaN: ucomisd xmm0, xmm0; jp print_nan (PF=1 is CC 0xA)
    asm.ucomisd_rr(0, 0);
    let is_nan = asm.jcc_placeholder(0xA);

    // Extract sign bit in r10, clear sign bit to get |val| in rax & xmm0
    asm.movq_gpr_xmm(RAX, 0);
    asm.mov_rr(R10, RAX); // sign bit is bit 63 of r10
    // Clear bit 63: shl rax, 1; shr rax, 1
    asm.shift_ri(4, RAX, 1);
    asm.shift_ri(5, RAX, 1); // logical shr 1
    asm.movq_xmm_gpr(0, RAX);

    // Check +inf / -inf (exponent = 0x7FF, mantissa = 0 => 0x7FF0_0000_0000_0000)
    asm.mov_ri(RCX, 0x7FF0_0000_0000_0000u64 as i64);
    asm.alu_rr(0x39, RAX, RCX);
    let is_inf = asm.jcc_placeholder(CC_E);

    // Check if |val| < 2^53 (can be formatted cleanly with integer + fractional digits)
    let p_max = asm.movsd_rip_placeholder(1);
    fixups.rodata_fixups.push((p_max, c_max_exact));
    asm.ucomisd_rr(0, 1);
    // If |val| >= 2^53, clamp/print as integer via u64? Even simpler: check exact int first;
    // for |val| < 2^53, r8 = int_part = floor(|val|), frac = |val| - int_part.
    let too_big = asm.jcc_placeholder(CC_AE);

    // r8 = trunc(|val|)
    asm.cvttsd2si(R8, 0);
    asm.cvtsi2sd(1, R8);
    // xmm2 = frac = |val| - r8
    asm.movsd_rr(2, 0);
    asm.sse_sd_rr(0x5C, 2, 1);
    // r9 = round(frac * 1e12)
    let p_sc = asm.movsd_rip_placeholder(3);
    fixups.rodata_fixups.push((p_sc, c_scale_1e12));
    asm.sse_sd_rr(0x59, 2, 3);
    let p_h = asm.movsd_rip_placeholder(3);
    fixups.rodata_fixups.push((p_h, c_half));
    asm.sse_sd_rr(0x58, 2, 3);
    asm.cvttsd2si(R9, 2);
    // Handle rounding carry: if r9 >= 1_000_000_000_000 { r9 -= 1e12; r8 += 1; }
    asm.mov_ri(RCX, 1_000_000_000_000);
    asm.alu_rr(0x39, R9, RCX);
    let no_carry = asm.jcc_placeholder(CC_L);
    asm.alu_rr(0x29, R9, RCX);
    asm.inc_r(R8);
    let format_num = asm.pos();
    asm.patch_rel32(no_carry, format_num);

    // Format backwards from buf_end = rbp - 16 using cursor r11
    asm.lea_rbp(R11, -16);
    // Optional newline
    asm.test_rr(RBX, RBX);
    let no_nl = asm.jcc_placeholder(CC_E);
    asm.dec_r(R11);
    asm.bytes(&[0x41, 0xC6, 0x03, 0x0A]); // mov byte [r11], '\n'
    let after_nl = asm.pos();
    asm.patch_rel32(no_nl, after_nl);

    // Fractional digits if r9 != 0
    asm.test_rr(R9, R9);
    let no_frac = asm.jcc_placeholder(CC_E);
    // Strip trailing decimal zeros from r9 while tracking remaining digit count (12 down to 0)
    asm.mov_ri(RSI, 12); // digit count
    asm.mov_ri(RCX, 10);
    let strip_loop = asm.pos();
    asm.mov_rr(RAX, R9);
    asm.bytes(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]); // div 10: rax=q, rdx=r
    asm.test_rr(RDX, RDX);
    let emit_frac_digits = asm.jcc_placeholder(CC_NE);
    asm.mov_rr(R9, RAX);
    asm.dec_r(RSI);
    asm.jmp_to(strip_loop);

    let frac_digits_pos = asm.pos();
    asm.patch_rel32(emit_frac_digits, frac_digits_pos);
    // Emit `rsi` digits from `r9` backwards
    let fdigit_loop = asm.pos();
    asm.mov_rr(RAX, R9);
    asm.bytes(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]);
    asm.mov_rr(R9, RAX);
    asm.bytes(&[0x80, 0xC2, 0x30]); // add dl, '0'
    asm.dec_r(R11);
    asm.bytes(&[0x41, 0x88, 0x13]); // mov [r11], dl
    asm.dec_r(RSI);
    asm.jcc_to(CC_NE, fdigit_loop);
    // Emit '.'
    asm.dec_r(R11);
    asm.bytes(&[0x41, 0xC6, 0x03, b'.']);

    let int_part_pos = asm.pos();
    asm.patch_rel32(no_frac, int_part_pos);
    // Emit integer part `r8` backwards
    asm.mov_ri(RCX, 10);
    let idigit_loop = asm.pos();
    asm.mov_rr(RAX, R8);
    asm.bytes(&[0x31, 0xD2, 0x48, 0xF7, 0xF1]);
    asm.mov_rr(R8, RAX);
    asm.bytes(&[0x80, 0xC2, 0x30]);
    asm.dec_r(R11);
    asm.bytes(&[0x41, 0x88, 0x13]);
    asm.test_rr(R8, R8);
    asm.jcc_to(CC_NE, idigit_loop);

    // Emit '-' if r10 < 0
    asm.test_rr(R10, R10);
    let no_sign = asm.jcc_placeholder(CC_NS);
    asm.dec_r(R11);
    asm.bytes(&[0x41, 0xC6, 0x03, b'-']);
    let do_write = asm.pos();
    asm.patch_rel32(no_sign, do_write);

    // write_all(rsi = r11, rdx = (rbp - 16) - r11)
    asm.mov_rr(RSI, R11);
    asm.lea_rbp(RDX, -16);
    asm.alu_rr(0x29, RDX, R11);
    asm.call_to(write_all);
    let epilogue = asm.jmp_placeholder();

    // Handle |val| >= 2^53 (fallback: print integer via cvttsd2si if < 2^63, else inf-like)
    let too_big_pos = asm.pos();
    asm.patch_rel32(too_big, too_big_pos);
    asm.cvttsd2si(R8, 0);
    asm.mov_ri(R9, 0);
    asm.jmp_to(format_num);

    // Handle NaN
    let nan_pos = asm.pos();
    asm.patch_rel32(is_nan, nan_pos);
    asm.test_rr(RBX, RBX);
    let nan_raw = asm.jcc_placeholder(CC_E);
    let p = asm.lea_rip_placeholder(RDI);
    fixups.rodata_fixups.push((p, s_nan_nl));
    let j_emit1 = asm.jmp_placeholder();
    let nan_raw_pos = asm.pos();
    asm.patch_rel32(nan_raw, nan_raw_pos);
    let p = asm.lea_rip_placeholder(RDI);
    fixups.rodata_fixups.push((p, s_nan));
    let j_emit2 = asm.jmp_placeholder();

    // Handle +/-inf
    let inf_pos = asm.pos();
    asm.patch_rel32(is_inf, inf_pos);
    asm.test_rr(R10, R10);
    let pos_inf = asm.jcc_placeholder(CC_NS);
    asm.test_rr(RBX, RBX);
    let ninf_raw = asm.jcc_placeholder(CC_E);
    let p = asm.lea_rip_placeholder(RDI);
    fixups.rodata_fixups.push((p, s_ninf_nl));
    let j_emit3 = asm.jmp_placeholder();
    let ninf_raw_pos = asm.pos();
    asm.patch_rel32(ninf_raw, ninf_raw_pos);
    let p = asm.lea_rip_placeholder(RDI);
    fixups.rodata_fixups.push((p, s_ninf));
    let j_emit4 = asm.jmp_placeholder();
    let pos_inf_pos = asm.pos();
    asm.patch_rel32(pos_inf, pos_inf_pos);
    asm.test_rr(RBX, RBX);
    let pinf_raw = asm.jcc_placeholder(CC_E);
    let p = asm.lea_rip_placeholder(RDI);
    fixups.rodata_fixups.push((p, s_inf_nl));
    let j_emit5 = asm.jmp_placeholder();
    let pinf_raw_pos = asm.pos();
    asm.patch_rel32(pinf_raw, pinf_raw_pos);
    let p = asm.lea_rip_placeholder(RDI);
    fixups.rodata_fixups.push((p, s_inf));

    let emit_special = asm.pos();
    for j in [j_emit1, j_emit2, j_emit3, j_emit4, j_emit5] {
        asm.patch_rel32(j, emit_special);
    }
    asm.bytes(&[0x48, 0x8B, 0x17, 0x48, 0x8D, 0x77, 0x08]); // rdx=[rdi], rsi=rdi+8
    asm.call_to(write_all);

    let epi_pos = asm.pos();
    asm.patch_rel32(epilogue, epi_pos);
    asm.alu_ri(0, RSP, 80);
    asm.pop_reg(RBX);
    asm.pop_reg(RBP);
    asm.b(0xC3);
    start
}
