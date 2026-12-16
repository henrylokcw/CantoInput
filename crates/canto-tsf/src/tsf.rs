#![cfg(windows)]

use crate::candidate_ui::{CandidateViewState, CandidateWindow};
use crate::langbar::{CantoLangBarButton, LangBarShared};
use crate::register::get_dll_path;
use canto_core::{CantoDict, CantoEngine, InputMode};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use windows::core::{implement, Interface, Result};
use windows::Win32::Foundation::{BOOL, HMODULE, LPARAM, RECT, WPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ToUnicode, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_LSHIFT, VK_MENU,
    VK_NEXT, VK_OEM_MINUS, VK_OEM_PLUS, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_RSHIFT, VK_SHIFT,
    VK_SPACE, VK_UP,
};
use windows::Win32::UI::TextServices::{
    ITfCompartmentMgr, ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext,
    ITfContextComposition, ITfEditSession, ITfEditSession_Impl, ITfInsertAtSelection,
    ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfLangBarItem, ITfLangBarItemMgr,
    ITfTextInputProcessor, ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl,
    ITfTextInputProcessor_Impl, ITfThreadMgr, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE,
    INSERT_TEXT_AT_SELECTION_FLAGS, TF_ES_ASYNCDONTCARE, TF_ES_READWRITE, TF_IAS_QUERYONLY,
    TF_INVALID_COOKIE,
};

struct InnerState {
    hmodule: HMODULE,
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    composition: Option<ITfComposition>,
    engine: Option<CantoEngine>,
    popup: Option<CandidateWindow>,
    langbar_shared: Option<Rc<LangBarShared>>,
    langbar_item: Option<ITfLangBarItem>,
    shift_alone: bool,
}

impl InnerState {
    fn new(hmodule: HMODULE) -> Self {
        Self {
            hmodule,
            thread_mgr: None,
            client_id: TF_INVALID_COOKIE,
            composition: None,
            engine: None,
            popup: None,
            langbar_shared: None,
            langbar_item: None,
            shift_alone: false,
        }
    }

    fn ensure_engine(&mut self) -> Option<&mut CantoEngine> {
        if self.engine.is_none() {
            if let Some(dict) = load_dictionary(self.hmodule) {
                self.engine = Some(CantoEngine::new(dict));
            }
        }
        if let Some(eng) = self.engine.as_mut() {
            eng.reload_config_if_changed();
            Some(eng)
        } else {
            None
        }
    }

    fn ensure_popup(&mut self) -> Option<&CandidateWindow> {
        if self.popup.is_none() {
            self.popup = CandidateWindow::new(self.hmodule);
        }
        self.popup.as_ref()
    }
}

fn set_openclose_compartment(tim: &ITfThreadMgr, tid: u32, open: bool) {
    unsafe {
        if let Ok(comp_mgr) = tim.cast::<ITfCompartmentMgr>() {
            if let Ok(comp) = comp_mgr.GetCompartment(&GUID_COMPARTMENT_KEYBOARD_OPENCLOSE) {
                let val = VARIANT::from(if open { 1i32 } else { 0i32 });
                let _ = comp.SetValue(tid, &val);
            }
        }
    }
}

fn load_dictionary(hmodule: HMODULE) -> Option<CantoDict> {
    if let Some(dll_path) = get_dll_path(hmodule) {
        if let Some(dir) = PathBuf::from(&dll_path).parent() {
            let p = dir.join("canto.dict");
            if let Ok(dict) = CantoDict::from_file(&p) {
                return Some(dict);
            }
        }
    }
    let fallback = canto_core::CantoConfig::default_dir().join("canto.dict");
    CantoDict::from_file(&fallback).ok()
}

#[implement(
    ITfTextInputProcessorEx,
    ITfTextInputProcessor,
    ITfKeyEventSink,
    ITfCompositionSink
)]
pub struct CantoTextService {
    inner: Rc<RefCell<InnerState>>,
}

impl CantoTextService {
    pub fn new(hmodule: HMODULE) -> Self {
        Self {
            inner: Rc::new(RefCell::new(InnerState::new(hmodule))),
        }
    }

    fn activate_impl(&self, ptim: Option<&ITfThreadMgr>, tid: u32) -> Result<()> {
        let Some(tim) = ptim else {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        };

        {
            let mut st = self.inner.borrow_mut();
            st.thread_mgr = Some(tim.clone());
            st.client_id = tid;
        }

        // Mark IME keyboard compartment as OPEN so Windows 11 SearchHost / UWP / AppContainer hosts
        // route keystrokes to CantoInput immediately on activation.
        set_openclose_compartment(tim, tid, true);

        // Advise KeyEventSink
        unsafe {
            let key_mgr: ITfKeystrokeMgr = tim.cast()?;
            let key_sink: ITfKeyEventSink = self.cast()?;
            key_mgr.AdviseKeyEventSink(tid, &key_sink, true)?;
        }

        // Register Taskbar 廣 / 英 Language Bar button
        unsafe {
            if let Ok(lb_mgr) = tim.cast::<ITfLangBarItemMgr>() {
                let inner_weak = Rc::downgrade(&self.inner);
                let hmodule = self.inner.borrow().hmodule;
                let shared = LangBarShared::new();
                let shared_for_cb = Rc::clone(&shared);
                let btn = CantoLangBarButton::new(
                    hmodule,
                    Rc::clone(&shared),
                    Box::new(move || {
                        if let Some(rc) = inner_weak.upgrade() {
                            let mut st = rc.borrow_mut();
                            let new_mode = if let Some(eng) = st.ensure_engine() {
                                eng.toggle_mode()
                            } else {
                                InputMode::Cantonese
                            };
                            if let Some(p) = st.popup.as_ref() {
                                p.hide();
                            }
                            if let Some(tim) = st.thread_mgr.as_ref() {
                                set_openclose_compartment(
                                    tim,
                                    st.client_id,
                                    new_mode == InputMode::Cantonese,
                                );
                            }
                            shared_for_cb.set_mode(new_mode);
                        }
                    }),
                );
                let item: ITfLangBarItem = btn.into();
                let _ = lb_mgr.AddItem(&item);
                let mut st = self.inner.borrow_mut();
                st.langbar_shared = Some(shared);
                st.langbar_item = Some(item);
            }
        }

        Ok(())
    }

    fn deactivate_impl(&self) -> Result<()> {
        let (tim, tid, lb_item) = {
            let mut st = self.inner.borrow_mut();
            if let Some(p) = st.popup.as_ref() {
                p.hide();
            }
            st.popup = None;
            st.composition = None;
            st.langbar_shared = None;
            (st.thread_mgr.take(), st.client_id, st.langbar_item.take())
        };

        if let Some(tim) = tim {
            unsafe {
                if let Ok(key_mgr) = tim.cast::<ITfKeystrokeMgr>() {
                    let _ = key_mgr.UnadviseKeyEventSink(tid);
                }
                if let Some(item) = lb_item {
                    if let Ok(lb_mgr) = tim.cast::<ITfLangBarItemMgr>() {
                        let _ = lb_mgr.RemoveItem(&item);
                    }
                }
            }
        }
        Ok(())
    }

    fn request_edit(&self, pic: &ITfContext, action: EditAction) {
        let tid = self.inner.borrow().client_id;
        let sink: Option<ITfCompositionSink> = unsafe { self.cast().ok() };
        let session: ITfEditSession = CantoEditSession {
            inner: Rc::clone(&self.inner),
            context: pic.clone(),
            comp_sink: sink,
            action: RefCell::new(Some(action)),
        }
        .into();
        unsafe {
            let _ = pic.RequestEditSession(tid, &session, TF_ES_ASYNCDONTCARE | TF_ES_READWRITE);
        }
    }
}

impl ITfTextInputProcessor_Impl for CantoTextService_Impl {
    fn Activate(&self, ptim: Option<&ITfThreadMgr>, tid: u32) -> Result<()> {
        self.activate_impl(ptim, tid)
    }

    fn Deactivate(&self) -> Result<()> {
        self.deactivate_impl()
    }
}

impl ITfTextInputProcessorEx_Impl for CantoTextService_Impl {
    fn ActivateEx(&self, ptim: Option<&ITfThreadMgr>, tid: u32, _dwflags: u32) -> Result<()> {
        self.activate_impl(ptim, tid)
    }
}

impl ITfCompositionSink_Impl for CantoTextService_Impl {
    fn OnCompositionTerminated(
        &self,
        _ecwrite: u32,
        _pcomposition: Option<&ITfComposition>,
    ) -> Result<()> {
        let mut st = self.inner.borrow_mut();
        st.composition = None;
        if let Some(eng) = st.engine.as_mut() {
            eng.clear();
        }
        if let Some(p) = st.popup.as_ref() {
            p.hide();
        }
        Ok(())
    }
}

fn is_shift_vk(vk: u32) -> bool {
    vk == VK_SHIFT.0 as u32 || vk == VK_LSHIFT.0 as u32 || vk == VK_RSHIFT.0 as u32
}

fn is_ctrl_or_alt_down() -> bool {
    unsafe {
        (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0
            || (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0
    }
}

fn vk_to_char(vk: u32, lparam: isize) -> Option<char> {
    let scan = ((lparam >> 16) & 0xFF) as u32;
    let mut kbd = [0u8; 256];
    let mut buf = [0u16; 4];
    unsafe {
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardState(&mut kbd);
        let n = ToUnicode(vk, scan, Some(&kbd), &mut buf, 0);
        if n == 1 {
            char::from_u32(buf[0] as u32)
        } else {
            None
        }
    }
}

impl ITfKeyEventSink_Impl for CantoTextService_Impl {
    fn OnSetFocus(&self, fforeground: BOOL) -> Result<()> {
        if !fforeground.as_bool() {
            if let Some(p) = self.inner.borrow().popup.as_ref() {
                p.hide();
            }
        }
        Ok(())
    }

    fn OnTestKeyDown(&self, _pic: Option<&ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let vk = wparam.0 as u32;

        if is_shift_vk(vk) {
            // Only mark shift_alone on initial press (bit 30 of lparam == 0)
            let is_repeat = (lparam.0 & (1 << 30)) != 0;
            if !is_repeat {
                self.inner.borrow_mut().shift_alone = true;
            }
            return Ok(BOOL(0));
        }
        self.inner.borrow_mut().shift_alone = false;

        if is_ctrl_or_alt_down() {
            return Ok(BOOL(0));
        }

        let mut st = self.inner.borrow_mut();
        let Some(eng) = st.ensure_engine() else {
            return Ok(BOOL(0));
        };

        if eng.mode() == InputMode::English {
            return Ok(BOOL(0));
        }

        let composing = eng.is_composing();
        let eaten = if composing {
            (0x41..=0x5A).contains(&vk)
                || (0x31..=0x39).contains(&vk)
                || vk == VK_SPACE.0 as u32
                || vk == VK_RETURN.0 as u32
                || vk == VK_BACK.0 as u32
                || vk == VK_ESCAPE.0 as u32
                || vk == VK_LEFT.0 as u32
                || vk == VK_RIGHT.0 as u32
                || vk == VK_UP.0 as u32
                || vk == VK_DOWN.0 as u32
                || vk == VK_PRIOR.0 as u32
                || vk == VK_NEXT.0 as u32
                || vk == VK_OEM_MINUS.0 as u32
                || vk == VK_OEM_PLUS.0 as u32
        } else if (0x41..=0x5A).contains(&vk) {
            // Only eat lowercase letters when not shifted (Shift+A types uppercase English)
            let shift_down = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
            !shift_down
        } else if let Some(ch) = vk_to_char(vk, lparam.0) {
            eng.map_punctuation(ch).is_some()
        } else {
            false
        };

        Ok(BOOL(if eaten { 1 } else { 0 }))
    }

    fn OnTestKeyUp(&self, pic: Option<&ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        let vk = wparam.0 as u32;
        if is_shift_vk(vk) {
            let need_cancel = {
                let mut st = self.inner.borrow_mut();
                if st.shift_alone {
                    st.shift_alone = false;
                    let had_comp = st.composition.is_some();
                    let toggled = if let Some(eng) = st.ensure_engine() {
                        if eng.config().shift_toggle_mode {
                            Some(eng.toggle_mode())
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(new_mode) = toggled {
                        if let Some(p) = st.popup.as_ref() {
                            p.hide();
                        }
                        if let Some(tim) = st.thread_mgr.as_ref() {
                            set_openclose_compartment(
                                tim,
                                st.client_id,
                                new_mode == InputMode::Cantonese,
                            );
                        }
                        if let Some(ref lb) = st.langbar_shared {
                            lb.set_mode(new_mode);
                        }
                        had_comp
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if need_cancel {
                if let Some(pic) = pic {
                    self.request_edit(pic, EditAction::CancelComposition);
                }
            }
        }
        Ok(BOOL(0))
    }

    fn OnKeyDown(&self, pic: Option<&ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let Some(pic) = pic else {
            return Ok(BOOL(0));
        };
        let vk = wparam.0 as u32;
        if is_ctrl_or_alt_down() {
            return Ok(BOOL(0));
        }

        let action = {
            let mut st = self.inner.borrow_mut();
            let Some(eng) = st.ensure_engine() else {
                return Ok(BOOL(0));
            };
            if eng.mode() == InputMode::English {
                return Ok(BOOL(0));
            }

            if !eng.is_composing() {
                if (0x41..=0x5A).contains(&vk) {
                    let ch = (b'a' + (vk - 0x41) as u8) as char;
                    eng.push_char(ch);
                    Some(EditAction::UpdateComposition)
                } else if let Some(ch) = vk_to_char(vk, lparam.0) {
                    eng.map_punctuation(ch)
                        .map(|p| EditAction::CommitText(p.to_string(), false))
                } else {
                    None
                }
            } else {
                match vk {
                    0x41..=0x5A => {
                        let shift_down =
                            unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
                        let base = if shift_down { b'A' } else { b'a' };
                        let ch = (base + (vk - 0x41) as u8) as char;
                        eng.push_char(ch);
                        Some(EditAction::UpdateComposition)
                    }
                    0x31..=0x39 => {
                        let idx = (vk - 0x31) as usize;
                        if idx < eng.current_page_candidates().len() {
                            if let Some(text) = eng.select_in_page(idx) {
                                Some(EditAction::CommitText(text, eng.is_composing()))
                            } else {
                                Some(EditAction::UpdateComposition)
                            }
                        } else {
                            Some(EditAction::UpdateComposition)
                        }
                    }
                    x if x == VK_SPACE.0 as u32 => {
                        let is_eng = eng
                            .current_page_candidates()
                            .get(eng.selected_in_page())
                            .map(|c| c.jyutping == "ENG")
                            .unwrap_or(false);
                        if let Some(mut text) = eng.commit_selected() {
                            if is_eng {
                                text.push(' ');
                            }
                            Some(EditAction::CommitText(text, eng.is_composing()))
                        } else {
                            let raw = eng.commit_raw();
                            Some(EditAction::CommitText(raw, false))
                        }
                    }
                    x if x == VK_RETURN.0 as u32 => {
                        let raw = eng.commit_raw();
                        Some(EditAction::CommitText(raw, false))
                    }
                    x if x == VK_BACK.0 as u32 => {
                        eng.backspace();
                        if eng.is_composing() {
                            Some(EditAction::UpdateComposition)
                        } else {
                            Some(EditAction::CancelComposition)
                        }
                    }
                    x if x == VK_ESCAPE.0 as u32 => {
                        eng.clear();
                        Some(EditAction::CancelComposition)
                    }
                    x if x == VK_LEFT.0 as u32 || x == VK_UP.0 as u32 => {
                        eng.move_selection(-1);
                        Some(EditAction::UpdateComposition)
                    }
                    x if x == VK_RIGHT.0 as u32 || x == VK_DOWN.0 as u32 => {
                        eng.move_selection(1);
                        Some(EditAction::UpdateComposition)
                    }
                    x if x == VK_PRIOR.0 as u32 || x == VK_OEM_MINUS.0 as u32 => {
                        eng.prev_page();
                        Some(EditAction::UpdateComposition)
                    }
                    x if x == VK_NEXT.0 as u32 || x == VK_OEM_PLUS.0 as u32 => {
                        eng.next_page();
                        Some(EditAction::UpdateComposition)
                    }
                    _ => None,
                }
            }
        };

        if let Some(act) = action {
            self.request_edit(pic, act);
            Ok(BOOL(1))
        } else {
            Ok(BOOL(0))
        }
    }

    fn OnKeyUp(&self, _pic: Option<&ITfContext>, _wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        Ok(BOOL(0))
    }

    fn OnPreservedKey(&self, _pic: Option<&ITfContext>, _rguid: *const windows::core::GUID) -> Result<BOOL> {
        Ok(BOOL(0))
    }
}

enum EditAction {
    UpdateComposition,
    CommitText(String, bool),
    CancelComposition,
}

#[implement(ITfEditSession)]
struct CantoEditSession {
    inner: Rc<RefCell<InnerState>>,
    context: ITfContext,
    comp_sink: Option<ITfCompositionSink>,
    action: RefCell<Option<EditAction>>,
}

impl ITfEditSession_Impl for CantoEditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let Some(action) = self.action.borrow_mut().take() else {
            return Ok(());
        };
        let mut st = self.inner.borrow_mut();

        match action {
            EditAction::CancelComposition => {
                if let Some(comp) = st.composition.take() {
                    unsafe {
                        if let Ok(range) = comp.GetRange() {
                            let _ = range.SetText(ec, 0, &[]);
                        }
                        let _ = comp.EndComposition(ec);
                    }
                }
                if let Some(p) = st.popup.as_ref() {
                    p.hide();
                }
            }
            EditAction::CommitText(text, keep_composing) => {
                let wide: Vec<u16> = text.encode_utf16().collect();
                unsafe {
                    if let Some(comp) = st.composition.take() {
                        if let Ok(range) = comp.GetRange() {
                            let _ = range.SetText(ec, 0, &wide);
                            let _ = range.Collapse(ec, windows::Win32::UI::TextServices::TF_ANCHOR_END);
                        }
                        let _ = comp.EndComposition(ec);
                    } else if let Ok(ins) = self.context.cast::<ITfInsertAtSelection>() {
                        let _ = ins.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &wide);
                    }
                }

                if keep_composing {
                    update_composition_and_popup(&mut st, &self.context, self.comp_sink.as_ref(), ec);
                } else if let Some(p) = st.popup.as_ref() {
                    p.hide();
                }
            }
            EditAction::UpdateComposition => {
                update_composition_and_popup(&mut st, &self.context, self.comp_sink.as_ref(), ec);
            }
        }
        Ok(())
    }
}

fn update_composition_and_popup(
    st: &mut InnerState,
    context: &ITfContext,
    comp_sink: Option<&ITfCompositionSink>,
    ec: u32,
) {
    let view_state = {
        let Some(eng) = st.engine.as_ref() else {
            return;
        };
        let cfg = eng.config();
        CandidateViewState {
            raw_input: eng.raw_input().to_string(),
            candidates: eng.current_page_candidates().to_vec(),
            selected: eng.selected_in_page(),
            page: eng.page(),
            page_count: eng.page_count(),
            show_jyutping: cfg.show_jyutping_hint,
            horizontal: cfg.candidate_orientation != "vertical",
            theme: cfg.theme.clone(),
            font_size: cfg.font_size,
        }
    };

    let preedit_w: Vec<u16> = view_state.raw_input.encode_utf16().collect();
    let mut caret_rect = RECT {
        left: 200,
        top: 200,
        right: 202,
        bottom: 224,
    };

    unsafe {
        if st.composition.is_none() {
            if let (Ok(ins), Ok(ctx_comp)) = (
                context.cast::<ITfInsertAtSelection>(),
                context.cast::<ITfContextComposition>(),
            ) {
                if let Ok(range) = ins.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[]) {
                    if let Ok(comp) = ctx_comp.StartComposition(ec, &range, comp_sink) {
                        st.composition = Some(comp);
                    }
                }
            }
        }

        if let Some(comp) = st.composition.as_ref() {
            if let Ok(range) = comp.GetRange() {
                let _ = range.SetText(ec, 0, &preedit_w);
                if let Ok(view) = context.GetActiveView() {
                    let mut rc = RECT::default();
                    let mut clipped = BOOL(0);
                    if view.GetTextExt(ec, &range, &mut rc, &mut clipped).is_ok() {
                        caret_rect = rc;
                    }
                }
            }
        }
    }

    if let Some(popup) = st.ensure_popup() {
        popup.update_and_show(caret_rect, view_state);
    }
}
