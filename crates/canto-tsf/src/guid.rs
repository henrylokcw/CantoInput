#![cfg(windows)]

use windows::core::GUID;

/// COM CLSID for CantoInput Text Input Processor (TIP).
pub const CLSID_CANTO_INPUT: GUID = GUID::from_u128(0x9b3a8f10_4d62_4c9e_a5e1_7c2f8d019a4b);
pub const CLSID_CANTO_INPUT_STR: &str = "{9B3A8F10-4D62-4C9E-A5E1-7C2F8D019A4B}";

/// TSF Language Profile GUID for CantoInput Cantonese (Hong Kong SAR).
pub const GUID_CANTO_PROFILE: GUID = GUID::from_u128(0x9b3a8f11_4d62_4c9e_a5e1_7c2f8d019a4b);
pub const GUID_CANTO_PROFILE_STR: &str = "{9B3A8F11-4D62-4C9E-A5E1-7C2F8D019A4B}";

/// Taskbar / Language Bar button GUID for 廣 / 英 mode toggle.
pub const GUID_CANTO_LANGBAR_ITEM: GUID = GUID::from_u128(0x9b3a8f12_4d62_4c9e_a5e1_7c2f8d019a4b);

/// Language ID: Chinese (Traditional, Hong Kong SAR) — 0x0C04.
pub const LANGID_ZH_HK: u16 = 0x0C04;

/// Profile string passed to `InstallLayoutOrTip` so Windows 11 persists CantoInput
/// in the taskbar language switcher across restarts.
pub const LAYOUT_OR_TIP_ID: &str =
    "0C04:{9B3A8F10-4D62-4C9E-A5E1-7C2F8D019A4B}{9B3A8F11-4D62-4C9E-A5E1-7C2F8D019A4B}";

/// Embedded Win32 icon resource IDs (see res/canto.rc).
pub const IDI_CANTO_MODE: u16 = 101; // 廣 (index 0)
pub const IDI_ENG_MODE: u16 = 102;   // 英 (index 1)
pub const IDI_APP_TILE: u16 = 103;   // Fluent tile 廣 (index 2)
