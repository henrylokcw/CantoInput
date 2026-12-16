#![cfg(windows)]

use crate::guid::{GUID_CANTO_LANGBAR_ITEM, IDI_CANTO_MODE, IDI_ENG_MODE};
use canto_core::InputMode;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::core::{implement, IUnknown, Interface, Result, BSTR, GUID};
use windows::Win32::Foundation::{BOOL, HMODULE, POINT, RECT};
use windows::Win32::UI::TextServices::{
    ITfLangBarItem, ITfLangBarItemButton, ITfLangBarItemButton_Impl, ITfLangBarItemSink,
    ITfLangBarItem_Impl, ITfMenu, ITfSource, ITfSource_Impl, TfLBIClick, GUID_LBI_INPUTMODE,
    TF_LANGBARITEMINFO, TF_LBI_BMPF_VERTICAL, TF_LBI_ICON, TF_LBI_STYLE_BTN_BUTTON,
    TF_LBI_STYLE_SHOWNINTRAY,
};
use windows::Win32::UI::WindowsAndMessaging::{LoadImageW, HICON, IMAGE_ICON, LR_SHARED};

/// Taskbar / Language Bar button showing `廣` (Cantonese) or `英` (English).
/// Clicking it toggles the input mode just like Microsoft's built-in IME.
#[implement(ITfLangBarItemButton, ITfLangBarItem, ITfSource)]
pub struct CantoLangBarButton {
    hmodule: HMODULE,
    mode: Cell<InputMode>,
    sink: RefCell<Option<ITfLangBarItemSink>>,
    on_toggle: Box<dyn Fn()>,
}

static NEXT_COOKIE: AtomicUsize = AtomicUsize::new(1);

impl CantoLangBarButton {
    pub fn new(hmodule: HMODULE, on_toggle: Box<dyn Fn()>) -> Self {
        Self {
            hmodule,
            mode: Cell::new(InputMode::Cantonese),
            sink: RefCell::new(None),
            on_toggle,
        }
    }

    pub fn set_mode(&self, mode: InputMode) {
        self.mode.set(mode);
        if let Some(sink) = self.sink.borrow().as_ref() {
            unsafe {
                let _ = sink.OnUpdate(TF_LBI_ICON);
            }
        }
    }
}

impl ITfLangBarItem_Impl for CantoLangBarButton_Impl {
    fn GetInfo(&self, pinfo: *mut TF_LANGBARITEMINFO) -> Result<()> {
        if pinfo.is_null() {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        unsafe {
            let info = &mut *pinfo;
            info.clsidService = crate::guid::CLSID_CANTO_INPUT;
            info.guidItem = GUID_LBI_INPUTMODE;
            info.dwStyle = TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY;
            info.ulSort = 0;
            let desc: Vec<u16> = "CantoInput (廣)".encode_utf16().collect();
            let n = desc.len().min(info.szDescription.len() - 1);
            info.szDescription[..n].copy_from_slice(&desc[..n]);
            info.szDescription[n] = 0;
        }
        Ok(())
    }

    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }

    fn Show(&self, _fshow: BOOL) -> Result<()> {
        Ok(())
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        let tip = match self.mode.get() {
            InputMode::Cantonese => "CantoInput — 廣東話 (Click or Shift to switch to English)",
            InputMode::English => "CantoInput — English (Click or Shift to switch to 廣東話)",
        };
        Ok(BSTR::from(tip))
    }
}

impl ITfLangBarItemButton_Impl for CantoLangBarButton_Impl {
    fn OnClick(&self, _click: TfLBIClick, _pt: &POINT, _prcarea: *const RECT) -> Result<()> {
        (self.on_toggle)();
        Ok(())
    }

    fn InitMenu(&self, _pmenu: Option<&ITfMenu>) -> Result<()> {
        Ok(())
    }

    fn OnMenuSelect(&self, _wid: u32) -> Result<()> {
        Ok(())
    }

    fn GetIcon(&self) -> Result<HICON> {
        let res_id = match self.mode.get() {
            InputMode::Cantonese => IDI_CANTO_MODE,
            InputMode::English => IDI_ENG_MODE,
        };
        unsafe {
            let handle = LoadImageW(
                self.hmodule,
                windows::core::PCWSTR(res_id as usize as *const u16),
                IMAGE_ICON,
                16,
                16,
                LR_SHARED,
            )?;
            Ok(HICON(handle.0))
        }
    }

    fn GetText(&self) -> Result<BSTR> {
        let _ = (GUID_CANTO_LANGBAR_ITEM, TF_LBI_BMPF_VERTICAL);
        let label = match self.mode.get() {
            InputMode::Cantonese => "廣",
            InputMode::English => "英",
        };
        Ok(BSTR::from(label))
    }
}

impl ITfSource_Impl for CantoLangBarButton_Impl {
    fn AdviseSink(&self, riid: *const GUID, punk: Option<&IUnknown>) -> Result<u32> {
        if riid.is_null() {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        unsafe {
            if *riid != ITfLangBarItemSink::IID {
                return Err(windows::Win32::Foundation::E_NOINTERFACE.into());
            }
        }
        let punk = punk.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG))?;
        let sink: ITfLangBarItemSink = punk.cast()?;
        *self.sink.borrow_mut() = Some(sink);
        Ok(NEXT_COOKIE.fetch_add(1, Ordering::Relaxed) as u32)
    }

    fn UnadviseSink(&self, _dwcookie: u32) -> Result<()> {
        *self.sink.borrow_mut() = None;
        Ok(())
    }
}
