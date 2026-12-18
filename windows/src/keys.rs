//! Windows 虛擬鍵碼 → 核心的按鍵事件。
//!
//! 大千注音是照鍵位排的，所以字元直接用美式鍵盤的鍵位換算，不受目前鍵盤配置影響。

use windows::Win32::UI::Input::KeyboardAndMouse::*;
use zhuying_core::{KeyCode, KeyEvent};

/// 修飾鍵本身（單獨按下或放開時不交給核心）。
pub fn is_modifier(vk: u16) -> bool {
    matches!(
        VIRTUAL_KEY(vk),
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU | VK_LWIN
            | VK_RWIN | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL
    )
}

pub fn is_shift(vk: u16) -> bool {
    matches!(VIRTUAL_KEY(vk), VK_SHIFT | VK_LSHIFT | VK_RSHIFT)
}

fn down(vk: VIRTUAL_KEY) -> bool {
    (unsafe { GetKeyState(vk.0 as i32) }) < 0
}

/// Control 或 Alt 按著（Shift 單獨按下時，用來判斷是不是組合鍵）。
pub fn modifier_down() -> bool {
    down(VK_CONTROL) || down(VK_MENU) || down(VK_LWIN) || down(VK_RWIN)
}

/// 美式鍵盤上這個鍵打出的字元。
fn us_char(vk: VIRTUAL_KEY, shift: bool) -> Option<char> {
    let pick = |plain: char, shifted: char| Some(if shift { shifted } else { plain });
    match vk.0 {
        0x41..=0x5A => {
            let c = char::from(vk.0 as u8);
            Some(if shift { c } else { c.to_ascii_lowercase() })
        }
        0x30..=0x39 => {
            let digit = (vk.0 - 0x30) as usize;
            pick(char::from(vk.0 as u8), ")!@#$%^&*(".chars().nth(digit)?)
        }
        _ => match vk {
            VK_SPACE => Some(' '),
            VK_OEM_1 => pick(';', ':'),
            VK_OEM_PLUS => pick('=', '+'),
            VK_OEM_COMMA => pick(',', '<'),
            VK_OEM_MINUS => pick('-', '_'),
            VK_OEM_PERIOD => pick('.', '>'),
            VK_OEM_2 => pick('/', '?'),
            VK_OEM_3 => pick('`', '~'),
            VK_OEM_4 => pick('[', '{'),
            VK_OEM_5 => pick('\\', '|'),
            VK_OEM_6 => pick(']', '}'),
            VK_OEM_7 => pick('\'', '"'),
            _ => None,
        },
    }
}

/// 數字鍵盤上會輸出字元的鍵。
fn keypad_char(vk: VIRTUAL_KEY) -> Option<char> {
    match vk {
        _ if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&vk.0) => char::from_digit((vk.0 - VK_NUMPAD0.0) as u32, 10),
        VK_MULTIPLY => Some('*'),
        VK_ADD => Some('+'),
        VK_SUBTRACT => Some('-'),
        VK_DECIMAL => Some('.'),
        VK_DIVIDE => Some('/'),
        _ => None,
    }
}

pub fn event(vk: u16) -> KeyEvent {
    let vk = VIRTUAL_KEY(vk);
    let shift = down(VK_SHIFT);
    let mut keypad = false;
    let code = match vk {
        VK_RETURN => KeyCode::Enter,
        VK_TAB => KeyCode::Tab,
        VK_BACK => KeyCode::Backspace,
        VK_DELETE => KeyCode::Delete,
        VK_ESCAPE => KeyCode::Escape,
        VK_LEFT => KeyCode::Left,
        VK_RIGHT => KeyCode::Right,
        VK_UP => KeyCode::Up,
        VK_DOWN => KeyCode::Down,
        VK_HOME => KeyCode::Home,
        VK_END => KeyCode::End,
        VK_PRIOR => KeyCode::PageUp,
        VK_NEXT => KeyCode::PageDown,
        _ => {
            if let Some(c) = keypad_char(vk) {
                keypad = true;
                KeyCode::Char(c)
            } else {
                us_char(vk, shift).map_or(KeyCode::Other, KeyCode::Char)
            }
        }
    };
    KeyEvent {
        code,
        shift,
        // AltGr 也會帶 Control＋Alt：一律當成快捷鍵交給 app
        modifier: down(VK_CONTROL) || down(VK_MENU),
        caps_lock: (unsafe { GetKeyState(VK_CAPITAL.0 as i32) }) & 1 != 0,
        keypad,
    }
}
