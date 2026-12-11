use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::config::ModConfig;
use crate::logger;
use crate::win32::{
    to_wide_null, Beep, CloseHandle, CreateThread, FlushInstructionCache, GetAsyncKeyState,
    GetCurrentProcess, GetForegroundWindow, SetWindowTextW, VirtualAlloc, VirtualProtect, HWND,
    LPVOID, MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE,
};

pub const EXPECTED_PROLOGUE: [u8; 15] = [
    0x40, 0x53, // push rbx
    0x55,       // push rbp
    0x56,       // push rsi
    0x57,       // push rdi
    0x41, 0x54, // push r12
    0x41, 0x56, // push r14
    0x41, 0x57, // push r15
    0x48, 0x83, 0xEC, 0x40, // sub rsp, 0x40
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedOffsets {
    pub vblank_div: usize,
    pub fps_byte: usize,
    pub delta_scale: Option<usize>,
    pub cb2_addr: usize,
}

/// Scans the initial bytes of `flower_tick` for the FPS mode block and `cb2` callback pointer.
pub fn scan_flower_tick_offsets(ft_bytes: &[u8], ft_base: usize) -> Option<ResolvedOffsets> {
    let mut vblank_div = None;
    let mut fps_byte = None;
    let mut delta_scale = None;
    let mut cb2_addr = None;

    if ft_bytes.len() >= 16 {
        for i in 0..=ft_bytes.len() - 16 {
            // C6 05 <disp_fps:i32> 1E  80 3D <disp_vbd:i32> 01  75
            if ft_bytes[i] == 0xC6
                && ft_bytes[i + 1] == 0x05
                && ft_bytes[i + 6] == 0x1E
                && ft_bytes[i + 7] == 0x80
                && ft_bytes[i + 8] == 0x3D
                && ft_bytes[i + 13] == 0x01
                && ft_bytes[i + 14] == 0x75
            {
                let disp_fps = i32::from_le_bytes(ft_bytes[i + 2..i + 6].try_into().ok()?) as isize;
                let disp_vbd =
                    i32::from_le_bytes(ft_bytes[i + 9..i + 13].try_into().ok()?) as isize;

                fps_byte = Some(ft_base.wrapping_add(i + 7).wrapping_add_signed(disp_fps));
                vblank_div = Some(ft_base.wrapping_add(i + 14).wrapping_add_signed(disp_vbd));

                // Preceding instruction: C7 05 <disp_ds:i32> 00 00 80 3F (1.0f)
                if i >= 21
                    && ft_bytes[i - 21] == 0xC7
                    && ft_bytes[i - 20] == 0x05
                    && ft_bytes[i - 15..i - 11] == [0x00, 0x00, 0x80, 0x3F]
                {
                    let disp_ds =
                        i32::from_le_bytes(ft_bytes[i - 19..i - 15].try_into().ok()?) as isize;
                    delta_scale = Some(ft_base.wrapping_add(i - 11).wrapping_add_signed(disp_ds));
                }
                break;
            }
        }
    }

    if ft_bytes.len() >= 14 {
        for j in 0..=ft_bytes.len() - 14 {
            // 4C 8D 0D <disp_cb2:i32>  4C 8D 05 <disp_cb1:i32>
            if ft_bytes[j..j + 3] == [0x4C, 0x8D, 0x0D]
                && ft_bytes[j + 7..j + 10] == [0x4C, 0x8D, 0x05]
            {
                let disp_cb2 =
                    i32::from_le_bytes(ft_bytes[j + 3..j + 7].try_into().ok()?) as isize;
                cb2_addr = Some(ft_base.wrapping_add(j + 7).wrapping_add_signed(disp_cb2));
                break;
            }
        }
    }

    Some(ResolvedOffsets {
        vblank_div: vblank_div?,
        fps_byte: fps_byte?,
        delta_scale,
        cb2_addr: cb2_addr?,
    })
}

/// Resolves the global `FrameLimiter` struct address from the `cb2` thunk bytes.
pub fn resolve_frame_limiter(cb2_bytes: &[u8], cb2_base: usize) -> Option<usize> {
    if cb2_bytes.len() < 11 {
        return None;
    }
    // 0F B6 51 25  48 8D 0D <disp_fl:i32>
    if cb2_bytes[0..4] == [0x0F, 0xB6, 0x51, 0x25] && cb2_bytes[4..7] == [0x48, 0x8D, 0x0D] {
        let disp_fl = i32::from_le_bytes(cb2_bytes[7..11].try_into().ok()?) as isize;
        Some(cb2_base.wrapping_add(11).wrapping_add_signed(disp_fl))
    } else {
        None
    }
}

struct HookState {
    trampoline: usize,
    vblank_div: usize,
    frame_limiter: usize,
    get_hwnd: usize,
    ini_path: PathBuf,
    log_path: PathBuf,
    config: Mutex<ModConfig>,
    user_60fps_enabled: AtomicBool,
    was_60fps_active: AtomicBool,
    prev_toggle_down: AtomicBool,
    prev_reload_down: AtomicBool,
    frame_counter: AtomicU32,
    last_title_mode: AtomicU8,
}

static STATE: OnceLock<HookState> = OnceLock::new();

/// Returns `true` if `vblank_div == 1` (60 FPS mode currently active).
pub fn is_60fps_active() -> bool {
    let Some(state) = STATE.get() else {
        return false;
    };
    unsafe { ptr::read_volatile(state.vblank_div as *const u8) == 1 }
}

/// Returns the monotonic `flower_tick` frame counter.
pub fn frame_counter() -> u32 {
    STATE
        .get()
        .map(|s| s.frame_counter.load(Ordering::Relaxed))
        .unwrap_or(0)
}

/// Installs an x64 absolute-jump detour on `target` after verifying `expected_prologue` (>= 14 bytes).
/// Returns the address of the executable trampoline for calling the original function.
pub unsafe fn install_detour(
    target: usize,
    expected_prologue: &[u8],
    detour: usize,
) -> Result<usize, String> {
    if expected_prologue.len() < 14 {
        return Err("expected_prologue must be at least 14 bytes".to_string());
    }

    let target_slice = std::slice::from_raw_parts(target as *const u8, expected_prologue.len());
    if target_slice != expected_prologue {
        return Err(format!(
            "prologue mismatch at 0x{target:X}: {:02X?}",
            target_slice
        ));
    }

    let tramp_mem = VirtualAlloc(
        ptr::null_mut(),
        64,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_EXECUTE_READWRITE,
    );
    if tramp_mem.is_null() {
        return Err(format!("VirtualAlloc failed for detour at 0x{target:X}"));
    }

    let tramp = tramp_mem as *mut u8;
    ptr::copy_nonoverlapping(expected_prologue.as_ptr(), tramp, expected_prologue.len());
    let ret_addr = (target + expected_prologue.len()) as u64;
    write_abs_jump(tramp.add(expected_prologue.len()), ret_addr);

    let process = GetCurrentProcess();
    FlushInstructionCache(process, tramp_mem, expected_prologue.len() + 14);

    let mut old_protect: u32 = 0;
    if VirtualProtect(
        target as LPVOID,
        expected_prologue.len(),
        PAGE_EXECUTE_READWRITE,
        &mut old_protect,
    ) == 0
    {
        return Err(format!("VirtualProtect (RWX) failed at 0x{target:X}"));
    }

    let dst = target as *mut u8;
    write_abs_jump(dst, detour as u64);
    for pad in 14..expected_prologue.len() {
        *dst.add(pad) = 0x90; // nop
    }

    let mut unused: u32 = 0;
    VirtualProtect(target as LPVOID, expected_prologue.len(), old_protect, &mut unused);
    FlushInstructionCache(process, target as *const c_void, expected_prologue.len());

    Ok(tramp_mem as usize)
}

/// Installs the x64 detour on `main.dll!flower_tick`.
pub unsafe fn install(
    flower_tick_addr: usize,
    get_hwnd_addr: usize,
    ini_path: PathBuf,
    log_path: PathBuf,
    config: ModConfig,
) -> Result<(), String> {
    let ft_slice = std::slice::from_raw_parts(flower_tick_addr as *const u8, 512);
    if ft_slice[..EXPECTED_PROLOGUE.len()] != EXPECTED_PROLOGUE {
        return Err(format!(
            "flower_tick prologue mismatch: {:02X?}",
            &ft_slice[..EXPECTED_PROLOGUE.len()]
        ));
    }

    let offsets = scan_flower_tick_offsets(ft_slice, flower_tick_addr)
        .ok_or_else(|| "Failed to locate vblank_div/cb2 patterns in flower_tick".to_string())?;

    let cb2_slice = std::slice::from_raw_parts(offsets.cb2_addr as *const u8, 16);
    let frame_limiter = resolve_frame_limiter(cb2_slice, offsets.cb2_addr).unwrap_or(0);

    logger::log(&format!(
        "Resolved flower_tick=0x{flower_tick_addr:X}, vblank_div=0x{:X}, fps_byte=0x{:X}, delta_scale=0x{:X}, frame_limiter=0x{frame_limiter:X}",
        offsets.vblank_div,
        offsets.fps_byte,
        offsets.delta_scale.unwrap_or(0),
    ));

    let tramp = install_detour(
        flower_tick_addr,
        &EXPECTED_PROLOGUE,
        hook_flower_tick as *const () as usize,
    )?;

    let initial_enabled = config.enabled;
    let state = HookState {
        trampoline: tramp,
        vblank_div: offsets.vblank_div,
        frame_limiter,
        get_hwnd: get_hwnd_addr,
        ini_path,
        log_path,
        config: Mutex::new(config),
        user_60fps_enabled: AtomicBool::new(initial_enabled),
        was_60fps_active: AtomicBool::new(initial_enabled),
        prev_toggle_down: AtomicBool::new(false),
        prev_reload_down: AtomicBool::new(false),
        frame_counter: AtomicU32::new(0),
        last_title_mode: AtomicU8::new(0),
    };

    if STATE.set(state).is_err() {
        return Err("Hook state already initialized".to_string());
    }

    logger::log(&format!(
        "Hook installed successfully (initial 60fps={initial_enabled})"
    ));
    Ok(())
}

unsafe fn write_abs_jump(dst: *mut u8, target: u64) {
    // ff 25 00 00 00 00  <8-byte little-endian target>
    *dst.add(0) = 0xFF;
    *dst.add(1) = 0x25;
    *dst.add(2) = 0x00;
    *dst.add(3) = 0x00;
    *dst.add(4) = 0x00;
    *dst.add(5) = 0x00;
    let addr_bytes = target.to_le_bytes();
    ptr::copy_nonoverlapping(addr_bytes.as_ptr(), dst.add(6), 8);
}

unsafe extern "system" fn beep_thread(param: LPVOID) -> u32 {
    let packed = param as usize as u32;
    let freq = packed >> 16;
    let dur = packed & 0xFFFF;
    Beep(freq, dur);
    0
}

fn spawn_beep(freq: u32, dur_ms: u32) {
    let packed = ((freq & 0xFFFF) << 16) | (dur_ms & 0xFFFF);
    unsafe {
        let handle = CreateThread(
            ptr::null(),
            0,
            beep_thread,
            packed as usize as LPVOID,
            0,
            ptr::null_mut(),
        );
        if !handle.is_null() {
            CloseHandle(handle);
        }
    }
}

fn is_key_down(vk: i32) -> bool {
    if vk <= 0 {
        return false;
    }
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

unsafe fn resolve_game_hwnd(state: &HookState) -> HWND {
    if state.get_hwnd == 0 {
        return ptr::null_mut();
    }
    let get_hwnd: unsafe extern "C" fn() -> HWND = std::mem::transmute(state.get_hwnd);
    get_hwnd()
}

extern "C" fn hook_flower_tick() -> u8 {
    let Some(state) = STATE.get() else {
        return 1;
    };

    let hwnd = unsafe { resolve_game_hwnd(state) };
    let focused = hwnd.is_null() || unsafe { GetForegroundWindow() == hwnd };

    let (toggle_key, hold_key, reload_key, beep_on_toggle, show_fps_in_title) = {
        let cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        (
            cfg.toggle_key,
            cfg.hold_30fps_key,
            cfg.reload_key,
            cfg.beep_on_toggle,
            cfg.show_fps_in_title,
        )
    };

    // Hotkey edge detection (only when window is focused)
    let toggle_down = focused && is_key_down(toggle_key);
    let prev_toggle = state.prev_toggle_down.swap(toggle_down, Ordering::Relaxed);
    let mut mode_changed = false;
    if toggle_down && !prev_toggle {
        let new_val = !state.user_60fps_enabled.load(Ordering::Relaxed);
        state.user_60fps_enabled.store(new_val, Ordering::Relaxed);
        mode_changed = true;
        logger::log(&format!(
            "Hotkey toggle -> {}",
            if new_val { "60 FPS" } else { "30 FPS" }
        ));
        if beep_on_toggle {
            spawn_beep(if new_val { 880 } else { 440 }, 60);
        }
    }

    let reload_down = focused && is_key_down(reload_key);
    let prev_reload = state.prev_reload_down.swap(reload_down, Ordering::Relaxed);
    if reload_down && !prev_reload {
        let new_cfg = ModConfig::load_or_create(&state.ini_path);
        logger::set_enabled(&state.log_path, new_cfg.enable_log);
        let new_enabled = new_cfg.enabled;
        let new_fix_physics = new_cfg.fix_movement_physics;
        let new_disable_mb = new_cfg.disable_motion_blur;
        let new_disable_dof = new_cfg.disable_dof_blur;
        let new_disable_bloom = new_cfg.disable_bloom;
        let new_debug_telemetry = new_cfg.debug_telemetry;
        let new_show_title = new_cfg.show_fps_in_title;
        let new_beep = new_cfg.beep_on_toggle;
        {
            let mut guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
            *guard = new_cfg;
        }
        crate::physics_fix::set_debug_telemetry(new_debug_telemetry);
        crate::physics_fix::set_enabled(new_fix_physics);
        crate::physics_fix::set_disable_motion_blur(new_disable_mb);
        crate::physics_fix::set_disable_dof_blur(new_disable_dof);
        crate::physics_fix::set_disable_bloom(new_disable_bloom);
        state
            .user_60fps_enabled
            .store(new_enabled, Ordering::Relaxed);
        mode_changed = true;
        if !new_show_title && !hwnd.is_null() {
            let title = to_wide_null("OKAMI HD");
            unsafe { SetWindowTextW(hwnd, title.as_ptr()) };
            state.last_title_mode.store(0, Ordering::Relaxed);
        }
        logger::log(&format!(
            "Reloaded okami_60fps.ini (enabled={new_enabled}, fix_physics={new_fix_physics}, motion_blur_off={new_disable_mb}, dof_blur_off={new_disable_dof}, bloom_off={new_disable_bloom}, telemetry={new_debug_telemetry})"
        ));
        if new_beep {
            spawn_beep(660, 40);
        }
    }

    let hold_30fps = focused && is_key_down(hold_key);
    let want_60fps = state.user_60fps_enabled.load(Ordering::Relaxed) && !hold_30fps;
    let was_60 = state.was_60fps_active.swap(want_60fps, Ordering::Relaxed);

    unsafe {
        let vbd_ptr = state.vblank_div as *mut u8;
        let cur = ptr::read_volatile(vbd_ptr);
        if want_60fps {
            if cur >= 1 {
                ptr::write_volatile(vbd_ptr, 1);
            }
        } else if hold_30fps || was_60 {
            ptr::write_volatile(vbd_ptr, 2);
        }
    }

    crate::physics_fix::sync_vfx_divisor();

    // Call original flower_tick via trampoline
    let orig: unsafe extern "C" fn() -> u8 = unsafe { std::mem::transmute(state.trampoline) };
    let result = unsafe { orig() };

    let frame = state.frame_counter.fetch_add(1, Ordering::Relaxed);
    let title_mode = if want_60fps {
        1u8
    } else if hold_30fps {
        3u8
    } else {
        2u8
    };
    let prev_title_mode = state.last_title_mode.load(Ordering::Relaxed);

    if show_fps_in_title && !hwnd.is_null() && (mode_changed || title_mode != prev_title_mode || frame % 30 == 0) {
        state.last_title_mode.store(title_mode, Ordering::Relaxed);
        let measured = if state.frame_limiter != 0 {
            unsafe { ptr::read_volatile((state.frame_limiter + 0x24) as *const f32) }
        } else {
            0.0
        };
        let label = match title_mode {
            1 => "60 FPS",
            3 => "30 FPS (HOLD)",
            _ => "30 FPS",
        };
        let title_str = if measured > 0.5 && measured < 1000.0 {
            format!("OKAMI HD [{label} | {measured:.1} fps]")
        } else {
            format!("OKAMI HD [{label}]")
        };
        let wide = to_wide_null(&title_str);
        unsafe { SetWindowTextW(hwnd, wide.as_ptr()) };
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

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
    fn resolves_exact_rvas_in_main_dll() {
        let Some(dll_path) = find_main_dll() else {
            eprintln!("SKIPPED: main.dll not found (set OKAMI_GAME_DIR to run binary RVA verification)");
            return;
        };

        let pe = fs::read(dll_path).expect("read main.dll");
        let ft_rva: usize = 0x4B63B0;
        let ft_raw = rva_to_raw(&pe, ft_rva).expect("flower_tick raw offset");
        assert_eq!(ft_raw, 0x4B57B0);

        let ft_bytes = &pe[ft_raw..ft_raw + 512];
        assert_eq!(&ft_bytes[..EXPECTED_PROLOGUE.len()], &EXPECTED_PROLOGUE);

        let resolved =
            scan_flower_tick_offsets(ft_bytes, ft_rva).expect("scan_flower_tick_offsets");
        assert_eq!(resolved.vblank_div, 0xB6AC45);
        assert_eq!(resolved.fps_byte, 0xB6AC44);
        assert_eq!(resolved.delta_scale, Some(0xB6AC38));
        assert_eq!(resolved.cb2_addr, 0x4B52B0);

        let cb2_raw = rva_to_raw(&pe, resolved.cb2_addr).expect("cb2 raw offset");
        let fl_rva =
            resolve_frame_limiter(&pe[cb2_raw..cb2_raw + 16], resolved.cb2_addr).expect("fl_rva");
        assert_eq!(fl_rva, 0xB6C4B8);
    }
}
