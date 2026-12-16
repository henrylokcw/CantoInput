#![cfg(windows)]

use canto_core::Candidate;
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::Once;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMSBT_TRANSIENTWINDOW, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetMonitorInfoW, GetTextExtentPoint32W, InvalidateRect, MonitorFromPoint,
    RoundRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE,
    FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, LoadCursorW,
    RegisterClassW, SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, HWND_TOPMOST, IDC_ARROW, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE,
    WM_ERASEBKGND, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const WINDOW_CLASS: PCWSTR = w!("CantoInputCandidateWnd");
static REGISTER_CLASS_ONCE: Once = Once::new();

#[derive(Clone, Default)]
pub struct CandidateViewState {
    pub raw_input: String,
    pub candidates: Vec<Candidate>,
    pub selected: usize,
    pub page: usize,
    pub page_count: usize,
    pub show_jyutping: bool,
    pub horizontal: bool,
    pub theme: String,
    pub font_size: u32,
}

struct Palette {
    dark: bool,
    bg: COLORREF,
    border: COLORREF,
    text_primary: COLORREF,
    text_secondary: COLORREF,
    item_selected_bg: COLORREF,
    accent: COLORREF,
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

fn is_system_dark_mode() -> bool {
    let mut val: u32 = 1;
    let mut sz: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut _),
            Some(&mut sz),
        )
    };
    if status.is_ok() {
        val == 0
    } else {
        true
    }
}

fn read_system_accent(dark: bool) -> COLORREF {
    let mut abgr: u32 = 0;
    let mut sz: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut abgr as *mut u32 as *mut _),
            Some(&mut sz),
        )
    };
    if status.is_ok() && abgr != 0 {
        let r = (abgr & 0xFF) as u8;
        let g = ((abgr >> 8) & 0xFF) as u8;
        let b = ((abgr >> 16) & 0xFF) as u8;
        rgb(r, g, b)
    } else if dark {
        rgb(96, 205, 255) // Windows 11 Dark Fluent Accent (#60CDFF)
    } else {
        rgb(0, 103, 192) // Windows 11 Light Fluent Accent (#0067C0)
    }
}

fn build_palette(theme: &str) -> Palette {
    let dark = match theme {
        "dark" => true,
        "light" => false,
        _ => is_system_dark_mode(),
    };
    let accent = read_system_accent(dark);
    if dark {
        Palette {
            dark: true,
            bg: rgb(44, 44, 44),             // #2C2C2C Windows 11 Dark Flyout
            border: rgb(66, 66, 66),         // #424242 Subtle Stroke
            text_primary: rgb(255, 255, 255),
            text_secondary: rgb(180, 180, 180),
            item_selected_bg: rgb(58, 58, 58),
            accent,
        }
    } else {
        Palette {
            dark: false,
            bg: rgb(249, 249, 249),          // #F9F9F9 Windows 11 Light Flyout
            border: rgb(222, 222, 222),
            text_primary: rgb(27, 27, 27),
            text_secondary: rgb(102, 102, 102),
            item_selected_bg: rgb(236, 236, 236),
            accent,
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().collect()
}

fn create_ui_font(height: i32, bold: bool) -> HFONT {
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            if bold { FW_SEMIBOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Microsoft JhengHei UI"),
        )
    }
}

pub struct CandidateWindow {
    hwnd: HWND,
    state: Box<RefCell<CandidateViewState>>,
}

impl CandidateWindow {
    pub fn new(hmodule: HMODULE) -> Option<Self> {
        unsafe {
            REGISTER_CLASS_ONCE.call_once(|| {
                let wc = WNDCLASSW {
                    style: CS_HREDRAW | CS_VREDRAW,
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: hmodule.into(),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    lpszClassName: WINDOW_CLASS,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);
            });

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                WINDOW_CLASS,
                w!("CantoInput"),
                WS_POPUP,
                0,
                0,
                240,
                72,
                None,
                None,
                hmodule,
                None,
            )
            .ok()?;

            // Apply Windows 11 native Fluent Design attributes (rounded corners + Acrylic backdrop)
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of_val(&corner) as u32,
            );
            let backdrop = DWMSBT_TRANSIENTWINDOW;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop as *const _ as *const _,
                std::mem::size_of_val(&backdrop) as u32,
            );

            let state = Box::new(RefCell::new(CandidateViewState::default()));
            let ptr = &*state as *const RefCell<CandidateViewState> as isize;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr);

            Some(Self { hwnd, state })
        }
    }

    pub fn update_and_show(&self, anchor: RECT, new_state: CandidateViewState) {
        if new_state.raw_input.is_empty() && new_state.candidates.is_empty() {
            self.hide();
            return;
        }

        let palette = build_palette(&new_state.theme);
        let (width, height) = measure_window(&new_state);

        *self.state.borrow_mut() = new_state;

        unsafe {
            let dark_val: i32 = if palette.dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const _ as *const _,
                std::mem::size_of_val(&dark_val) as u32,
            );

            // Clamp popup cleanly inside the current monitor's work area
            let mut x = anchor.left;
            let mut y = anchor.bottom + 6;

            let pt = POINT {
                x: anchor.left,
                y: anchor.bottom,
            };
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let work = mi.rcWork;
                if x + width > work.right - 8 {
                    x = (work.right - width - 8).max(work.left + 8);
                }
                if x < work.left + 8 {
                    x = work.left + 8;
                }
                if y + height > work.bottom - 8 {
                    y = (anchor.top - height - 6).max(work.top + 8);
                }
            }

            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for CandidateWindow {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn measure_window(state: &CandidateViewState) -> (i32, i32) {
    let fs = state.font_size.clamp(12, 24) as i32;
    let header_h = fs + 14;
    let pad = 8;

    if state.horizontal {
        let mut total_w = pad * 2;
        for c in &state.candidates {
            let chars = c.text.chars().count() as i32;
            let hint = if state.show_jyutping {
                (c.jyutping.len() as i32).min(12) * (fs / 2)
            } else {
                0
            };
            total_w += 30 + chars * (fs + 3) + hint + 14;
        }
        let min_w = (state.raw_input.len() as i32 * (fs / 2 + 2) + 96).max(200);
        let w = total_w.max(min_w).min(780);
        let h = header_h + fs + 24 + pad;
        (w, h)
    } else {
        let mut max_w = 220;
        for c in &state.candidates {
            let chars = c.text.chars().count() as i32;
            let hint = if state.show_jyutping {
                c.jyutping.len() as i32 * (fs / 2 + 1) + 12
            } else {
                0
            };
            let item_w = 42 + chars * (fs + 3) + hint + pad * 2;
            if item_w > max_w {
                max_w = item_w;
            }
        }
        let row_h = fs + 16;
        let h = header_h + (state.candidates.len().max(1) as i32) * row_h + pad * 2;
        (max_w.min(520), h)
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<CandidateViewState>;
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let state = (*ptr).borrow();
                paint_window(hdc, &ps.rcPaint, &state);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_window(hdc: windows::Win32::Graphics::Gdi::HDC, rc: &RECT, state: &CandidateViewState) {
    let pal = build_palette(&state.theme);
    let fs = state.font_size.clamp(12, 24) as i32;

    // Background fill
    let bg_brush = CreateSolidBrush(pal.bg);
    FillRect(hdc, rc, bg_brush);
    let _ = DeleteObject(bg_brush);

    // Subtle 1px Fluent border
    let border_pen = CreatePen(PS_SOLID, 1, pal.border);
    let old_pen = SelectObject(hdc, border_pen);
    let null_brush = HBRUSH(windows::Win32::Graphics::Gdi::GetStockObject(
        windows::Win32::Graphics::Gdi::NULL_BRUSH,
    ).0);
    let old_brush = SelectObject(hdc, null_brush);
    let _ = RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, 12, 12);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(border_pen);

    SetBkMode(hdc, TRANSPARENT);

    let main_font = create_ui_font(fs + 2, false);
    let header_font = create_ui_font(fs - 1, true);
    let hint_font = create_ui_font((fs - 3).max(11), false);

    // Header row: raw Jyutping + page indicator (e.g. "gwongdungwaa   1/3")
    let header_h = fs + 12;
    let old_font = SelectObject(hdc, header_font);
    SetTextColor(hdc, pal.accent);
    let mut header_rc = RECT {
        left: 12,
        top: 6,
        right: rc.right - 56,
        bottom: 6 + header_h,
    };
    let mut raw_w = to_wide(&state.raw_input);
    DrawTextW(hdc, &mut raw_w, &mut header_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

    if state.page_count > 1 {
        SetTextColor(hdc, pal.text_secondary);
        let page_str = format!("{}/{}", state.page + 1, state.page_count);
        let mut page_w = to_wide(&page_str);
        let mut page_rc = RECT {
            left: rc.right - 54,
            top: 6,
            right: rc.right - 10,
            bottom: 6 + header_h,
        };
        DrawTextW(hdc, &mut page_w, &mut page_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    }

    // Candidates list
    let body_top = 6 + header_h + 2;
    if state.horizontal {
        let mut x = 8;
        let item_h = fs + 18;
        for (i, cand) in state.candidates.iter().enumerate() {
            SelectObject(hdc, main_font);
            let label = format!("{} {}", i + 1, cand.text);
            let mut label_w = to_wide(&label);
            let mut sz = windows::Win32::Foundation::SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &label_w, &mut sz);

            let mut hint_w_px = 0;
            let mut hint_wide = Vec::new();
            if state.show_jyutping && !cand.jyutping.is_empty() {
                SelectObject(hdc, hint_font);
                hint_wide = to_wide(&cand.jyutping);
                let mut hsz = windows::Win32::Foundation::SIZE::default();
                let _ = GetTextExtentPoint32W(hdc, &hint_wide, &mut hsz);
                hint_w_px = hsz.cx + 6;
            }

            let item_w = sz.cx + hint_w_px + 20;
            let item_rc = RECT {
                left: x,
                top: body_top,
                right: x + item_w,
                bottom: body_top + item_h,
            };

            if i == state.selected {
                // Fluent selected pill background + 3px accent indicator bar
                let sel_brush = CreateSolidBrush(pal.item_selected_bg);
                let sel_pen = CreatePen(PS_SOLID, 1, pal.item_selected_bg);
                let op = SelectObject(hdc, sel_pen);
                let ob = SelectObject(hdc, sel_brush);
                let _ = RoundRect(hdc, item_rc.left, item_rc.top, item_rc.right, item_rc.bottom, 8, 8);
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                let _ = DeleteObject(sel_brush);
                let _ = DeleteObject(sel_pen);

                let pill = RECT {
                    left: item_rc.left + 2,
                    top: item_rc.top + 6,
                    right: item_rc.left + 5,
                    bottom: item_rc.bottom - 6,
                };
                let acc_brush = CreateSolidBrush(pal.accent);
                FillRect(hdc, &pill, acc_brush);
                let _ = DeleteObject(acc_brush);
            }

            SelectObject(hdc, main_font);
            SetTextColor(hdc, pal.text_primary);
            let mut text_rc = RECT {
                left: item_rc.left + 10,
                top: item_rc.top,
                right: item_rc.left + 10 + sz.cx + 4,
                bottom: item_rc.bottom,
            };
            DrawTextW(hdc, &mut label_w, &mut text_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

            if !hint_wide.is_empty() {
                SelectObject(hdc, hint_font);
                SetTextColor(hdc, pal.text_secondary);
                let mut hrc = RECT {
                    left: text_rc.right + 2,
                    top: item_rc.top + 1,
                    right: item_rc.right - 6,
                    bottom: item_rc.bottom,
                };
                DrawTextW(hdc, &mut hint_wide, &mut hrc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }

            x += item_w + 4;
        }
    } else {
        let row_h = fs + 16;
        for (i, cand) in state.candidates.iter().enumerate() {
            let y = body_top + (i as i32) * row_h;
            let row_rc = RECT {
                left: 8,
                top: y,
                right: rc.right - 8,
                bottom: y + row_h - 2,
            };
            if i == state.selected {
                let sel_brush = CreateSolidBrush(pal.item_selected_bg);
                let sel_pen = CreatePen(PS_SOLID, 1, pal.item_selected_bg);
                let op = SelectObject(hdc, sel_pen);
                let ob = SelectObject(hdc, sel_brush);
                let _ = RoundRect(hdc, row_rc.left, row_rc.top, row_rc.right, row_rc.bottom, 8, 8);
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                let _ = DeleteObject(sel_brush);
                let _ = DeleteObject(sel_pen);

                let pill = RECT {
                    left: row_rc.left + 2,
                    top: row_rc.top + 6,
                    right: row_rc.left + 5,
                    bottom: row_rc.bottom - 6,
                };
                let acc_brush = CreateSolidBrush(pal.accent);
                FillRect(hdc, &pill, acc_brush);
                let _ = DeleteObject(acc_brush);
            }

            SelectObject(hdc, main_font);
            SetTextColor(hdc, pal.text_primary);
            let label = format!("{}  {}", i + 1, cand.text);
            let mut label_w = to_wide(&label);
            let mut sz = windows::Win32::Foundation::SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &label_w, &mut sz);
            let mut text_rc = RECT {
                left: row_rc.left + 12,
                top: row_rc.top,
                right: row_rc.right - 8,
                bottom: row_rc.bottom,
            };
            DrawTextW(hdc, &mut label_w, &mut text_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

            if state.show_jyutping && !cand.jyutping.is_empty() {
                SelectObject(hdc, hint_font);
                SetTextColor(hdc, pal.text_secondary);
                let mut hint_w = to_wide(&cand.jyutping);
                let mut hrc = RECT {
                    left: row_rc.left + 12 + sz.cx + 10,
                    top: row_rc.top + 1,
                    right: row_rc.right - 8,
                    bottom: row_rc.bottom,
                };
                DrawTextW(hdc, &mut hint_w, &mut hrc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }
        }
    }

    SelectObject(hdc, old_font);
    let _ = DeleteObject(main_font);
    let _ = DeleteObject(header_font);
    let _ = DeleteObject(hint_font);
}
