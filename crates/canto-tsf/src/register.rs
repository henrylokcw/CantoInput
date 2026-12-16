#![cfg(windows)]

use crate::guid::*;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::{w, HRESULT, PCWSTR};
use windows::Win32::Foundation::{BOOL, HMODULE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::{
    FreeLibrary, GetModuleFileNameW, GetProcAddress, LoadLibraryW,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CLASSES_ROOT,
    KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT, GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_SECUREMODE, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED, GUID_TFCAT_TIP_KEYBOARD, ITfCategoryMgr,
    ITfInputProcessorProfileMgr,
};

const ILOT_UNINSTALL: u32 = 0x00000001;

type InstallLayoutOrTipFn = unsafe extern "system" fn(PCWSTR, u32) -> BOOL;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn get_dll_path(hmodule: HMODULE) -> Option<String> {
    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(hmodule, &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len]))
}

fn reg_set_sz(hkey: HKEY, name: Option<&str>, value: &str) -> Result<(), HRESULT> {
    let name_w = name.map(to_wide);
    let val_w = to_wide(value);
    let bytes = unsafe {
        std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2)
    };
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            0,
            REG_SZ,
            Some(bytes),
        )
    };
    if status.is_ok() {
        Ok(())
    } else {
        Err(status.to_hresult())
    }
}

fn call_install_layout_or_tip(flags: u32) {
    unsafe {
        if let Ok(hmod) = LoadLibraryW(w!("input.dll")) {
            if let Some(proc_addr) = GetProcAddress(hmod, windows::core::s!("InstallLayoutOrTip")) {
                let func: InstallLayoutOrTipFn = std::mem::transmute(proc_addr);
                let tip_w = to_wide(LAYOUT_OR_TIP_ID);
                let _ = func(PCWSTR(tip_w.as_ptr()), flags);
            }
            let _ = FreeLibrary(hmod);
        }
    }
}

const CATEGORIES: &[windows::core::GUID] = &[
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_TIPCAP_SECUREMODE,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];

pub fn register_server(hmodule: HMODULE) -> windows::core::Result<()> {
    let dll_path = get_dll_path(hmodule).ok_or_else(|| {
        windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
    })?;

    unsafe {
        // 1. Register COM InprocServer32 under HKCR\CLSID\{CLSID_CANTO_INPUT}
        let clsid_key_path = to_wide(&format!("CLSID\\{CLSID_CANTO_INPUT_STR}"));
        let mut h_clsid = HKEY::default();
        RegCreateKeyExW(
            HKEY_CLASSES_ROOT,
            PCWSTR(clsid_key_path.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut h_clsid,
            None,
        )
        .ok()?;
        let _ = reg_set_sz(h_clsid, None, "CantoInput");

        let mut h_inproc = HKEY::default();
        RegCreateKeyExW(
            h_clsid,
            w!("InprocServer32"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut h_inproc,
            None,
        )
        .ok()?;
        let _ = reg_set_sz(h_inproc, None, &dll_path);
        let _ = reg_set_sz(h_inproc, Some("ThreadingModel"), "Apartment");
        let _ = RegCloseKey(h_inproc);
        let _ = RegCloseKey(h_clsid);

        // 2. Register TSF Input Processor Profile with 廣 icon (index 0 in CantoInput.dll)
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> windows::core::Result<()> {
            let mgr: ITfInputProcessorProfileMgr =
                CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;

            let desc: Vec<u16> = "CantoInput (廣東話)".encode_utf16().collect();
            let icon_file: Vec<u16> = dll_path.encode_utf16().collect();

            mgr.RegisterProfile(
                &CLSID_CANTO_INPUT,
                LANGID_ZH_HK,
                &GUID_CANTO_PROFILE,
                &desc,
                &icon_file,
                0, // Resource index 0 = IDI_CANTO_MODE (廣)
                windows::Win32::UI::Input::KeyboardAndMouse::HKL::default(),
                0,
                true,
                0,
            )?;

            // 3. Register Windows 11 TSF categories (including Immersive & SysTray support)
            let cat_mgr: ITfCategoryMgr =
                CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
            for cat in CATEGORIES {
                let _ = cat_mgr.RegisterCategory(&CLSID_CANTO_INPUT, cat, &CLSID_CANTO_INPUT);
            }
            Ok(())
        })();
        CoUninitialize();
        res?;

        // 4. Persist CantoInput in the user's Windows Language List so it ALWAYS stays in the
        // taskbar / Win+Space language tray even after restarts!
        call_install_layout_or_tip(0);
    }

    Ok(())
}

pub fn unregister_server() -> windows::core::Result<()> {
    unsafe {
        // 1. Remove from persistent Windows Language List first
        call_install_layout_or_tip(ILOT_UNINSTALL);

        // 2. Unregister TSF profile & categories
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(cat_mgr) =
            CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)
        {
            for cat in CATEGORIES {
                let _ = cat_mgr.UnregisterCategory(&CLSID_CANTO_INPUT, cat, &CLSID_CANTO_INPUT);
            }
        }
        if let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = mgr.UnregisterProfile(&CLSID_CANTO_INPUT, LANGID_ZH_HK, &GUID_CANTO_PROFILE, 0);
        }
        CoUninitialize();

        // 3. Remove COM CLSID registry tree completely (zero leftovers)
        let clsid_key_path = to_wide(&format!("CLSID\\{CLSID_CANTO_INPUT_STR}"));
        let _ = RegDeleteTreeW(HKEY_CLASSES_ROOT, PCWSTR(clsid_key_path.as_ptr()));
    }
    Ok(())
}
