//! `regsvr32` 註冊與移除：COM 類別（HKLM）、TSF 輸入法設定檔與類別。需要系統管理員權限。

use windows::core::{Result, GUID, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::*;

use crate::{module_path, wide, wide_z, CLSID, LANGID, NAME, PROFILE};

const CATEGORIES: [GUID; 5] = [
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
];

fn clsid_key() -> String {
    format!("Software\\Classes\\CLSID\\{{{:?}}}", CLSID)
}

fn set_string(key: &str, name: Option<&str>, value: &str) -> Result<()> {
    let key = wide_z(key);
    let name = name.map(wide_z);
    let value = wide_z(value);
    unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            REG_SZ.0,
            Some(value.as_ptr() as *const _),
            (value.len() * 2) as u32,
        )
        .ok()
    }
}

fn init_com() {
    // regsvr32 可能已經初始化過，失敗也沒關係
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

pub fn register() -> Result<()> {
    init_com();
    let key = clsid_key();
    set_string(&key, None, NAME)?;
    let server = format!("{key}\\InprocServer32");
    set_string(&server, None, &module_path().to_string_lossy())?;
    set_string(&server, Some("ThreadingModel"), "Apartment")?;

    unsafe {
        let profiles: ITfInputProcessorProfileMgr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        let icon = wide(&module_path().to_string_lossy());
        profiles.RegisterProfile(&CLSID, LANGID, &PROFILE, &wide(NAME), &icon, 0, HKL::default(), 0, true, 0)?;

        let categories: ITfCategoryMgr = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        for category in CATEGORIES {
            categories.RegisterCategory(&CLSID, &category, &CLSID)?;
        }
    }
    Ok(())
}

pub fn unregister() -> Result<()> {
    init_com();
    unsafe {
        if let Ok(categories) = CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) {
            for category in CATEGORIES {
                let _ = categories.UnregisterCategory(&CLSID, &category, &CLSID);
            }
        }
        if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) {
            let _ = profiles.UnregisterProfile(&CLSID, LANGID, &PROFILE, 0);
        }
        let key = wide_z(&clsid_key());
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()));
    }
    Ok(())
}
