use std::ffi::c_void;
use std::sync::OnceLock;

use crate::win32::{
    to_wide_null, GetProcAddress, GetSystemDirectoryW, LoadLibraryW, FARPROC, HMODULE, HRESULT,
    E_FAIL,
};

static REAL_DINPUT8: OnceLock<usize> = OnceLock::new();

fn real_dinput8_module() -> HMODULE {
    let addr = *REAL_DINPUT8.get_or_init(|| {
        let mut sys_dir = [0u16; 260];
        let len = unsafe { GetSystemDirectoryW(sys_dir.as_mut_ptr(), sys_dir.len() as u32) };
        if len == 0 || (len as usize) >= sys_dir.len() {
            return 0;
        }
        let dir = String::from_utf16_lossy(&sys_dir[..len as usize]);
        let full_path = format!("{}\\dinput8.dll", dir);
        let wide = to_wide_null(&full_path);
        let hmod = unsafe { LoadLibraryW(wide.as_ptr()) };
        hmod as usize
    });
    addr as HMODULE
}

unsafe fn resolve_proc(name: &[u8]) -> FARPROC {
    let hmod = real_dinput8_module();
    if hmod.is_null() {
        return std::ptr::null();
    }
    GetProcAddress(hmod, name.as_ptr())
}

#[no_mangle]
pub unsafe extern "system" fn DirectInput8Create(
    hinst: *mut c_void,
    dw_version: u32,
    riidltf: *const c_void,
    ppv_out: *mut *mut c_void,
    punk_outer: *mut c_void,
) -> HRESULT {
    let proc = resolve_proc(b"DirectInput8Create\0");
    if proc.is_null() {
        return E_FAIL;
    }
    let func: unsafe extern "system" fn(
        *mut c_void,
        u32,
        *const c_void,
        *mut *mut c_void,
        *mut c_void,
    ) -> HRESULT = std::mem::transmute(proc);
    func(hinst, dw_version, riidltf, ppv_out, punk_outer)
}

#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> HRESULT {
    let proc = resolve_proc(b"DllCanUnloadNow\0");
    if proc.is_null() {
        return E_FAIL;
    }
    let func: unsafe extern "system" fn() -> HRESULT = std::mem::transmute(proc);
    func()
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const c_void,
    riid: *const c_void,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let proc = resolve_proc(b"DllGetClassObject\0");
    if proc.is_null() {
        return E_FAIL;
    }
    let func: unsafe extern "system" fn(
        *const c_void,
        *const c_void,
        *mut *mut c_void,
    ) -> HRESULT = std::mem::transmute(proc);
    func(rclsid, riid, ppv)
}

#[no_mangle]
pub unsafe extern "system" fn DllRegisterServer() -> HRESULT {
    let proc = resolve_proc(b"DllRegisterServer\0");
    if proc.is_null() {
        return E_FAIL;
    }
    let func: unsafe extern "system" fn() -> HRESULT = std::mem::transmute(proc);
    func()
}

#[no_mangle]
pub unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
    let proc = resolve_proc(b"DllUnregisterServer\0");
    if proc.is_null() {
        return E_FAIL;
    }
    let func: unsafe extern "system" fn() -> HRESULT = std::mem::transmute(proc);
    func()
}

#[no_mangle]
pub unsafe extern "system" fn GetdfDIJoystick() -> *const c_void {
    let proc = resolve_proc(b"GetdfDIJoystick\0");
    if proc.is_null() {
        return std::ptr::null();
    }
    let func: unsafe extern "system" fn() -> *const c_void = std::mem::transmute(proc);
    func()
}
