//! 工作列上的輸入模式按鈕：顯示「中／英」，左鍵切換英數模式，右鍵開輸入法選單。

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{implement, ComObject, Interface, Ref, Result, BSTR, GUID, IUnknown};
use windows::Win32::Foundation::{E_INVALIDARG, HWND, POINT, RECT};
use windows::Win32::System::Ole::{CONNECT_E_ADVISELIMIT, CONNECT_E_CANNOTCONNECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::service::TextService;
use crate::{engine, settings, wide, wide_z, Sta, CLSID, NAME};

const MENU_SUGGESTIONS: u32 = 1;
const MENU_SHIFT_ENGLISH: u32 = 2;
const MENU_CLEAR_MEMORY: u32 = 3;
const MENU_ABOUT: u32 = 4;
const SINK_COOKIE: u32 = 1;

#[implement(ITfLangBarItemButton, ITfSource)]
pub struct ModeButton {
    service: Sta<ComObject<TextService>>,
    sink: Sta<RefCell<Option<ITfLangBarItemSink>>>,
    english: AtomicBool,
}

impl ModeButton {
    pub fn new(service: ComObject<TextService>) -> ModeButton {
        let english = engine().is_some_and(|e| e.english_only(""));
        ModeButton { service: Sta(service), sink: Sta(RefCell::new(None)), english: AtomicBool::new(english) }
    }

    /// 英數模式切換後更新按鈕。
    pub fn set_english(&self, english: bool) {
        if self.english.swap(english, Ordering::Relaxed) == english {
            return;
        }
        let sink = self.sink.borrow().clone();
        if let Some(sink) = sink {
            unsafe {
                let _ = sink.OnUpdate(TF_LBI_ICON | TF_LBI_TEXT | TF_LBI_TOOLTIP);
            }
        }
    }

    fn label(&self) -> &'static str {
        if self.english.load(Ordering::Relaxed) {
            "英"
        } else {
            "中"
        }
    }

    fn menu_items() -> Vec<(u32, String, u32)> {
        let options = settings::options();
        let check = |on: bool| if on { TF_LBMENUF_CHECKED } else { 0 };
        vec![
            (MENU_SUGGESTIONS, "推薦詞".to_string(), check(options.suggestions)),
            (MENU_SHIFT_ENGLISH, "短按 Shift 切換英數".to_string(), check(options.shift_toggles_english)),
            (MENU_CLEAR_MEMORY, "清除學習記錄…".to_string(), 0),
            (0, String::new(), TF_LBMENUF_SEPARATOR),
            (MENU_ABOUT, format!("{NAME} {}", env!("CARGO_PKG_VERSION")), TF_LBMENUF_GRAYED),
        ]
    }

    fn select(&self, id: u32) {
        match id {
            MENU_SUGGESTIONS => self.service.toggle_suggestions(),
            MENU_SHIFT_ENGLISH => self.service.toggle_shift_english(),
            MENU_CLEAR_MEMORY => self.service.clear_memory(),
            _ => {}
        }
    }

    /// 右鍵：自己彈出選單（工作列上的輸入模式按鈕不會呼叫 InitMenu）。
    fn popup_menu(&self, point: POINT) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            for (id, title, flags) in Self::menu_items() {
                if flags & TF_LBMENUF_SEPARATOR != 0 {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                    continue;
                }
                let mut menu_flags = MF_STRING;
                if flags & TF_LBMENUF_CHECKED != 0 {
                    menu_flags |= MF_CHECKED;
                }
                if flags & TF_LBMENUF_GRAYED != 0 {
                    menu_flags |= MF_GRAYED;
                }
                let title = wide_z(&title);
                let _ = AppendMenuW(menu, menu_flags, id as usize, windows::core::PCWSTR(title.as_ptr()));
            }
            // 選單需要一個這個執行緒的視窗當擁有者
            let owner = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                windows::core::w!("STATIC"),
                windows::core::w!(""),
                WS_POPUP,
                point.x,
                point.y,
                0,
                0,
                None,
                None,
                Some(crate::module()),
                None,
            )
            .unwrap_or(HWND::default());
            let _ = SetForegroundWindow(owner);
            let chosen = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0, point.x, point.y, owner, None);
            let _ = DestroyMenu(menu);
            if !owner.is_invalid() {
                let _ = DestroyWindow(owner);
            }
            if chosen.0 > 0 {
                self.select(chosen.0 as u32);
            }
        }
    }
}

/// 把一個字畫成工作列用的圖示：只用透明度，顏色由系統照工作列深淺色決定（TEXTCOLORICON）。
fn text_icon(text: &str) -> Result<HICON> {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON).max(16);
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        ReleaseDC(None, screen);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let old = SelectObject(dc, color.into());
        let font = CreateFontW(
            -(size * 15 / 16),
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            windows::core::w!("Microsoft JhengHei UI"),
        );
        let old_font = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
        let mut rect = RECT { left: 0, top: 0, right: size, bottom: size };
        DrawTextW(dc, &mut wide(text), &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old_font);
        let _ = DeleteObject(font.into());
        SelectObject(dc, old);
        let _ = DeleteDC(dc);

        // 白字的亮度當透明度，顏色一律黑色
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        for pixel in pixels.iter_mut() {
            let alpha = *pixel & 0xFF;
            *pixel = alpha << 24;
        }
        let mask = CreateBitmap(size, size, 1, 1, None);
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(color.into());
        icon
    }
}

impl ITfLangBarItem_Impl for ModeButton_Impl {
    fn GetInfo(&self, info: *mut TF_LANGBARITEMINFO) -> Result<()> {
        if info.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut description = [0u16; 32];
        for (slot, unit) in description.iter_mut().zip(wide(NAME)) {
            *slot = unit;
        }
        unsafe {
            *info = TF_LANGBARITEMINFO {
                clsidService: CLSID,
                guidItem: GUID_LBI_INPUTMODE,
                dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY | TF_LBI_STYLE_TEXTCOLORICON,
                ulSort: 0,
                szDescription: description,
            };
        }
        Ok(())
    }

    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }

    fn Show(&self, _show: windows_core::BOOL) -> Result<()> {
        Ok(())
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        let mode = if self.english.load(Ordering::Relaxed) { "英數模式" } else { "中英自動判斷" };
        Ok(BSTR::from(format!("{NAME}：{mode}（左鍵切換，右鍵選單）")))
    }
}

impl ITfLangBarItemButton_Impl for ModeButton_Impl {
    fn OnClick(&self, click: TfLBIClick, point: &POINT, _area: *const RECT) -> Result<()> {
        if click == TF_LBI_CLK_RIGHT {
            self.popup_menu(*point);
        } else {
            self.service.toggle_english();
        }
        Ok(())
    }

    fn InitMenu(&self, menu: Ref<ITfMenu>) -> Result<()> {
        let menu = menu.ok()?;
        for (id, title, flags) in ModeButton::menu_items() {
            unsafe {
                menu.AddMenuItem(id, flags, HBITMAP::default(), HBITMAP::default(), &wide(&title), std::ptr::null_mut())?;
            }
        }
        Ok(())
    }

    fn OnMenuSelect(&self, id: u32) -> Result<()> {
        self.select(id);
        Ok(())
    }

    fn GetIcon(&self) -> Result<HICON> {
        text_icon(self.label())
    }

    fn GetText(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.label()))
    }
}

impl ITfSource_Impl for ModeButton_Impl {
    fn AdviseSink(&self, iid: *const GUID, sink: Ref<IUnknown>) -> Result<u32> {
        if iid.is_null() || unsafe { *iid } != ITfLangBarItemSink::IID {
            return Err(CONNECT_E_CANNOTCONNECT.into());
        }
        if self.sink.borrow().is_some() {
            return Err(CONNECT_E_ADVISELIMIT.into());
        }
        let sink: ITfLangBarItemSink = sink.ok()?.cast()?;
        *self.sink.borrow_mut() = Some(sink);
        Ok(SINK_COOKIE)
    }

    fn UnadviseSink(&self, cookie: u32) -> Result<()> {
        if cookie == SINK_COOKIE {
            *self.sink.borrow_mut() = None;
        }
        Ok(())
    }
}
