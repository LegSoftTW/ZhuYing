//! 使用者在輸入法選單裡調整的習慣，存在 HKCU\Software\ZhuYing。

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD};
use zhuying_core::Options;

use crate::wide_z;

const KEY: &str = "Software\\ZhuYing";
const SUGGESTIONS: &str = "Suggestions";
const SHIFT_TOGGLES_ENGLISH: &str = "ShiftTogglesEnglish";

fn read(name: &str, default: bool) -> bool {
    let (key, name) = (wide_z(KEY), wide_z(name));
    let mut value = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        value != 0
    } else {
        default
    }
}

fn write(name: &str, on: bool) {
    let (key, name) = (wide_z(KEY), wide_z(name));
    let value = on as u32;
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_DWORD.0,
            Some(&value as *const u32 as *const _),
            4,
        );
    }
}

pub fn options() -> Options {
    Options { suggestions: read(SUGGESTIONS, true), shift_toggles_english: read(SHIFT_TOGGLES_ENGLISH, true) }
}

pub fn set_suggestions(on: bool) {
    write(SUGGESTIONS, on);
}

pub fn set_shift_toggles_english(on: bool) {
    write(SHIFT_TOGGLES_ENGLISH, on);
}
