use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::hook;
use crate::logger;
use crate::win32::{
    FlushInstructionCache, GetCurrentProcess, VirtualProtect, LPVOID, PAGE_EXECUTE_READWRITE,
};

const AOB_INTEGRATE_RUN_VEL: [u8; 24] = [
    0x48, 0x8B, 0xC4, 0x48, 0x89, 0x58, 0x08, 0x57, 0x48, 0x81, 0xEC, 0xB0, 0x00, 0x00, 0x00,
    0xF3, 0x0F, 0x10, 0x99, 0x48, 0x0E, 0x00, 0x00, 0x48,
];

const AOB_STATE_WALK: [u8; 24] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10, 0x57, 0x48, 0x83, 0xEC, 0x70,
    0x81, 0x89, 0xE0, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00,
];

const AOB_STATE_RUN: [u8; 24] = [
    0x4C, 0x8B, 0xDC, 0x49, 0x89, 0x73, 0x20, 0x57, 0x48, 0x81, 0xEC, 0xF0, 0x00, 0x00, 0x00,
    0x0F, 0xB6, 0x81, 0x36, 0x0E, 0x00, 0x00, 0x33, 0xF6,
];

const AOB_STATE_JUMP: [u8; 24] = [
    0x48, 0x8B, 0xC4, 0x55, 0x57, 0x48, 0x8D, 0x68, 0xA8, 0x48, 0x81, 0xEC, 0x48, 0x01, 0x00,
    0x00, 0x44, 0x8B, 0x81, 0xE0, 0x10, 0x00, 0x00, 0x48,
];

const AOB_WALL_JUMP: [u8; 24] = [
    0xF3, 0x0F, 0x10, 0x05, 0x14, 0x68, 0x7B, 0x00, 0x09, 0x9F, 0x30, 0x0E, 0x00, 0x00, 0xF3,
    0x0F, 0x59, 0x05, 0x46, 0x16, 0x2C, 0x00, 0x66, 0x44,
];

const AOB_DASH_TIER3: [u8; 24] = [
    0x00, 0x00, 0x44, 0x0F, 0x2F, 0xC1, 0xF3, 0x0F, 0x10, 0x05, 0x0A, 0x74, 0x7B, 0x00, 0xF3,
    0x0F, 0x59, 0x05, 0x06, 0xB8, 0x2F, 0x00, 0x76, 0x0A,
];

const AOB_RUN_YAW_TURN: [u8; 24] = [
    0x7B, 0x00, 0xFF, 0xC8, 0x48, 0x63, 0xC8, 0xF3, 0x0F, 0x10, 0x94, 0x8D, 0xF8, 0x82, 0x7A,
    0x00, 0xF3, 0x41, 0x0F, 0x5C, 0xD1, 0xE8, 0x0A, 0x6B,
];

const AOB_VFX_POOL1_UPDATE: [u8; 32] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x6C, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18,
    0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83, 0xEC, 0x20, 0x44, 0x8B,
    0x3D, 0xE5,
];

const AOB_VFX_POOL2_DIV_BLOCK: [u8; 24] = [
    0x8B, 0x0D, 0x3D, 0xAD, 0x7E, 0x00, 0x85, 0xC9, 0x74, 0x12, 0x8B, 0x05, 0x03, 0xCA, 0x9D,
    0x00, 0x33, 0xD2, 0xF7, 0xF1, 0x85, 0xD2, 0x0F, 0x85,
];

const AOB_ESP03_VBD_CMP: [u8; 24] = [
    0x80, 0x3D, 0x33, 0xCB, 0x9C, 0x00, 0x01, 0x0F, 0x28, 0x7C, 0x24, 0x70, 0x48, 0x8B, 0x9C,
    0x24, 0xA0, 0x00, 0x00, 0x00, 0x75, 0x0A, 0xF3, 0x0F,
];

const AOB_ESP05_VBD_CMP: [u8; 24] = [
    0x80, 0x3D, 0x96, 0xC7, 0x9C, 0x00, 0x01, 0xF3, 0x44, 0x0F, 0x10, 0x05, 0x50, 0x37, 0x4D,
    0x00, 0x75, 0x0A, 0xF3, 0x0F, 0x10, 0x3D, 0x46, 0x39,
];

const AOB_ESP17_VBD_CMP: [u8; 24] = [
    0x80, 0x3D, 0x1F, 0x6C, 0x9C, 0x00, 0x01, 0x75, 0x08, 0xF3, 0x0F, 0x10, 0x35, 0xD8, 0xDD,
    0x4C, 0x00, 0xF3, 0x0F, 0x59, 0x35, 0xA0, 0x44, 0x4D,
];

const AOB_ITEM_UPDATE: [u8; 27] = [
    0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x05, 0xE4, 0x38, 0x6D, 0x00, 0x48, 0x8B, 0xD9,
    0xC1, 0xE8, 0x0E, 0xA8, 0x01, 0x75, 0x05, 0xE8, 0x15, 0x0B, 0x00, 0x00,
];

const PROLOGUE_ITEM_TICK_LOGIC: [u8; 16] = [
    0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0xD9, 0x0F, 0xB6, 0x89, 0x34, 0x0E, 0x00,
    0x00,
];

const AOB_CARRY_THROWN_FLIGHT: [u8; 24] = [
    0x40, 0x53, 0x48, 0x83, 0xEC, 0x60, 0x48, 0x8B, 0xD9, 0x0F, 0x29, 0x74, 0x24, 0x50, 0x48,
    0x8D, 0x91, 0x10, 0x0E, 0x00, 0x00, 0x48, 0x8B, 0x89,
];

const AOB_CARRY_WATER_BOB: [u8; 24] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, 0x57, 0x48, 0x83, 0xEC, 0x70, 0x0F, 0xBF, 0x81, 0x52, 0x0D,
    0x00, 0x00, 0x48, 0x8B, 0xD9, 0x0F, 0x29, 0x74, 0x24,
];

const AOB_MOTION_BLUR_CALL: [u8; 24] = [
    0x8B, 0x43, 0x20, 0x48, 0x0F, 0xBA, 0xE0, 0x08, 0x73, 0x08, 0x48, 0x8B, 0xCB, 0xE8, 0xE4,
    0x13, 0x00, 0x00, 0x8B, 0x43, 0x20, 0x48, 0x0F, 0xBA,
];

const AOB_DOF_BLUR_CALL: [u8; 24] = [
    0xF6, 0x43, 0x20, 0x08, 0x74, 0x0B, 0x48, 0x8B, 0xCB, 0xE8, 0xF5, 0xCB, 0xFF, 0xFF, 0x40,
    0xB7, 0x01, 0xF6, 0x43, 0x20, 0x80, 0x74, 0x0B, 0x48,
];

const AOB_BLOOM_CALL: [u8; 20] = [
    0xF6, 0x43, 0x20, 0x02, 0x74, 0x08, 0x48, 0x8B, 0xCB, 0xE8, 0x36, 0xDD, 0xFF, 0xFF, 0x8B,
    0x43, 0x20, 0x48, 0x0F, 0xBA,
];

const RUN_YAW_TURN_60FPS_ORIG: f32 = 1.30384;
const RUN_YAW_TURN_60FPS_FIXED: f32 = 1.4522774; // 2.0 - sqrt(0.30)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicsTargets {
    pub integrate_run_vel: usize,
    pub state_walk: usize,
    pub state_run: usize,
    pub state_jump: usize,
    pub wall_jump_mulss_opcode: usize,
    pub dash_tier3_mulss_opcode: usize,
    pub run_yaw_turn_60fps: usize,
    pub vfx_pool1_update: usize,
    pub vfx2_divisor: usize,
    pub game_frame_counter: usize,
    pub esp03_vbd_imm: usize,
    pub esp05_vbd_imm: usize,
    pub esp17_vbd_imm: usize,
    pub item_tick_logic: usize,
    pub carry_thrown_flight: usize,
    pub carry_water_bob: usize,
    pub motion_blur_jae: usize,
    pub dof_blur_je: usize,
    pub bloom_je: usize,
}

static PHYSICS_FIX_ENABLED: AtomicBool = AtomicBool::new(true);
static DEBUG_TELEMETRY: AtomicBool = AtomicBool::new(false);
static TRAMP_INTEGRATE_RUN_VEL: AtomicUsize = AtomicUsize::new(0);
static TRAMP_STATE_WALK: AtomicUsize = AtomicUsize::new(0);
static TRAMP_STATE_RUN: AtomicUsize = AtomicUsize::new(0);
static TRAMP_STATE_JUMP: AtomicUsize = AtomicUsize::new(0);
static WALL_JUMP_OPCODE_ADDR: AtomicUsize = AtomicUsize::new(0);
static DASH_TIER3_OPCODE_ADDR: AtomicUsize = AtomicUsize::new(0);
static RUN_YAW_TURN_ADDR: AtomicUsize = AtomicUsize::new(0);
static TRAMP_VFX_POOL1_UPDATE: AtomicUsize = AtomicUsize::new(0);
static VFX2_DIVISOR_ADDR: AtomicUsize = AtomicUsize::new(0);
static GAME_FRAME_COUNTER_ADDR: AtomicUsize = AtomicUsize::new(0);
static ESP03_VBD_IMM_ADDR: AtomicUsize = AtomicUsize::new(0);
static ESP05_VBD_IMM_ADDR: AtomicUsize = AtomicUsize::new(0);
static ESP17_VBD_IMM_ADDR: AtomicUsize = AtomicUsize::new(0);
static TRAMP_ITEM_TICK_LOGIC: AtomicUsize = AtomicUsize::new(0);
static TRAMP_CARRY_THROWN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
static TRAMP_CARRY_WATER_BOB: AtomicUsize = AtomicUsize::new(0);
static MOTION_BLUR_JAE_ADDR: AtomicUsize = AtomicUsize::new(0);
static DOF_BLUR_JE_ADDR: AtomicUsize = AtomicUsize::new(0);
static BLOOM_JE_ADDR: AtomicUsize = AtomicUsize::new(0);

struct TelemState {
    window_start: Instant,
    last_pos: (f32, f32),
    accum_dist: f32,
    last_is_60: bool,
    last_state: u8,
}

static TELEM: Mutex<Option<TelemState>> = Mutex::new(None);

/// Returns the `(va_start, virtual_size)` of `.text` in a loaded PE image.
pub unsafe fn find_text_section_in_image(module_base: *const u8) -> Option<(usize, usize)> {
    if module_base.is_null() {
        return None;
    }
    let dos = std::slice::from_raw_parts(module_base, 0x40);
    if dos[0..2] != *b"MZ" {
        return None;
    }
    let pe_off = u32::from_le_bytes(dos[0x3C..0x40].try_into().ok()?) as usize;
    let pe_hdr = std::slice::from_raw_parts(module_base.add(pe_off), 24);
    if pe_hdr[0..4] != *b"PE\0\0" {
        return None;
    }
    let nsec = u16::from_le_bytes(pe_hdr[6..8].try_into().ok()?) as usize;
    let opt_size = u16::from_le_bytes(pe_hdr[20..22].try_into().ok()?) as usize;
    let sec_base = module_base.add(pe_off + 24 + opt_size);

    for idx in 0..nsec {
        let sec = std::slice::from_raw_parts(sec_base.add(idx * 40), 40);
        if &sec[0..6] == b".text\0" {
            let vsize = u32::from_le_bytes(sec[8..12].try_into().ok()?) as usize;
            let vrva = u32::from_le_bytes(sec[12..16].try_into().ok()?) as usize;
            return Some((module_base as usize + vrva, vsize));
        }
    }
    None
}

/// Returns the byte offset of `pattern` in `haystack` only if it occurs exactly once.
pub fn find_unique_pattern(haystack: &[u8], pattern: &[u8]) -> Option<usize> {
    if pattern.is_empty() || haystack.len() < pattern.len() {
        return None;
    }
    let first = haystack.windows(pattern.len()).position(|w| w == pattern)?;
    if haystack[first + 1..]
        .windows(pattern.len())
        .any(|w| w == pattern)
    {
        return None;
    }
    Some(first)
}

/// Decodes an x64 RIP-relative `i32` displacement at `disp_off` within an instruction ending at `next_off`.
fn resolve_rip_disp32(text_bytes: &[u8], base_va: usize, disp_off: usize, next_off: usize) -> Option<usize> {
    let disp = i32::from_le_bytes(text_bytes.get(disp_off..disp_off + 4)?.try_into().ok()?) as isize;
    Some(base_va.wrapping_add(next_off).wrapping_add_signed(disp))
}

/// Scans `.text` for movement, physics, VFX, dropped item, and carryable pot targets.
pub fn scan_physics_targets(text_bytes: &[u8], text_base: usize, image_base: usize) -> PhysicsTargets {
    let find_va = |pat: &[u8]| -> usize {
        find_unique_pattern(text_bytes, pat)
            .map(|off| text_base + off)
            .unwrap_or(0)
    };

    let wall_jump_mulss_opcode = find_unique_pattern(text_bytes, &AOB_WALL_JUMP)
        .filter(|&off| text_bytes[off + 14..off + 18] == [0xF3, 0x0F, 0x59, 0x05])
        .map(|off| text_base + off + 16)
        .unwrap_or(0);

    let dash_tier3_mulss_opcode = find_unique_pattern(text_bytes, &AOB_DASH_TIER3)
        .filter(|&off| text_bytes[off + 14..off + 18] == [0xF3, 0x0F, 0x59, 0x05])
        .map(|off| text_base + off + 16)
        .unwrap_or(0);

    let run_yaw_turn_60fps = find_unique_pattern(text_bytes, &AOB_RUN_YAW_TURN)
        .and_then(|off| {
            let rva = u32::from_le_bytes(text_bytes[off + 12..off + 16].try_into().ok()?) as usize;
            Some(image_base + rva)
        })
        .unwrap_or(0);

    let (vfx2_divisor, game_frame_counter) = find_unique_pattern(text_bytes, &AOB_VFX_POOL2_DIV_BLOCK)
        .and_then(|off| {
            let div = resolve_rip_disp32(text_bytes, text_base, off + 2, off + 6)?;
            let fc = resolve_rip_disp32(text_bytes, text_base, off + 12, off + 16)?;
            Some((div, fc))
        })
        .unwrap_or((0, 0));

    let find_cmp_imm = |pat: &[u8]| -> usize {
        find_unique_pattern(text_bytes, pat)
            .filter(|&off| text_bytes[off + 6] == 0x01)
            .map(|off| text_base + off + 6)
            .unwrap_or(0)
    };

    let item_tick_logic = find_unique_pattern(text_bytes, &AOB_ITEM_UPDATE)
        .and_then(|off| resolve_rip_disp32(text_bytes, text_base, off + 23, off + 27))
        .unwrap_or(0);

    let motion_blur_jae = find_unique_pattern(text_bytes, &AOB_MOTION_BLUR_CALL)
        .filter(|&off| text_bytes[off + 8] == 0x73)
        .map(|off| text_base + off + 8)
        .unwrap_or(0);

    let dof_blur_je = find_unique_pattern(text_bytes, &AOB_DOF_BLUR_CALL)
        .filter(|&off| text_bytes[off + 4] == 0x74)
        .map(|off| text_base + off + 4)
        .unwrap_or(0);

    let bloom_je = find_unique_pattern(text_bytes, &AOB_BLOOM_CALL)
        .filter(|&off| text_bytes[off + 4] == 0x74)
        .map(|off| text_base + off + 4)
        .unwrap_or(0);

    PhysicsTargets {
        integrate_run_vel: find_va(&AOB_INTEGRATE_RUN_VEL),
        state_walk: find_va(&AOB_STATE_WALK),
        state_run: find_va(&AOB_STATE_RUN),
        state_jump: find_va(&AOB_STATE_JUMP),
        wall_jump_mulss_opcode,
        dash_tier3_mulss_opcode,
        run_yaw_turn_60fps,
        vfx_pool1_update: find_va(&AOB_VFX_POOL1_UPDATE),
        vfx2_divisor,
        game_frame_counter,
        esp03_vbd_imm: find_cmp_imm(&AOB_ESP03_VBD_CMP),
        esp05_vbd_imm: find_cmp_imm(&AOB_ESP05_VBD_CMP),
        esp17_vbd_imm: find_cmp_imm(&AOB_ESP17_VBD_CMP),
        item_tick_logic,
        carry_thrown_flight: find_va(&AOB_CARRY_THROWN_FLIGHT),
        carry_water_bob: find_va(&AOB_CARRY_WATER_BOB),
        motion_blur_jae,
        dof_blur_je,
        bloom_je,
    }
}

/// Installs the movement, animation, VFX, item, carryable pot, and post-process patches inside `main.dll`.
pub unsafe fn install(
    main_dll_base: usize,
    enabled: bool,
    debug_telemetry: bool,
    disable_motion_blur: bool,
    disable_dof_blur: bool,
    disable_bloom: bool,
) {
    PHYSICS_FIX_ENABLED.store(enabled, Ordering::Relaxed);
    DEBUG_TELEMETRY.store(debug_telemetry, Ordering::Relaxed);

    let Some((text_va, text_size)) = find_text_section_in_image(main_dll_base as *const u8) else {
        logger::log("WARN: could not locate .text section in main.dll for physics_fix");
        return;
    };

    let text_bytes = std::slice::from_raw_parts(text_va as *const u8, text_size);
    let targets = scan_physics_targets(text_bytes, text_va, main_dll_base);

    logger::log(&format!(
        "physics_fix scan (main=0x{main_dll_base:X}): integrate_run_vel=0x{:X}, state_walk=0x{:X}, state_run=0x{:X}, state_jump=0x{:X}, wall_jump_op=0x{:X}, dash_tier3_op=0x{:X}, run_yaw_turn=0x{:X}",
        targets.integrate_run_vel,
        targets.state_walk,
        targets.state_run,
        targets.state_jump,
        targets.wall_jump_mulss_opcode,
        targets.dash_tier3_mulss_opcode,
        targets.run_yaw_turn_60fps
    ));
    logger::log(&format!(
        "physics_fix pot/vfx/blur scan: vfx_pool1=0x{:X}, vfx2_div=0x{:X}, frame_ctr=0x{:X}, esp03=0x{:X}, esp05=0x{:X}, esp17=0x{:X}, item_tick=0x{:X}, carry_throw=0x{:X}, carry_bob=0x{:X}, motion_blur_jae=0x{:X}, dof_blur_je=0x{:X}, bloom_je=0x{:X}",
        targets.vfx_pool1_update,
        targets.vfx2_divisor,
        targets.game_frame_counter,
        targets.esp03_vbd_imm,
        targets.esp05_vbd_imm,
        targets.esp17_vbd_imm,
        targets.item_tick_logic,
        targets.carry_thrown_flight,
        targets.carry_water_bob,
        targets.motion_blur_jae,
        targets.dof_blur_je,
        targets.bloom_je,
    ));

    let detours: [(usize, &[u8], usize, &AtomicUsize, &str); 8] = [
        (
            targets.integrate_run_vel,
            &AOB_INTEGRATE_RUN_VEL[..15],
            hook_integrate_run_vel as *const () as usize,
            &TRAMP_INTEGRATE_RUN_VEL,
            "IntegrateRunVelocity",
        ),
        (
            targets.state_walk,
            &AOB_STATE_WALK[..15],
            hook_state_walk as *const () as usize,
            &TRAMP_STATE_WALK,
            "StateWalk",
        ),
        (
            targets.state_run,
            &AOB_STATE_RUN[..15],
            hook_state_run as *const () as usize,
            &TRAMP_STATE_RUN,
            "StateRun",
        ),
        (
            targets.state_jump,
            &AOB_STATE_JUMP[..16],
            hook_state_jump as *const () as usize,
            &TRAMP_STATE_JUMP,
            "StateJump",
        ),
        (
            targets.vfx_pool1_update,
            &AOB_VFX_POOL1_UPDATE[..15],
            hook_vfx_pool1_update as *const () as usize,
            &TRAMP_VFX_POOL1_UPDATE,
            "VfxPool1_Update",
        ),
        (
            targets.item_tick_logic,
            &PROLOGUE_ITEM_TICK_LOGIC,
            hook_item_tick_logic as *const () as usize,
            &TRAMP_ITEM_TICK_LOGIC,
            "cItemObj_TickLogic",
        ),
        (
            targets.carry_thrown_flight,
            &AOB_CARRY_THROWN_FLIGHT[..14],
            hook_carry_thrown_flight as *const () as usize,
            &TRAMP_CARRY_THROWN_FLIGHT,
            "cCarryObj_ThrownFlight",
        ),
        (
            targets.carry_water_bob,
            &AOB_CARRY_WATER_BOB[..17],
            hook_carry_water_bob as *const () as usize,
            &TRAMP_CARRY_WATER_BOB,
            "cCarryObj_WaterBob",
        ),
    ];

    for (target, prologue, detour, slot, label) in detours {
        if target != 0 {
            match hook::install_detour(target, prologue, detour) {
                Ok(tramp) => slot.store(tramp, Ordering::Release),
                Err(e) => logger::log(&format!("WARN: {label} detour failed: {e}")),
            }
        }
    }

    if targets.vfx2_divisor != 0 {
        VFX2_DIVISOR_ADDR.store(targets.vfx2_divisor, Ordering::Release);
    }
    if targets.game_frame_counter != 0 {
        GAME_FRAME_COUNTER_ADDR.store(targets.game_frame_counter, Ordering::Release);
    }

    let byte_patches: [(usize, &AtomicUsize, u8, u8, &str); 5] = [
        (targets.wall_jump_mulss_opcode, &WALL_JUMP_OPCODE_ADDR, 0x59, 0x10, "Wall-jump"),
        (targets.dash_tier3_mulss_opcode, &DASH_TIER3_OPCODE_ADDR, 0x59, 0x10, "Dash-tier3"),
        (targets.esp03_vbd_imm, &ESP03_VBD_IMM_ADDR, 0x01, 0x00, "esp03_vbd_imm"),
        (targets.esp05_vbd_imm, &ESP05_VBD_IMM_ADDR, 0x01, 0x00, "esp05_vbd_imm"),
        (targets.esp17_vbd_imm, &ESP17_VBD_IMM_ADDR, 0x01, 0x00, "esp17_vbd_imm"),
    ];
    for (addr, slot, orig_byte, patched_byte, label) in byte_patches {
        if addr != 0 {
            slot.store(addr, Ordering::Release);
            apply_byte_patch(addr, enabled, orig_byte, patched_byte, label);
        }
    }

    if targets.run_yaw_turn_60fps != 0 {
        RUN_YAW_TURN_ADDR.store(targets.run_yaw_turn_60fps, Ordering::Release);
        apply_run_yaw_turn_patch(targets.run_yaw_turn_60fps, enabled);
    }

    if targets.motion_blur_jae != 0 {
        MOTION_BLUR_JAE_ADDR.store(targets.motion_blur_jae, Ordering::Release);
        apply_byte_patch(targets.motion_blur_jae, disable_motion_blur, 0x73, 0xEB, "Motion-blur");
    }

    if targets.dof_blur_je != 0 {
        DOF_BLUR_JE_ADDR.store(targets.dof_blur_je, Ordering::Release);
        apply_byte_patch(targets.dof_blur_je, disable_dof_blur, 0x74, 0xEB, "DOF-blur");
    }

    if targets.bloom_je != 0 {
        BLOOM_JE_ADDR.store(targets.bloom_je, Ordering::Release);
        apply_byte_patch(targets.bloom_je, disable_bloom, 0x74, 0xEB, "Bloom");
    }

    sync_vfx_divisor();
}

/// Enables or disables the screen motion-blur / frame-accumulation pass (`0x3DA440`) dynamically.
pub fn set_disable_motion_blur(disable: bool) {
    let addr = MOTION_BLUR_JAE_ADDR.load(Ordering::Acquire);
    if addr != 0 {
        unsafe { apply_byte_patch(addr, disable, 0x73, 0xEB, "Motion-blur") };
    }
    logger::log(&format!("disable_motion_blur -> {disable}"));
}

/// Enables or disables the Bokashi depth-of-field blur pass (`0x3D5BE0`) dynamically.
pub fn set_disable_dof_blur(disable: bool) {
    let addr = DOF_BLUR_JE_ADDR.load(Ordering::Acquire);
    if addr != 0 {
        unsafe { apply_byte_patch(addr, disable, 0x74, 0xEB, "DOF-blur") };
    }
    logger::log(&format!("disable_dof_blur -> {disable}"));
}

/// Enables or disables the Bloom glow pass (`0x3D6D80`) dynamically.
pub fn set_disable_bloom(disable: bool) {
    let addr = BLOOM_JE_ADDR.load(Ordering::Acquire);
    if addr != 0 {
        unsafe { apply_byte_patch(addr, disable, 0x74, 0xEB, "Bloom") };
    }
    logger::log(&format!("disable_bloom -> {disable}"));
}

/// Enables or disables 500 ms movement telemetry logging dynamically.
pub fn set_debug_telemetry(enabled: bool) {
    DEBUG_TELEMETRY.store(enabled, Ordering::Relaxed);
}

/// Updates `fix_movement_physics` dynamically (e.g. on config reload).
pub fn set_enabled(enabled: bool) {
    PHYSICS_FIX_ENABLED.store(enabled, Ordering::Relaxed);
    let byte_patches: [(&AtomicUsize, u8, u8, &str); 5] = [
        (&WALL_JUMP_OPCODE_ADDR, 0x59, 0x10, "Wall-jump"),
        (&DASH_TIER3_OPCODE_ADDR, 0x59, 0x10, "Dash-tier3"),
        (&ESP03_VBD_IMM_ADDR, 0x01, 0x00, "esp03_vbd_imm"),
        (&ESP05_VBD_IMM_ADDR, 0x01, 0x00, "esp05_vbd_imm"),
        (&ESP17_VBD_IMM_ADDR, 0x01, 0x00, "esp17_vbd_imm"),
    ];
    for (slot, orig_byte, patched_byte, label) in byte_patches {
        let addr = slot.load(Ordering::Acquire);
        if addr != 0 {
            unsafe { apply_byte_patch(addr, enabled, orig_byte, patched_byte, label) };
        }
    }
    let yaw_addr = RUN_YAW_TURN_ADDR.load(Ordering::Acquire);
    if yaw_addr != 0 {
        unsafe { apply_run_yaw_turn_patch(yaw_addr, enabled) };
    }
    sync_vfx_divisor();
    logger::log(&format!("physics_fix enabled -> {enabled}"));
}

/// Synchronizes the built-in VFX Pool 2 30 Hz divisor (`0x978F50`) with the current FPS mode.
pub fn sync_vfx_divisor() {
    let div_addr = VFX2_DIVISOR_ADDR.load(Ordering::Acquire);
    if div_addr == 0 {
        return;
    }
    let desired: u32 = if is_active() { 2 } else { 0 };
    unsafe {
        if ptr::read_volatile(div_addr as *const u32) != desired {
            ptr::write_volatile(div_addr as *mut u32, desired);
        }
    }
}

unsafe fn apply_run_yaw_turn_patch(addr: usize, enable: bool) {
    let cur = ptr::read_volatile(addr as *const f32);
    if (cur - RUN_YAW_TURN_60FPS_ORIG).abs() >= 0.002
        && (cur - RUN_YAW_TURN_60FPS_FIXED).abs() >= 0.002
    {
        logger::log(&format!(
            "WARN: unexpected Run-yaw-turn 60fps value {cur:.5} at 0x{addr:X}"
        ));
        return;
    }
    let target = if enable {
        RUN_YAW_TURN_60FPS_FIXED
    } else {
        RUN_YAW_TURN_60FPS_ORIG
    };
    if (cur - target).abs() < 1e-6 {
        return;
    }
    let mut old_protect: u32 = 0;
    if VirtualProtect(addr as LPVOID, 4, PAGE_EXECUTE_READWRITE, &mut old_protect) == 0 {
        logger::log("WARN: VirtualProtect failed for Run-yaw-turn patch");
        return;
    }
    ptr::write_volatile(addr as *mut f32, target);
    let mut unused: u32 = 0;
    VirtualProtect(addr as LPVOID, 4, old_protect, &mut unused);
    logger::log(&format!(
        "Run-yaw-turn 60fps patched at 0x{addr:X}: {cur:.5} -> {target:.5}"
    ));
}

unsafe fn apply_byte_patch(
    addr: usize,
    enable: bool,
    orig_byte: u8,
    patched_byte: u8,
    label: &str,
) {
    let target_byte = if enable { patched_byte } else { orig_byte };
    let cur = ptr::read_volatile(addr as *const u8);
    if cur == target_byte {
        return;
    }
    if cur != orig_byte && cur != patched_byte {
        logger::log(&format!(
            "WARN: unexpected {label} byte 0x{cur:02X} at 0x{addr:X}"
        ));
        return;
    }
    let mut old_protect: u32 = 0;
    if VirtualProtect(addr as LPVOID, 1, PAGE_EXECUTE_READWRITE, &mut old_protect) == 0 {
        logger::log(&format!("WARN: VirtualProtect failed for {label} patch"));
        return;
    }
    ptr::write_volatile(addr as *mut u8, target_byte);
    let mut unused: u32 = 0;
    VirtualProtect(addr as LPVOID, 1, old_protect, &mut unused);
    FlushInstructionCache(GetCurrentProcess(), addr as *const c_void, 1);
    logger::log(&format!(
        "{label} byte patched at 0x{addr:X}: 0x{cur:02X} -> 0x{target_byte:02X}"
    ));
}

#[inline]
fn is_active() -> bool {
    PHYSICS_FIX_ENABLED.load(Ordering::Relaxed) && hook::is_60fps_active()
}

/// Phase-locks 30 Hz-throttled subsystems to the game's frame counter on odd 60 FPS frames.
#[inline]
fn should_skip_odd_frame() -> bool {
    if !is_active() {
        return false;
    }
    let fc_addr = GAME_FRAME_COUNTER_ADDR.load(Ordering::Acquire);
    let fc = if fc_addr != 0 {
        unsafe { ptr::read_volatile(fc_addr as *const u32) }
    } else {
        hook::frame_counter()
    };
    (fc & 1) != 0
}

unsafe extern "C" fn hook_integrate_run_vel(pl: *mut u8) {
    let tramp = TRAMP_INTEGRATE_RUN_VEL.load(Ordering::Acquire);
    if tramp == 0 {
        return;
    }
    let orig: unsafe extern "C" fn(*mut u8) = std::mem::transmute(tramp);

    if !is_active() || pl.is_null() {
        orig(pl);
        return;
    }

    let pos_ptr = ptr::read_volatile(pl.add(0xA8) as *const *mut f32);
    if pos_ptr.is_null() {
        orig(pl);
        return;
    }

    let old_x = ptr::read_volatile(pos_ptr);
    let old_z = ptr::read_volatile(pos_ptr.add(2));

    orig(pl);

    let pos_after = ptr::read_volatile(pl.add(0xA8) as *const *mut f32);
    if !pos_after.is_null() {
        let new_x = ptr::read_volatile(pos_after);
        let new_z = ptr::read_volatile(pos_after.add(2));
        ptr::write_volatile(pos_after, old_x + (new_x - old_x) * 0.5);
        ptr::write_volatile(pos_after.add(2), old_z + (new_z - old_z) * 0.5);
    }
}

unsafe extern "C" fn hook_state_walk(pl: *mut u8) {
    let tramp = TRAMP_STATE_WALK.load(Ordering::Acquire);
    if tramp == 0 {
        return;
    }
    let orig: unsafe extern "C" fn(*mut u8) = std::mem::transmute(tramp);
    orig(pl);

    if pl.is_null() {
        return;
    }

    if is_active() && ptr::read_volatile(pl.add(0xE36)) == 1 {
        let vel_xz = ptr::read_volatile(pl.add(0xE48) as *const f32);
        let anim_speed = ((vel_xz * 2.0) / 1.1).clamp(0.5, 2.0);
        ptr::write_volatile(pl.add(0xF54) as *mut f32, anim_speed);
    }

    record_movement_telemetry(pl, 1);
}

unsafe extern "C" fn hook_state_run(pl: *mut u8) {
    let tramp = TRAMP_STATE_RUN.load(Ordering::Acquire);
    if tramp == 0 {
        return;
    }
    let orig: unsafe extern "C" fn(*mut u8) = std::mem::transmute(tramp);

    if pl.is_null() {
        orig(pl);
        return;
    }

    if !is_active() {
        orig(pl);
        record_movement_telemetry(pl, 2);
        return;
    }

    let old_sub = ptr::read_volatile(pl.add(0xE36));
    let old_timer = ptr::read_volatile(pl.add(0x1174) as *const u16);
    let old_vel = ptr::read_volatile(pl.add(0xE48) as *const f32);

    orig(pl);

    if ptr::read_volatile(pl.add(0xE36)) == old_sub {
        let new_timer = ptr::read_volatile(pl.add(0x1174) as *const u16);
        if (old_sub == 1 || old_sub == 5)
            && new_timer > old_timer
            && (hook::frame_counter() & 1) == 1
        {
            ptr::write_volatile(pl.add(0x1174) as *mut u16, old_timer);
        }

        let new_vel = ptr::read_volatile(pl.add(0xE48) as *const f32);
        if (old_sub == 1 || old_sub == 5 || old_sub == 9) && old_vel > 0.01 && new_vel > 0.01 {
            ptr::write_volatile(pl.add(0xE48) as *mut f32, old_vel + (new_vel - old_vel) * 0.5);
        }
    }

    record_movement_telemetry(pl, 2);
}

/// Logs compact movement telemetry every 500 ms while walking or running to verify 30 vs 60 FPS parity.
unsafe fn record_movement_telemetry(pl: *mut u8, expected_state: u8) {
    if !DEBUG_TELEMETRY.load(Ordering::Relaxed) {
        return;
    }
    let pos_ptr = ptr::read_volatile(pl.add(0xA8) as *const *const f32);
    if pos_ptr.is_null() {
        return;
    }

    let x = ptr::read_volatile(pos_ptr);
    let z = ptr::read_volatile(pos_ptr.add(2));
    let is_60 = hook::is_60fps_active();
    let fix = PHYSICS_FIX_ENABLED.load(Ordering::Relaxed);
    let now = Instant::now();

    let Ok(mut guard) = TELEM.try_lock() else {
        return;
    };

    let reset = match guard.as_ref() {
        None => true,
        Some(st) => {
            now.saturating_duration_since(st.window_start) > Duration::from_millis(1500)
                || st.last_is_60 != is_60
                || st.last_state != expected_state
        }
    };

    if reset {
        *guard = Some(TelemState {
            window_start: now,
            last_pos: (x, z),
            accum_dist: 0.0,
            last_is_60: is_60,
            last_state: expected_state,
        });
        return;
    }

    let Some(st) = guard.as_mut() else {
        return;
    };

    let dx = x - st.last_pos.0;
    let dz = z - st.last_pos.1;
    let step = (dx * dx + dz * dz).sqrt();
    if step < 50.0 {
        st.accum_dist += step;
    }
    st.last_pos = (x, z);

    let elapsed = now.saturating_duration_since(st.window_start);
    if elapsed >= Duration::from_millis(500) {
        let state = ptr::read_volatile(pl.add(0xE35));
        let sub = ptr::read_volatile(pl.add(0xE36));
        let tier = ptr::read_volatile(pl.add(0x1171));
        let vel = ptr::read_volatile(pl.add(0xE48) as *const f32);
        let anim = ptr::read_volatile(pl.add(0xF54) as *const f32);
        let timer = ptr::read_volatile(pl.add(0x1174) as *const u16);
        let ups = st.accum_dist / elapsed.as_secs_f32();
        let mode = if is_60 { "60fps" } else { "30fps" };

        st.window_start = now;
        st.accum_dist = 0.0;
        drop(guard);

        logger::log(&format!(
            "TELEM mode={mode} fix={fix} state={state} sub={sub} tier={tier} vel={vel:.2} anim={anim:.2} timer={timer} ups={ups:.1}"
        ));
    }
}

unsafe extern "C" fn hook_state_jump(pl: *mut u8) {
    let tramp = TRAMP_STATE_JUMP.load(Ordering::Acquire);
    if tramp == 0 {
        return;
    }
    let orig: unsafe extern "C" fn(*mut u8) = std::mem::transmute(tramp);

    if !is_active() || pl.is_null() {
        orig(pl);
        return;
    }

    let old_sub = ptr::read_volatile(pl.add(0xE36));
    let old_e3c = ptr::read_volatile(pl.add(0xE3C) as *const u16);

    orig(pl);

    if (old_sub == 1 || old_sub == 3) && ptr::read_volatile(pl.add(0xE36)) == old_sub && old_e3c > 0
    {
        let new_e3c = ptr::read_volatile(pl.add(0xE3C) as *const u16);
        if new_e3c == old_e3c - 1 && (hook::frame_counter() & 1) == 1 {
            ptr::write_volatile(pl.add(0xE3C) as *mut u16, old_e3c);
        }
    }
}

unsafe extern "C" fn hook_vfx_pool1_update() {
    if should_skip_odd_frame() {
        return;
    }
    let tramp = TRAMP_VFX_POOL1_UPDATE.load(Ordering::Acquire);
    if tramp != 0 {
        let orig: unsafe extern "C" fn() = std::mem::transmute(tramp);
        orig();
    }
}

unsafe extern "C" fn hook_item_tick_logic(item: *mut u8) {
    if should_skip_odd_frame() {
        return;
    }
    let tramp = TRAMP_ITEM_TICK_LOGIC.load(Ordering::Acquire);
    if tramp != 0 {
        let orig: unsafe extern "C" fn(*mut u8) = std::mem::transmute(tramp);
        orig(item);
    }
}

unsafe extern "C" fn hook_carry_thrown_flight(obj: *mut u8) {
    if should_skip_odd_frame() {
        return;
    }
    let tramp = TRAMP_CARRY_THROWN_FLIGHT.load(Ordering::Acquire);
    if tramp != 0 {
        let orig: unsafe extern "C" fn(*mut u8) = std::mem::transmute(tramp);
        orig(obj);
    }
}

unsafe extern "C" fn hook_carry_water_bob(obj: *mut u8) {
    if should_skip_odd_frame() {
        return;
    }
    let tramp = TRAMP_CARRY_WATER_BOB.load(Ordering::Acquire);
    if tramp != 0 {
        let orig: unsafe extern "C" fn(*mut u8) = std::mem::transmute(tramp);
        orig(obj);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn extract_text_section(pe: &[u8]) -> Option<(usize, &[u8])> {
        let pe_off = u32::from_le_bytes(pe[0x3C..0x40].try_into().ok()?) as usize;
        let nsec = u16::from_le_bytes(pe[pe_off + 6..pe_off + 8].try_into().ok()?) as usize;
        let opt_size =
            u16::from_le_bytes(pe[pe_off + 20..pe_off + 22].try_into().ok()?) as usize;
        let sec_off = pe_off + 24 + opt_size;
        for idx in 0..nsec {
            let s = sec_off + idx * 40;
            if &pe[s..s + 6] == b".text\0" {
                let vrva = u32::from_le_bytes(pe[s + 12..s + 16].try_into().ok()?) as usize;
                let rsize = u32::from_le_bytes(pe[s + 16..s + 20].try_into().ok()?) as usize;
                let roff = u32::from_le_bytes(pe[s + 20..s + 24].try_into().ok()?) as usize;
                return Some((vrva, &pe[roff..roff + rsize]));
            }
        }
        None
    }

    fn rva_to_raw(pe: &[u8], rva: usize) -> Option<usize> {
        let pe_off = u32::from_le_bytes(pe[0x3C..0x40].try_into().ok()?) as usize;
        let nsec = u16::from_le_bytes(pe[pe_off + 6..pe_off + 8].try_into().ok()?) as usize;
        let opt_size =
            u16::from_le_bytes(pe[pe_off + 20..pe_off + 22].try_into().ok()?) as usize;
        let sec_off = pe_off + 24 + opt_size;
        for idx in 0..nsec {
            let s = sec_off + idx * 40;
            let vsize = u32::from_le_bytes(pe[s + 8..s + 12].try_into().ok()?) as usize;
            let vrva = u32::from_le_bytes(pe[s + 12..s + 16].try_into().ok()?) as usize;
            let rsize = u32::from_le_bytes(pe[s + 16..s + 20].try_into().ok()?) as usize;
            let roff = u32::from_le_bytes(pe[s + 20..s + 24].try_into().ok()?) as usize;
            if rva >= vrva && rva < vrva + vsize.max(rsize) {
                return Some(roff + (rva - vrva));
            }
        }
        None
    }

    fn find_main_dll() -> Option<std::path::PathBuf> {
        if let Ok(dir) = std::env::var("OKAMI_GAME_DIR") {
            let p = Path::new(&dir).join("main.dll");
            if p.exists() {
                return Some(p);
            }
        }
        let candidates = [
            r"J:\SteamLibrary\steamapps\common\Okami\main.dll",
            r"C:\Program Files (x86)\Steam\steamapps\common\Okami\main.dll",
        ];
        candidates.iter().map(Path::new).find(|p| p.exists()).map(|p| p.to_path_buf())
    }

    #[test]
    fn resolves_all_seven_physics_targets_in_main_dll() {
        let Some(dll_path) = find_main_dll() else {
            eprintln!("SKIPPED: main.dll not found (set OKAMI_GAME_DIR to run binary AOB verification)");
            return;
        };

        let pe = fs::read(dll_path).expect("read main.dll");
        let (text_rva, text_bytes) = extract_text_section(&pe).expect(".text section");
        let targets = scan_physics_targets(text_bytes, text_rva, 0);

        assert_eq!(targets.integrate_run_vel, 0x3A75C0);
        assert_eq!(targets.state_walk, 0x3B2620);
        assert_eq!(targets.state_run, 0x3B2CF0);
        assert_eq!(targets.state_jump, 0x3B3FF0);
        assert_eq!(targets.wall_jump_mulss_opcode, 0x3B442C);
        assert_eq!(targets.dash_tier3_mulss_opcode, 0x3B3830);
        assert_eq!(targets.run_yaw_turn_60fps, 0x7A82F8);

        let wj_off = targets.wall_jump_mulss_opcode - text_rva;
        assert_eq!(&text_bytes[wj_off - 2..wj_off + 2], &[0xF3, 0x0F, 0x59, 0x05]);
        assert_eq!(text_bytes[wj_off], 0x59);

        let d3_off = targets.dash_tier3_mulss_opcode - text_rva;
        assert_eq!(&text_bytes[d3_off - 2..d3_off + 2], &[0xF3, 0x0F, 0x59, 0x05]);
        assert_eq!(text_bytes[d3_off], 0x59);

        let yaw_raw = rva_to_raw(&pe, targets.run_yaw_turn_60fps).expect("yaw_raw");
        let yaw_orig = f32::from_le_bytes(pe[yaw_raw..yaw_raw + 4].try_into().unwrap());
        assert!((yaw_orig - 1.30384).abs() < 0.0001, "got {yaw_orig}");

        assert_eq!(targets.vfx_pool1_update, 0x193CB0);
        assert_eq!(targets.vfx2_divisor, 0x978F50);
        assert_eq!(targets.game_frame_counter, 0xB6AC20);
        assert_eq!(targets.esp03_vbd_imm, 0x19E111);
        assert_eq!(targets.esp05_vbd_imm, 0x19E4AE);
        assert_eq!(targets.esp17_vbd_imm, 0x1A4025);
        assert_eq!(targets.item_tick_logic, 0x4984E0);
        assert_eq!(targets.carry_thrown_flight, 0x33DA50);
        assert_eq!(targets.carry_water_bob, 0x33DE40);
        assert_eq!(targets.motion_blur_jae, 0x3D9052);
        assert_eq!(targets.dof_blur_je, 0x3D8FE1);
        assert_eq!(targets.bloom_je, 0x3D9040);

        assert_eq!(text_bytes[targets.motion_blur_jae - text_rva], 0x73);
        assert_eq!(text_bytes[targets.dof_blur_je - text_rva], 0x74);
        assert_eq!(text_bytes[targets.bloom_je - text_rva], 0x74);

        for imm_rva in [targets.esp03_vbd_imm, targets.esp05_vbd_imm, targets.esp17_vbd_imm] {
            assert_eq!(text_bytes[imm_rva - text_rva], 0x01);
        }
        let item_off = targets.item_tick_logic - text_rva;
        assert_eq!(&text_bytes[item_off..item_off + 16], &PROLOGUE_ITEM_TICK_LOGIC);
    }

    #[test]
    fn find_unique_pattern_rejects_duplicates() {
        let buf = [1u8, 2, 3, 4, 1, 2, 3, 4];
        assert_eq!(find_unique_pattern(&buf, &[1, 2, 3]), None);
        assert_eq!(find_unique_pattern(&buf, &[3, 4, 1]), Some(2));
    }
}
