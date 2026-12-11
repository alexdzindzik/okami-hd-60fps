mod config;
mod hook;
mod logger;
mod physics_fix;
mod proxy;
mod win32;

use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::config::ModConfig;
use crate::win32::{
    to_wide_null, CloseHandle, CreateThread, DisableThreadLibraryCalls, GetModuleFileNameW,
    GetModuleHandleW, GetProcAddress, Sleep, BOOL, DLL_PROCESS_ATTACH, DWORD, HMODULE, LPVOID,
};

static SELF_MODULE: AtomicUsize = AtomicUsize::new(0);

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hinst_dll: HMODULE,
    fdw_reason: DWORD,
    _lpv_reserved: LPVOID,
) -> BOOL {
    if fdw_reason == DLL_PROCESS_ATTACH {
        SELF_MODULE.store(hinst_dll as usize, Ordering::Relaxed);
        DisableThreadLibraryCalls(hinst_dll);
        let thread = CreateThread(
            ptr::null(),
            0,
            init_thread,
            ptr::null_mut(),
            0,
            ptr::null_mut(),
        );
        if !thread.is_null() {
            CloseHandle(thread);
        }
    }
    1
}

fn self_directory() -> PathBuf {
    let hmod = SELF_MODULE.load(Ordering::Relaxed) as HMODULE;
    let mut buf = [0u16; 512];
    let len = unsafe { GetModuleFileNameW(hmod, buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 {
        return std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    }
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
    path.parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

unsafe fn wait_for_module(name: &str, max_wait_ms: u32) -> HMODULE {
    let wide = to_wide_null(name);
    let mut waited = 0u32;
    while waited < max_wait_ms {
        let h = GetModuleHandleW(wide.as_ptr());
        if !h.is_null() {
            return h;
        }
        Sleep(50);
        waited += 50;
    }
    ptr::null_mut()
}

unsafe extern "system" fn init_thread(_param: LPVOID) -> DWORD {
    let dir = self_directory();
    let ini_path = dir.join("okami_60fps.ini");
    let log_path = dir.join("okami_60fps.log");

    let cfg = ModConfig::load_or_create(&ini_path);
    logger::init(&log_path, cfg.enable_log);
    logger::log(&format!(
        "okami_60fps initialized (dir={}, enabled={}, fix_physics={}, motion_blur_off={}, dof_blur_off={}, bloom_off={}, telemetry={}, toggle=0x{:X}, hold=0x{:X}, reload=0x{:X})",
        dir.display(),
        cfg.enabled,
        cfg.fix_movement_physics,
        cfg.disable_motion_blur,
        cfg.disable_dof_blur,
        cfg.disable_bloom,
        cfg.debug_telemetry,
        cfg.toggle_key,
        cfg.hold_30fps_key,
        cfg.reload_key
    ));

    let main_dll = wait_for_module("main.dll", 30_000);
    if main_dll.is_null() {
        logger::log("ERROR: main.dll did not load within 30s");
        return 1;
    }

    let flower_kernel = wait_for_module("flower_kernel.dll", 30_000);
    if flower_kernel.is_null() {
        logger::log("WARN: flower_kernel.dll not found; window title updates disabled");
    }

    let flower_tick = GetProcAddress(main_dll, b"?flower_tick@@YA_NXZ\0".as_ptr());
    if flower_tick.is_null() {
        logger::log("ERROR: ?flower_tick@@YA_NXZ export not found in main.dll");
        return 1;
    }

    let get_hwnd = if !flower_kernel.is_null() {
        GetProcAddress(
            flower_kernel,
            b"?GetHwnd@render@m2@@YAPEAUHWND__@@XZ\0".as_ptr(),
        ) as usize
    } else {
        0
    };

    let fix_physics = cfg.fix_movement_physics;
    let debug_telemetry = cfg.debug_telemetry;
    let disable_motion_blur = cfg.disable_motion_blur;
    let disable_dof_blur = cfg.disable_dof_blur;
    let disable_bloom = cfg.disable_bloom;
    if let Err(err) = hook::install(flower_tick as usize, get_hwnd, ini_path, log_path, cfg) {
        logger::log(&format!("ERROR: hook install failed: {err}"));
        return 1;
    }

    physics_fix::install(
        main_dll as usize,
        fix_physics,
        debug_telemetry,
        disable_motion_blur,
        disable_dof_blur,
        disable_bloom,
    );

    0
}
