//! 注英的 Windows 外殼：TSF（Text Services Framework）文字服務。
//!
//! 外殼只負責把按鍵轉交給判斷核心（[`zhuying_core::Session`]），再照它回傳的結果更新
//! 文件裡的組字區、候選窗與推薦氣泡；中英判斷、組字與學習記錄都在核心裡。
//!
//! - [`service`]：文字服務本體（按鍵、組字區、焦點）。
//! - [`ui`]：候選窗、推薦氣泡與切換模式的提示。
//! - [`register`]：`regsvr32` 用的註冊與移除。
#![cfg(windows)]

mod attribute;
mod factory;
mod keys;
mod langbar;
mod register;
mod service;
mod settings;
mod ui;

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Arc, OnceLock};

use windows::core::{Interface, GUID, HRESULT};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, E_POINTER, HINSTANCE, HMODULE, S_FALSE};
use windows::Win32::System::Com::IClassFactory;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_core::BOOL;
use zhuying_core::Engine;

/// 文字服務的 COM 類別。
pub const CLSID: GUID = GUID::from_u128(0xf9d7900f_589d_49df_b100_78863da5b99d);
/// 輸入法設定檔（語言清單裡的「注英」）。
pub const PROFILE: GUID = GUID::from_u128(0xf552c72b_f121_4d55_9166_50be99d37ca1);
/// 組字區的顯示樣式（虛線底線）。
pub const ATTRIBUTE_INPUT: GUID = GUID::from_u128(0xaa4ffd2a_b712_4e13_8489_ec4aa1d0d0e6);
/// 繁體中文（台灣）。
pub const LANGID: u16 = 0x0404;
pub const NAME: &str = "注英";

static MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// 這個 DLL 的模組代號（建立視窗、找出 DLL 所在位置用）。
pub fn module() -> HINSTANCE {
    HINSTANCE(MODULE.load(Ordering::Relaxed))
}

/// 這個 DLL 的完整路徑。
pub fn module_path() -> PathBuf {
    let mut buffer = vec![0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(HMODULE(module().0)), &mut buffer) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buffer[..len]))
}

/// 判斷核心：同一個程序裡的所有輸入對象共用，第一次用到時載入詞庫。
/// 詞庫放在 DLL 旁邊；學習記錄在 %APPDATA%\ZhuYing\user.json，各程序共用同一個檔案。
pub fn engine() -> Option<Arc<Engine>> {
    static ENGINE: OnceLock<Option<Arc<Engine>>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let data = module_path().with_file_name("zhuying.dat");
            let memory = std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("ZhuYing").join("user.json"));
            std::panic::catch_unwind(|| Engine::open(&data, memory).ok().map(Arc::new)).ok().flatten()
        })
        .clone()
}

/// UTF-16 字串（不含結尾的 NUL）。
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// UTF-16 字串（含結尾的 NUL），給 Win32 API 用。
pub fn wide_z(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// TSF 的物件只會在建立它的 UI 執行緒上使用；windows crate 要求 COM 物件可跨執行緒，
/// 用這個包起來表明不會。
pub struct Sta<T>(pub T);
unsafe impl<T> Send for Sta<T> {}
unsafe impl<T> Sync for Sta<T> {}

impl<T> std::ops::Deref for Sta<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

#[no_mangle]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(module.0, Ordering::Relaxed);
    }
    true.into()
}

#[no_mangle]
unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if clsid.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = std::ptr::null_mut();
    if *clsid != CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = factory::ClassFactory.into();
    factory.query(iid, out)
}

/// 輸入法載入後就留在程序裡（視窗類別、詞庫對映都還在用），不讓 COM 卸載。
#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[no_mangle]
extern "system" fn DllRegisterServer() -> HRESULT {
    register::register().map_or_else(|e| e.code(), |_| HRESULT(0))
}

#[no_mangle]
extern "system" fn DllUnregisterServer() -> HRESULT {
    register::unregister().map_or_else(|e| e.code(), |_| HRESULT(0))
}
