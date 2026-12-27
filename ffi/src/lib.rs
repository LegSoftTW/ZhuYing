//! 注英核心的 C 介面，見 include/zhuying.h。

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr;
use std::sync::Arc;

use zhuying_core::{Engine, KeyCode, KeyEvent, Options, Session, Update};

pub struct ZYEngine(Arc<Engine>);

pub struct ZYSession {
    session: Session,
    update: ZYUpdate,
    strings: Vec<CString>,
    candidates: Vec<*const c_char>,
}

#[repr(C)]
pub struct ZYUpdate {
    handled: bool,
    commit: *const c_char,
    has_marked: bool,
    marked: *const c_char,
    cursor: u32,
    suggestion: *const c_char,
    badge: *const c_char,
    candidates: *const *const c_char,
    candidate_count: u32,
    selected: u32,
    page: u32,
    pages: u32,
}

const EMPTY: &CStr = c"";

impl ZYSession {
    fn keep(&mut self, text: &str) -> *const c_char {
        // 內嵌的 NUL 不會出現；出現就當成空字串
        self.strings.push(CString::new(text).unwrap_or_default());
        self.strings.last().map_or(EMPTY.as_ptr(), |s| s.as_ptr())
    }

    fn publish(&mut self, update: Update) -> *const ZYUpdate {
        self.strings.clear();
        self.candidates.clear();
        let commit = self.keep(&update.commit);
        let marked = update.marked.as_ref().map(|m| self.keep(&m.text));
        let suggestion = update.suggestion.as_deref().map(|s| self.keep(s));
        let badge = update.badge.map(|b| self.keep(b));
        let view = update.candidates.as_ref();
        for item in view.map(|v| v.items.as_slice()).unwrap_or_default() {
            let pointer = self.keep(item);
            self.candidates.push(pointer);
        }
        self.update = ZYUpdate {
            handled: update.handled,
            commit,
            has_marked: marked.is_some(),
            marked: marked.unwrap_or(EMPTY.as_ptr()),
            cursor: update.marked.map_or(0, |m| m.cursor as u32),
            suggestion: suggestion.unwrap_or(ptr::null()),
            badge: badge.unwrap_or(ptr::null()),
            candidates: self.candidates.as_ptr(),
            candidate_count: self.candidates.len() as u32,
            selected: view.map_or(0, |v| v.selected as u32),
            page: view.map_or(0, |v| v.page as u32),
            pages: view.map_or(0, |v| v.pages as u32),
        };
        &self.update
    }

    fn publish_some(&mut self, update: Option<Update>) -> *const ZYUpdate {
        update.map_or(ptr::null(), |update| self.publish(update))
    }
}

/// 核心出錯時不能讓整個輸入法程序跟著結束：攔下來，當成這次事件沒處理。
fn guard<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(fallback)
}

unsafe fn path(text: *const c_char) -> Option<PathBuf> {
    (!text.is_null()).then(|| PathBuf::from(CStr::from_ptr(text).to_string_lossy().into_owned()))
}

/// # Safety
/// 兩個參數都必須是 NUL 結尾的字串或 NULL。
#[no_mangle]
pub unsafe extern "C" fn zy_engine_open(data_path: *const c_char, memory_path: *const c_char) -> *mut ZYEngine {
    guard(ptr::null_mut(), || {
        let Some(data) = path(data_path) else { return ptr::null_mut() };
        match Engine::open(&data, path(memory_path)) {
            Ok(engine) => Box::into_raw(Box::new(ZYEngine(Arc::new(engine)))),
            Err(_) => ptr::null_mut(),
        }
    })
}

/// # Safety
/// `engine` 必須來自 `zy_engine_open`。
#[no_mangle]
pub unsafe extern "C" fn zy_engine_clear_memory(engine: *mut ZYEngine) {
    guard((), || (*engine).0.memory().clear())
}

/// # Safety
/// `engine` 必須來自 `zy_engine_open`。
#[no_mangle]
pub unsafe extern "C" fn zy_engine_reset_english_only(engine: *mut ZYEngine) {
    guard((), || (*engine).0.reset_english_only())
}

/// # Safety
/// `engine` 必須來自 `zy_engine_open`。
#[no_mangle]
pub unsafe extern "C" fn zy_engine_cancel_shift(engine: *mut ZYEngine) {
    guard((), || (*engine).0.cancel_shift())
}

/// # Safety
/// `engine` 必須來自 `zy_engine_open`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_new(engine: *mut ZYEngine) -> *mut ZYSession {
    guard(ptr::null_mut(), || {
        let mut session = Box::new(ZYSession {
            session: Session::new((*engine).0.clone()),
            update: std::mem::zeroed(),
            strings: vec![],
            candidates: vec![],
        });
        session.publish(Update::default());
        Box::into_raw(session)
    })
}

/// # Safety
/// `session` 必須來自 `zy_session_new`，之後不能再用。
#[no_mangle]
pub unsafe extern "C" fn zy_session_free(session: *mut ZYSession) {
    if !session.is_null() {
        drop(Box::from_raw(session));
    }
}

/// # Safety
/// `session` 必須來自 `zy_session_new`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_set_options(session: *mut ZYSession, suggestions: bool, shift_toggles_english: bool) {
    guard((), || (*session).session.set_options(Options { suggestions, shift_toggles_english }))
}

/// # Safety
/// `session` 必須來自 `zy_session_new`；`app` 必須是 NUL 結尾的字串或 NULL。
#[no_mangle]
pub unsafe extern "C" fn zy_session_activate(session: *mut ZYSession, app: *const c_char) -> *const ZYUpdate {
    let session = &mut *session;
    let app = if app.is_null() { EMPTY } else { CStr::from_ptr(app) }.to_string_lossy();
    let update = guard(None, || session.session.activate(&app));
    session.publish_some(update)
}

/// # Safety
/// `session` 必須來自 `zy_session_new`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_pick(session: *mut ZYSession, index: u32) -> *const ZYUpdate {
    let session = &mut *session;
    let update = guard(None, || session.session.pick_candidate(index as usize));
    session.publish_some(update)
}

/// # Safety
/// `session` 必須來自 `zy_session_new`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_page(session: *mut ZYSession, delta: i32) -> *const ZYUpdate {
    let session = &mut *session;
    let update = guard(None, || session.session.page_candidates(delta as isize));
    session.publish_some(update)
}

/// # Safety
/// `session` 必須來自 `zy_session_new`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_key(session: *mut ZYSession, code: u32, ch: u32, flags: u32) -> *const ZYUpdate {
    let session = &mut *session;
    let code = match code {
        0 => char::from_u32(ch).map_or(KeyCode::Other, KeyCode::Char),
        1 => KeyCode::Enter,
        2 => KeyCode::Tab,
        3 => KeyCode::Backspace,
        4 => KeyCode::Delete,
        5 => KeyCode::Escape,
        6 => KeyCode::Left,
        7 => KeyCode::Right,
        8 => KeyCode::Up,
        9 => KeyCode::Down,
        10 => KeyCode::Home,
        11 => KeyCode::End,
        12 => KeyCode::PageUp,
        13 => KeyCode::PageDown,
        _ => KeyCode::Other,
    };
    let event = KeyEvent { code, shift: flags & 1 != 0, modifier: flags & 2 != 0, caps_lock: flags & 4 != 0, keypad: flags & 8 != 0 };
    let update = guard(Update::default(), || session.session.handle_key(&event));
    session.publish(update)
}

/// # Safety
/// `session` 必須來自 `zy_session_new`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_shift_down(session: *mut ZYSession, time: f64) {
    guard((), || (*session).session.shift_down(time))
}

/// # Safety
/// `session` 必須來自 `zy_session_new`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_shift_up(session: *mut ZYSession, time: f64) -> *const ZYUpdate {
    let session = &mut *session;
    let update = guard(None, || session.session.shift_up(time));
    session.publish_some(update)
}

/// # Safety
/// `session` 必須來自 `zy_session_new`。
#[no_mangle]
pub unsafe extern "C" fn zy_session_commit(session: *mut ZYSession) -> *const ZYUpdate {
    let session = &mut *session;
    let update = guard(Update::default(), || session.session.commit());
    session.publish(update)
}
