//! TSF 文字服務：接收按鍵、交給核心，再用 edit session 更新文件裡的組字區。

use std::cell::RefCell;
use std::rc::Rc;
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::OnceLock;
use std::time::Instant;

use windows::core::{implement, ComObject, Interface, Ref, Result, GUID};
use windows::Win32::Foundation::{E_FAIL, LPARAM, RECT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::TextServices::*;
use windows_core::{IUnknownImpl, BOOL};
use zhuying_core::{KeyEvent, Session, Update};

use crate::attribute::AttributeList;
use crate::langbar::ModeButton;
use crate::ui::{Anchor, Ui};
use crate::{engine, keys, settings, wide, Sta, ATTRIBUTE_INPUT};

/// 核心出錯時不能讓 app 跟著當掉：攔下來，當成沒處理。
fn guard<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(fallback)
}

/// 按鍵時間（秒），給短按 Shift 的判斷用。
fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

#[derive(Default)]
struct State {
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    thread_mgr_cookie: u32,
    session: Option<Session>,
    /// 文件裡目前的組字區，與它所在的輸入對象。
    composition: Option<(ITfComposition, ITfContext)>,
    ui: Option<Rc<Ui>>,
    /// 組字區樣式在 TSF 裡的代號。
    attribute_atom: Option<u32>,
    /// 組字區最近一次的位置，候選窗與推薦氣泡跟著它。
    anchor: Anchor,
    mode_button: Option<ComObject<ModeButton>>,
}

#[implement(ITfTextInputProcessorEx, ITfKeyEventSink, ITfCompositionSink, ITfThreadMgrEventSink, ITfDisplayAttributeProvider)]
pub struct TextService {
    state: Sta<RefCell<State>>,
}

/// 一次要寫進文件的變更。
struct Edit {
    commit: String,
    /// 組字區的新內容與游標（UTF-16 offset）；None 表示不用動。
    marked: Option<(String, usize)>,
}

impl TextService {
    pub fn new() -> TextService {
        TextService { state: Sta(RefCell::new(State::default())) }
    }

    fn with_session<T>(&self, fallback: T, body: impl FnOnce(&mut Session) -> T) -> T {
        let mut state = self.state.borrow_mut();
        match state.session.as_mut() {
            Some(session) => guard(fallback, || body(session)),
            None => fallback,
        }
    }

    /// 從核心取得按鍵處理結果（不碰文件），回傳要套用的更新。
    fn key(&self, event: &KeyEvent) -> Option<Update> {
        self.with_session(None, |session| {
            session.set_options(settings::options());
            Some(session.handle_key(event))
        })
    }

    fn test_key(&self, event: &KeyEvent) -> bool {
        self.with_session(false, |session| {
            session.set_options(settings::options());
            session.test_key(event)
        })
    }

    /// 浮動視窗與組字區位置；取出來再用，呼叫 Win32 時不佔著狀態（可能重入）。
    fn ui(&self) -> Option<(Rc<Ui>, Anchor)> {
        let state = self.state.borrow();
        Some((state.ui.clone()?, state.anchor.or_fallback()))
    }

    fn composer_is_empty(&self) -> bool {
        self.state.borrow().session.as_ref().is_none_or(|s| s.composer().is_empty())
    }
}

impl TextService_Impl {
    /// 照核心回傳的結果更新文件與視窗。
    fn apply(&self, context: Option<&ITfContext>, update: Update) {
        let edit = Edit {
            commit: update.commit.clone(),
            // 核心的組字區已經空了，文件裡的組字區也要收掉
            marked: if self.composer_is_empty() { Some((String::new(), 0)) } else { update.marked.as_ref().map(|m| (m.text.clone(), m.cursor)) },
        };
        let has_composition = self.state.borrow().composition.is_some();
        let needs_edit = !edit.commit.is_empty() || edit.marked.as_ref().is_some_and(|(text, _)| !text.is_empty() || has_composition);
        let context = context.cloned().or_else(|| self.state.borrow().composition.as_ref().map(|c| c.1.clone()));
        match (needs_edit, context) {
            (true, Some(context)) => self.request_edit(&context, edit, update),
            _ => self.update_ui(&update),
        }
    }

    fn request_edit(&self, context: &ITfContext, edit: Edit, update: Update) {
        let client_id = self.state.borrow().client_id;
        let this = self.to_object();
        let context_for_session = context.clone();
        let session = EditSession::new(move |ec| {
            this.write(ec, &context_for_session, &edit);
            this.update_ui(&update);
            Ok(())
        });
        let session: ITfEditSession = session.into();
        unsafe {
            match context.RequestEditSession(client_id, &session, TF_ES_SYNC | TF_ES_READWRITE) {
                Ok(hr) if hr == TF_E_SYNCHRONOUS => {
                    let _ = context.RequestEditSession(client_id, &session, TF_ES_ASYNC | TF_ES_READWRITE);
                }
                Ok(_) => {}
                Err(_) => {
                    let _ = context.RequestEditSession(client_id, &session, TF_ES_ASYNC | TF_ES_READWRITE);
                }
            }
        }
    }

    /// 在 edit session 裡改寫文件：送出的文字接在游標處，組字區換成新內容。
    fn write(&self, ec: u32, context: &ITfContext, edit: &Edit) {
        unsafe {
            if !edit.commit.is_empty() {
                match self.composition_range(ec, context) {
                    Some(range) => {
                        let _ = range.SetText(ec, 0, &wide(&edit.commit));
                        self.clear_attribute(ec, context, &range);
                        let _ = range.Collapse(ec, TF_ANCHOR_END);
                        set_selection(ec, context, &range);
                        self.end_composition(ec);
                    }
                    None => {
                        // app 不讓開組字區：直接插入文字
                        if let Ok(insert) = context.cast::<ITfInsertAtSelection>() {
                            let _ = insert.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &wide(&edit.commit));
                        }
                    }
                }
            }
            if let Some((text, cursor)) = &edit.marked {
                if text.is_empty() {
                    let composition = self.state.borrow().composition.as_ref().map(|c| c.0.clone());
                    if let Some(composition) = composition {
                        if let Ok(range) = composition.GetRange() {
                            let _ = range.SetText(ec, 0, &[]);
                        }
                        self.end_composition(ec);
                    }
                } else if let Some(range) = self.composition_range(ec, context) {
                    let _ = range.SetText(ec, 0, &wide(text));
                    self.set_attribute(ec, context, &range);
                    if let Ok(caret) = range.Clone() {
                        let _ = caret.Collapse(ec, TF_ANCHOR_START);
                        let mut moved = 0;
                        let _ = caret.ShiftEnd(ec, *cursor as i32, &mut moved, std::ptr::null());
                        let _ = caret.Collapse(ec, TF_ANCHOR_END);
                        set_selection(ec, context, &caret);
                    }
                }
            }
            self.locate(ec, context);
        }
    }

    /// 目前組字區的範圍；還沒有組字區就在游標處開一個。
    unsafe fn composition_range(&self, ec: u32, context: &ITfContext) -> Option<ITfRange> {
        let existing = self.state.borrow().composition.as_ref().map(|c| c.0.clone());
        if let Some(composition) = existing {
            return composition.GetRange().ok();
        }
        let insert: ITfInsertAtSelection = context.cast().ok()?;
        let range = insert.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[]).ok()?;
        let compositions: ITfContextComposition = context.cast().ok()?;
        let sink: ITfCompositionSink = self.to_interface();
        let composition = compositions.StartComposition(ec, &range, &sink).ok()?;
        let range = composition.GetRange().ok();
        self.state.borrow_mut().composition = Some((composition, context.clone()));
        range
    }

    unsafe fn end_composition(&self, ec: u32) {
        let composition = self.state.borrow_mut().composition.take();
        if let Some((composition, _)) = composition {
            let _ = composition.EndComposition(ec);
        }
    }

    fn attribute_atom(&self) -> Option<u32> {
        if let Some(atom) = self.state.borrow().attribute_atom {
            return Some(atom);
        }
        let atom = unsafe {
            let categories: ITfCategoryMgr = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER).ok()?;
            categories.RegisterGUID(&ATTRIBUTE_INPUT).ok()?
        };
        self.state.borrow_mut().attribute_atom = Some(atom);
        Some(atom)
    }

    unsafe fn set_attribute(&self, ec: u32, context: &ITfContext, range: &ITfRange) {
        let Some(atom) = self.attribute_atom() else { return };
        let Ok(property) = context.GetProperty(&GUID_PROP_ATTRIBUTE) else { return };
        let mut value = VARIANT::default();
        (*value.Anonymous.Anonymous).vt = VT_I4;
        (*value.Anonymous.Anonymous).Anonymous.lVal = atom as i32;
        let _ = property.SetValue(ec, range, &value);
    }

    unsafe fn clear_attribute(&self, ec: u32, context: &ITfContext, range: &ITfRange) {
        if let Ok(property) = context.GetProperty(&GUID_PROP_ATTRIBUTE) {
            let _ = property.Clear(ec, range);
        }
    }

    /// 記下組字區與游標在螢幕上的位置。
    unsafe fn locate(&self, ec: u32, context: &ITfContext) {
        let Ok(view) = context.GetActiveView() else { return };
        let composition = self.state.borrow().composition.as_ref().map(|c| c.0.clone());
        let range = match composition {
            Some(composition) => composition.GetRange().ok(),
            None => selection(ec, context),
        };
        let Some(range) = range else { return };
        let mut line = RECT::default();
        let mut clipped = BOOL::default();
        if view.GetTextExt(ec, &range, &mut line, &mut clipped).is_err() {
            return;
        }
        let mut caret = line;
        if let Some(end) = selection(ec, context) {
            let mut rect = RECT::default();
            if view.GetTextExt(ec, &end, &mut rect, &mut clipped).is_ok() && rect.bottom > rect.top {
                caret = rect;
            }
        }
        self.state.borrow_mut().anchor = Anchor { line, caret };
    }

    fn update_ui(&self, update: &Update) {
        let Some((ui, anchor)) = self.ui() else { return };
        match &update.candidates {
            Some(view) if !view.items.is_empty() => {
                let page = (view.pages > 1).then(|| format!("{}/{}", view.page + 1, view.pages));
                ui.show_candidates(view.items.clone(), view.selected, page, anchor);
            }
            _ => ui.hide_candidates(),
        }
        match &update.suggestion {
            Some(text) if update.candidates.is_none() => ui.show_bubble(text.clone(), anchor),
            _ => ui.hide_bubble(),
        }
        if let Some(badge) = update.badge {
            ui.show_badge(badge, anchor);
        }
        self.refresh_mode_button(engine().is_some_and(|e| e.english_only("")));
    }

    fn refresh_mode_button(&self, english: bool) {
        let button = self.state.borrow().mode_button.clone();
        if let Some(button) = button {
            button.set_english(english);
        }
    }

    /// 送出整個組字區（失去焦點、停用輸入法時）。
    fn commit_all(&self) {
        let update = self.with_session(None, |session| Some(session.commit()));
        if let Some(update) = update {
            self.apply(None, update);
        }
    }

    // MARK: 輸入法選單（語言列按鈕）

    pub fn toggle_english(&self) {
        let Some(engine) = engine() else { return };
        self.commit_all();
        let english = !engine.english_only("");
        engine.set_english_only("", english);
        if let Some((ui, anchor)) = self.ui() {
            ui.show_badge(if english { "A" } else { "注" }, anchor);
        }
        self.refresh_mode_button(english);
    }

    pub fn toggle_suggestions(&self) {
        let options = settings::options();
        settings::set_suggestions(!options.suggestions);
        if let Some((ui, _)) = self.ui() {
            ui.hide_bubble();
        }
    }

    pub fn toggle_shift_english(&self) {
        let options = settings::options();
        settings::set_shift_toggles_english(!options.shift_toggles_english);
        if let Some(engine) = engine() {
            engine.reset_english_only();
        }
        self.refresh_mode_button(false);
    }

    pub fn clear_memory(&self) {
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDOK, MB_ICONWARNING, MB_OKCANCEL};
        let answer = unsafe {
            MessageBoxW(
                None,
                windows::core::w!("選過的字與中英判斷會全部清掉，無法復原。"),
                windows::core::w!("清除學習記錄？"),
                MB_OKCANCEL | MB_ICONWARNING,
            )
        };
        if answer == IDOK {
            if let Some(engine) = engine() {
                engine.memory().clear();
            }
        }
    }
}

unsafe fn selection(ec: u32, context: &ITfContext) -> Option<ITfRange> {
    let mut selections = [TF_SELECTION::default()];
    let mut fetched = 0;
    context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut selections, &mut fetched).ok()?;
    if fetched == 0 {
        return None;
    }
    let [selection] = selections;
    ManuallyDrop::into_inner(selection.range)
}

unsafe fn set_selection(ec: u32, context: &ITfContext, range: &ITfRange) {
    let selection = TF_SELECTION {
        range: ManuallyDrop::new(Some(range.clone())),
        style: TF_SELECTIONSTYLE { ase: TF_AE_NONE, fInterimChar: false.into() },
    };
    let _ = context.SetSelection(ec, std::slice::from_ref(&selection));
    drop(ManuallyDrop::into_inner(selection.range));
}

/// 輸入對象上的旗標；沒設過的是空值，算沒開。
unsafe fn compartment_is_set(context: &ITfContext, id: &GUID) -> bool {
    let value = context.cast::<ITfCompartmentMgr>().and_then(|manager| manager.GetCompartment(id)).and_then(|compartment| compartment.GetValue());
    value.is_ok_and(|value| value.Anonymous.Anonymous.vt == VT_I4 && value.Anonymous.Anonymous.Anonymous.lVal != 0)
}

// MARK: 啟用與停用

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, thread_mgr: Ref<ITfThreadMgr>, client_id: u32) -> Result<()> {
        self.ActivateEx(thread_mgr, client_id, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        guard(Ok(()), || {
            self.commit_all();
            // 先把東西從狀態裡拿出來，呼叫 TSF 時不佔著狀態
            let (thread_mgr, client_id, cookie, button, ui) = {
                let mut state = self.state.borrow_mut();
                state.composition = None;
                state.session = None;
                (state.thread_mgr.take(), state.client_id, state.thread_mgr_cookie, state.mode_button.take(), state.ui.take())
            };
            if let Some(thread_mgr) = thread_mgr {
                unsafe {
                    if let Ok(keystrokes) = thread_mgr.cast::<ITfKeystrokeMgr>() {
                        let _ = keystrokes.UnadviseKeyEventSink(client_id);
                    }
                    if let Ok(source) = thread_mgr.cast::<ITfSource>() {
                        let _ = source.UnadviseSink(cookie);
                    }
                    if let (Some(button), Ok(items)) = (button, thread_mgr.cast::<ITfLangBarItemMgr>()) {
                        let _ = items.RemoveItem(&button.to_interface::<ITfLangBarItemButton>());
                    }
                }
            }
            drop(ui);
            Ok(())
        })
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, thread_mgr: Ref<ITfThreadMgr>, client_id: u32, flags: u32) -> Result<()> {
        guard(Err(E_FAIL.into()), || self.activate(thread_mgr, client_id, flags))
    }
}

impl TextService_Impl {
    fn activate(&self, thread_mgr: Ref<ITfThreadMgr>, client_id: u32, _flags: u32) -> Result<()> {
        let thread_mgr = thread_mgr.ok()?.clone();
        {
            let mut state = self.state.borrow_mut();
            state.client_id = client_id;
            state.session = engine().map(Session::new);
            state.ui = Some(Rc::new(Ui::new()));
        }
        unsafe {
            let keystrokes: ITfKeystrokeMgr = thread_mgr.cast()?;
            keystrokes.AdviseKeyEventSink(client_id, &self.to_interface::<ITfKeyEventSink>(), true)?;
            let source: ITfSource = thread_mgr.cast()?;
            let cookie = source.AdviseSink(&ITfThreadMgrEventSink::IID, &self.to_interface::<ITfThreadMgrEventSink>())?;
            self.state.borrow_mut().thread_mgr_cookie = cookie;
            if let Ok(items) = thread_mgr.cast::<ITfLangBarItemMgr>() {
                let button = ComObject::new(ModeButton::new(self.to_object()));
                if items.AddItem(&button.to_interface::<ITfLangBarItemButton>()).is_ok() {
                    self.state.borrow_mut().mode_button = Some(button);
                }
            }
        }
        self.state.borrow_mut().thread_mgr = Some(thread_mgr);
        self.with_session((), |session| drop(session.activate("")));
        Ok(())
    }
}

// MARK: 按鍵

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, _foreground: BOOL) -> Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        self.on_key(|| self.test_key_down(context, wparam, lparam))
    }

    fn OnKeyDown(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        self.on_key(|| self.key_down(context, wparam, lparam))
    }

    fn OnTestKeyUp(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        self.on_key(|| self.key_up(context, wparam, lparam))
    }

    fn OnKeyUp(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        self.on_key(|| self.key_up(context, wparam, lparam))
    }

    fn OnPreservedKey(&self, _context: Ref<ITfContext>, _guid: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl TextService_Impl {
    /// 四個按鍵入口共用：焦點不在能輸入文字的地方時，按鍵原封不動還給 app，短按 Shift 也不切換。
    fn on_key(&self, body: impl FnOnce() -> Result<BOOL>) -> Result<BOOL> {
        guard(Ok(false.into()), || {
            if self.keyboard_disabled() {
                if let Some(engine) = engine() {
                    engine.cancel_shift();
                }
                return Ok(false.into());
            }
            body()
        })
    }

    /// 焦點沒有輸入對象，或 app 標明那裡不收文字（網頁的非輸入區、密碼欄等）。
    /// TSF 在這種時候仍會把按鍵送來，要由輸入法自己判斷。
    fn keyboard_disabled(&self) -> bool {
        let Some(thread_mgr) = self.state.borrow().thread_mgr.clone() else { return true };
        let Ok(context) = (unsafe { thread_mgr.GetFocus().and_then(|document| document.GetTop()) }) else { return true };
        [GUID_COMPARTMENT_KEYBOARD_DISABLED, GUID_COMPARTMENT_EMPTYCONTEXT].iter().any(|id| unsafe { compartment_is_set(&context, id) })
    }

    fn test_key_down(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let vk = wparam.0 as u16;
        if keys::is_modifier(vk) {
            self.modifier_down(vk, lparam);
            return Ok(false.into());
        }
        let event = keys::event(vk);
        if self.test_key(&event) {
            return Ok(true.into());
        }
        // 交還給 app 的鍵：先讓核心送出組字區，app 才會收到正確的文字順序
        if let Some(update) = self.key(&event) {
            self.apply(context.as_ref(), update);
        }
        Ok(false.into())
    }

    /// 修飾鍵按下。有些 app（例如新版記事本）不先問 OnTestKeyDown 就直接送 OnKeyDown，
    /// 所以兩邊都會走到這裡；重複記一次時間沒有影響。
    fn modifier_down(&self, vk: u16, lparam: LPARAM) {
        let Some(engine) = engine() else { return };
        // 單獨按下 Shift（不是長按重複）才開始計時；按了其他修飾鍵就不算短按
        let repeat = lparam.0 & (1 << 30) != 0;
        if keys::is_shift(vk) && !keys::modifier_down() {
            if !repeat {
                self.with_session((), |session| session.shift_down(now()));
            }
        } else {
            engine.cancel_shift();
        }
    }

    fn key_down(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        let vk = wparam.0 as u16;
        if keys::is_modifier(vk) {
            self.modifier_down(vk, lparam);
            return Ok(false.into());
        }
        let event = keys::event(vk);
        let Some(update) = self.key(&event) else { return Ok(false.into()) };
        let handled = update.handled;
        self.apply(context.as_ref(), update);
        Ok(handled.into())
    }

    fn key_up(&self, context: Ref<ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        if keys::is_shift(wparam.0 as u16) {
            let update = self.with_session(None, |session| {
                session.set_options(settings::options());
                session.shift_up(now())
            });
            if let Some(update) = update {
                self.apply(context.as_ref(), update);
            }
        }
        Ok(false.into())
    }
}

// MARK: 組字區與焦點

impl ITfCompositionSink_Impl for TextService_Impl {
    /// app 自己結束了組字區（例如點了別的地方）：文件裡的文字留著，核心的組字區清掉。
    fn OnCompositionTerminated(&self, ec: u32, composition: Ref<ITfComposition>) -> Result<()> {
        guard(Ok(()), || self.composition_terminated(ec, composition))
    }
}

impl TextService_Impl {
    fn composition_terminated(&self, ec: u32, composition: Ref<ITfComposition>) -> Result<()> {
        let ours = self.state.borrow_mut().composition.take();
        if let (Some((_, context)), Some(composition)) = (ours, composition.as_ref()) {
            if let Ok(range) = unsafe { composition.GetRange() } {
                unsafe { self.clear_attribute(ec, &context, &range) };
            }
        }
        self.with_session((), |session| {
            session.commit();
        });
        if let Some((ui, _)) = self.ui() {
            ui.hide_all();
        }
        Ok(())
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _document: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _document: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    /// 換了輸入對象：送出原本的組字區，前文不再可靠。
    fn OnSetFocus(&self, _focus: Ref<ITfDocumentMgr>, _previous: Ref<ITfDocumentMgr>) -> Result<()> {
        guard(Ok(()), || {
            self.commit_all();
            if let Some((ui, _)) = self.ui() {
                ui.hide_all();
            }
            self.with_session((), |session| drop(session.activate("")));
            Ok(())
        })
    }

    fn OnPushContext(&self, _context: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, _context: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }
}

impl ITfDisplayAttributeProvider_Impl for TextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(AttributeList::new().into())
    }

    fn GetDisplayAttributeInfo(&self, guid: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        if !guid.is_null() && unsafe { *guid } == ATTRIBUTE_INPUT {
            Ok(crate::attribute::InputAttribute.into())
        } else {
            Err(E_FAIL.into())
        }
    }
}

// MARK: edit session

/// 把一段程式包成 TSF 的 edit session；TSF 給了編輯權限（edit cookie）才會執行。
#[implement(ITfEditSession)]
struct EditSession {
    body: Sta<Box<dyn Fn(u32) -> Result<()>>>,
}

impl EditSession {
    fn new(body: impl Fn(u32) -> Result<()> + 'static) -> EditSession {
        EditSession { body: Sta(Box::new(body)) }
    }
}

impl ITfEditSession_Impl for EditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        guard(Ok(()), || (self.body)(ec))
    }
}
