//! 候選窗、推薦氣泡與切換模式的提示：不搶焦點的小視窗，建立在 app 的 UI 執行緒上。

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Once;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL, DWM_WINDOW_CORNER_PREFERENCE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{module, wide};

const CLASS: PCWSTR = w!("ZhuYingPopup");
const BADGE_TIMER: usize = 1;
const BADGE_MS: u32 = 700;

#[derive(Clone)]
enum Content {
    Candidates { items: Vec<String>, selected: usize, page: Option<String> },
    Bubble(String),
    Badge(String),
}

thread_local! {
    /// 每個視窗目前要畫的內容。
    static CONTENTS: RefCell<HashMap<isize, Content>> = RefCell::new(HashMap::new());
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DROPSHADOW | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: module(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&class);
    });
}

/// 一個不搶焦點、永遠在最上層的小視窗。
struct Popup {
    hwnd: HWND,
}

impl Popup {
    fn new() -> Option<Popup> {
        register_class();
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module()),
                None,
            )
        }
        .ok()?;
        unsafe {
            let corner = DWMWCP_ROUNDSMALL;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
        }
        Some(Popup { hwnd })
    }

    fn scale(&self) -> f32 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 {
            1.0
        } else {
            dpi as f32 / 96.0
        }
    }

    fn show(&self, content: Content, x: i32, y: i32, anchor: &RECT) {
        let size = measure(self.hwnd, &content, self.scale());
        CONTENTS.with(|c| c.borrow_mut().insert(self.hwnd.0 as isize, content));
        let (x, y) = fit(x, y, size, anchor);
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, size.cx, size.cy, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// 把視窗放進螢幕的可用範圍；下面放不下就改放到 `anchor` 上方。
fn fit(x: i32, y: i32, size: SIZE, anchor: &RECT) -> (i32, i32) {
    let monitor = unsafe { MonitorFromRect(anchor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return (x, y);
    }
    let work = info.rcWork;
    let mut y = y;
    if y + size.cy > work.bottom {
        y = anchor.top - size.cy - 2;
    }
    let x = x.min(work.right - size.cx).max(work.left);
    (x, y.max(work.top))
}

// MARK: 版面

struct Metrics {
    inset: i32,
    row: i32,
    number: i32,
    footer: i32,
    pad_x: i32,
    pad_y: i32,
}

impl Metrics {
    fn new(scale: f32) -> Metrics {
        let s = |v: f32| (v * scale).round() as i32;
        Metrics { inset: s(4.0), row: s(28.0), number: s(22.0), footer: s(18.0), pad_x: s(8.0), pad_y: s(3.0) }
    }
}

fn font(px: f32, scale: f32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -((px * scale).round() as i32),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Microsoft JhengHei UI"),
        )
    }
}

struct Fonts {
    text: HFONT,
    small: HFONT,
    badge: HFONT,
}

impl Fonts {
    fn new(scale: f32) -> Fonts {
        Fonts { text: font(18.0, scale, 400), small: font(12.0, scale, 400), badge: font(18.0, scale, 700) }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.text.into());
            let _ = DeleteObject(self.small.into());
            let _ = DeleteObject(self.badge.into());
        }
    }
}

fn text_size(dc: HDC, font: HFONT, text: &str) -> SIZE {
    let mut size = SIZE::default();
    unsafe {
        let old = SelectObject(dc, font.into());
        let _ = GetTextExtentPoint32W(dc, &wide(text), &mut size);
        SelectObject(dc, old);
    }
    size
}

fn measure(hwnd: HWND, content: &Content, scale: f32) -> SIZE {
    let m = Metrics::new(scale);
    let fonts = Fonts::new(scale);
    let dc = unsafe { GetDC(Some(hwnd)) };
    let size = match content {
        Content::Candidates { items, page, .. } => {
            let width = items.iter().map(|item| text_size(dc, fonts.text, item).cx).max().unwrap_or(0);
            let width = (m.inset * 2 + m.number + width + m.pad_x * 2).max((90.0 * scale) as i32);
            let footer = if page.is_some() { m.footer } else { 0 };
            SIZE { cx: width, cy: m.inset * 2 + m.row * items.len() as i32 + footer }
        }
        Content::Bubble(text) => {
            let size = text_size(dc, fonts.small, text);
            SIZE { cx: size.cx + m.pad_x * 2, cy: size.cy + m.pad_y * 2 }
        }
        Content::Badge(text) => {
            let size = text_size(dc, fonts.badge, text);
            let side = size.cx.max(size.cy) + m.pad_x * 2;
            SIZE { cx: side, cy: side }
        }
    };
    unsafe { ReleaseDC(Some(hwnd), dc) };
    size
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

fn fill(dc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(dc, rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

fn draw_text(dc: HDC, font: HFONT, color: COLORREF, text: &str, rect: &mut RECT, format: DRAW_TEXT_FORMAT) {
    unsafe {
        let old = SelectObject(dc, font.into());
        SetTextColor(dc, color);
        DrawTextW(dc, &mut wide(text), rect, format | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

fn paint(hwnd: HWND) {
    let Some(content) = CONTENTS.with(|c| c.borrow().get(&(hwnd.0 as isize)).cloned()) else { return };
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let m = Metrics::new(scale);
    let fonts = Fonts::new(scale);
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(hwnd, &mut ps);
        let mut bounds = RECT::default();
        let _ = GetClientRect(hwnd, &mut bounds);
        // 先畫在記憶體裡再一次貼上，避免閃爍
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, bounds.right, bounds.bottom);
        let old_bitmap = SelectObject(dc, bitmap.into());
        SetBkMode(dc, TRANSPARENT);

        match &content {
            Content::Candidates { items, selected, page } => {
                fill(dc, &bounds, rgb(255, 255, 255));
                for (i, item) in items.iter().enumerate() {
                    let top = m.inset + m.row * i as i32;
                    let row = RECT { left: m.inset, top, right: bounds.right - m.inset, bottom: top + m.row };
                    let is_selected = i == *selected;
                    if is_selected {
                        fill(dc, &row, COLORREF(GetSysColor(COLOR_HIGHLIGHT)));
                    }
                    let (number_color, text_color) = if is_selected {
                        (COLORREF(GetSysColor(COLOR_HIGHLIGHTTEXT)), COLORREF(GetSysColor(COLOR_HIGHLIGHTTEXT)))
                    } else {
                        (rgb(150, 150, 150), rgb(20, 20, 20))
                    };
                    let mut number = RECT { left: row.left, right: row.left + m.number, ..row };
                    draw_text(dc, fonts.small, number_color, &(i + 1).to_string(), &mut number, DT_CENTER);
                    let mut text = RECT { left: row.left + m.number + m.pad_x / 2, ..row };
                    draw_text(dc, fonts.text, text_color, item, &mut text, DT_LEFT);
                }
                if let Some(page) = page {
                    let top = m.inset + m.row * items.len() as i32;
                    let mut footer = RECT { left: m.inset, top, right: bounds.right - m.inset - m.pad_x, bottom: top + m.footer };
                    draw_text(dc, fonts.small, rgb(150, 150, 150), page, &mut footer, DT_RIGHT);
                }
                border(dc, &bounds, rgb(200, 200, 200));
            }
            Content::Bubble(text) => {
                fill(dc, &bounds, rgb(248, 248, 248));
                let mut area = bounds;
                draw_text(dc, fonts.small, rgb(110, 110, 110), text, &mut area, DT_CENTER);
                border(dc, &bounds, rgb(210, 210, 210));
            }
            Content::Badge(text) => {
                fill(dc, &bounds, rgb(45, 45, 45));
                let mut area = bounds;
                draw_text(dc, fonts.badge, rgb(255, 255, 255), text, &mut area, DT_CENTER);
            }
        }

        let _ = BitBlt(screen, 0, 0, bounds.right, bounds.bottom, Some(dc), 0, 0, SRCCOPY);
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn border(dc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        FrameRect(dc, rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER if wparam.0 == BADGE_TIMER => {
            let _ = KillTimer(Some(hwnd), BADGE_TIMER);
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            CONTENTS.with(|c| c.borrow_mut().remove(&(hwnd.0 as isize)));
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

// MARK: 對外

/// 一個輸入對象的所有浮動視窗。
pub struct Ui {
    candidates: Option<Popup>,
    bubble: Option<Popup>,
    badge: Option<Popup>,
}

/// 組字區在螢幕上的位置。
#[derive(Clone, Copy, Default)]
pub struct Anchor {
    /// 組字區（沒有組字區時是游標）的範圍。
    pub line: RECT,
    /// 游標。
    pub caret: RECT,
}

impl Anchor {
    /// app 沒回報位置時，用系統游標或滑鼠的位置。
    pub fn or_fallback(self) -> Anchor {
        if self.line.bottom > self.line.top || self.line.right > self.line.left {
            return self;
        }
        let rect;
        unsafe {
            let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            if GetGUIThreadInfo(0, &mut info).is_ok() && !info.hwndCaret.is_invalid() {
                let caret = info.rcCaret;
                let mut origin = POINT { x: caret.left, y: caret.top };
                let _ = ClientToScreen(info.hwndCaret, &mut origin);
                rect = RECT { left: origin.x, top: origin.y, right: origin.x + (caret.right - caret.left), bottom: origin.y + (caret.bottom - caret.top) };
            } else {
                let mut point = POINT::default();
                let _ = GetCursorPos(&mut point);
                rect = RECT { left: point.x, top: point.y, right: point.x, bottom: point.y + 16 };
            }
        }
        Anchor { line: rect, caret: rect }
    }
}

impl Ui {
    pub fn new() -> Ui {
        Ui { candidates: Popup::new(), bubble: Popup::new(), badge: Popup::new() }
    }

    pub fn show_candidates(&self, items: Vec<String>, selected: usize, page: Option<String>, anchor: Anchor) {
        let Some(popup) = &self.candidates else { return };
        let inset = (4.0 * popup.scale()) as i32;
        let line = anchor.line;
        popup.show(Content::Candidates { items, selected, page }, line.left - inset, line.bottom + 2, &line);
    }

    pub fn hide_candidates(&self) {
        if let Some(popup) = &self.candidates {
            popup.hide();
        }
    }

    pub fn show_bubble(&self, text: String, anchor: Anchor) {
        let Some(popup) = &self.bubble else { return };
        popup.show(Content::Bubble(text), anchor.caret.left, anchor.line.bottom + 2, &anchor.line);
    }

    pub fn hide_bubble(&self) {
        if let Some(popup) = &self.bubble {
            popup.hide();
        }
    }

    pub fn show_badge(&self, text: &str, anchor: Anchor) {
        let Some(popup) = &self.badge else { return };
        let caret = anchor.caret;
        popup.show(Content::Badge(text.to_string()), caret.left, caret.bottom + 4, &caret);
        unsafe {
            SetTimer(Some(popup.hwnd), BADGE_TIMER, BADGE_MS, None);
        }
    }

    pub fn hide_all(&self) {
        for popup in [&self.candidates, &self.bubble, &self.badge].into_iter().flatten() {
            popup.hide();
        }
    }
}
