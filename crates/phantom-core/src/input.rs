//! Simulación de teclado a nivel de sistema operativo mediante `SendInput`
//! con scan codes y protección de ventana en primer plano.

use std::collections::HashSet;
use std::mem::size_of;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC, VIRTUAL_KEY,
    VK_0, VK_1, VK_2, VK_3, VK_4, VK_5, VK_6, VK_7, VK_8, VK_9, VK_A, VK_B, VK_BACK, VK_C,
    VK_CAPITAL, VK_D, VK_DELETE, VK_DOWN, VK_E, VK_END, VK_ESCAPE, VK_F, VK_F1, VK_F10, VK_F11,
    VK_F12, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_G, VK_H, VK_HOME, VK_I,
    VK_INSERT, VK_J, VK_K, VK_L, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_M, VK_N, VK_NEXT,
    VK_NUMPAD0, VK_NUMPAD1, VK_NUMPAD2, VK_NUMPAD3, VK_NUMPAD4, VK_NUMPAD5, VK_NUMPAD6,
    VK_NUMPAD7, VK_NUMPAD8, VK_NUMPAD9, VK_O, VK_P, VK_PRIOR, VK_Q, VK_R, VK_RETURN, VK_RIGHT,
    VK_RSHIFT, VK_S, VK_SPACE, VK_T, VK_TAB, VK_U, VK_UP, VK_V, VK_W, VK_X, VK_Y, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

static PRESSED_KEYS: Mutex<Option<HashSet<u16>>> = Mutex::new(None);

fn track_key_down(vk: u16) {
    let mut guard = PRESSED_KEYS.lock().unwrap();
    guard.get_or_insert_with(HashSet::new).insert(vk);
}

fn track_key_up(vk: u16) {
    let mut guard = PRESSED_KEYS.lock().unwrap();
    if let Some(set) = guard.as_mut() {
        set.remove(&vk);
    }
}

/// Convierte nombres de tecla tipo `"Q"`, `"SPACE"`, `"F4"`, `"ESC"`, `"SHIFT"` a `VIRTUAL_KEY`.
pub fn parse_virtual_key(key_name: &str) -> Option<VIRTUAL_KEY> {
    match key_name.trim().to_uppercase().as_str() {
        "0" => Some(VK_0),
        "1" => Some(VK_1),
        "2" => Some(VK_2),
        "3" => Some(VK_3),
        "4" => Some(VK_4),
        "5" => Some(VK_5),
        "6" => Some(VK_6),
        "7" => Some(VK_7),
        "8" => Some(VK_8),
        "9" => Some(VK_9),
        "NUM0" | "NUMPAD0" => Some(VK_NUMPAD0),
        "NUM1" | "NUMPAD1" => Some(VK_NUMPAD1),
        "NUM2" | "NUMPAD2" => Some(VK_NUMPAD2),
        "NUM3" | "NUMPAD3" => Some(VK_NUMPAD3),
        "NUM4" | "NUMPAD4" => Some(VK_NUMPAD4),
        "NUM5" | "NUMPAD5" => Some(VK_NUMPAD5),
        "NUM6" | "NUMPAD6" => Some(VK_NUMPAD6),
        "NUM7" | "NUMPAD7" => Some(VK_NUMPAD7),
        "NUM8" | "NUMPAD8" => Some(VK_NUMPAD8),
        "NUM9" | "NUMPAD9" => Some(VK_NUMPAD9),
        "A" => Some(VK_A),
        "B" => Some(VK_B),
        "C" => Some(VK_C),
        "D" => Some(VK_D),
        "E" => Some(VK_E),
        "F" => Some(VK_F),
        "G" => Some(VK_G),
        "H" => Some(VK_H),
        "I" => Some(VK_I),
        "J" => Some(VK_J),
        "K" => Some(VK_K),
        "L" => Some(VK_L),
        "M" => Some(VK_M),
        "N" => Some(VK_N),
        "O" => Some(VK_O),
        "P" => Some(VK_P),
        "Q" => Some(VK_Q),
        "R" => Some(VK_R),
        "S" => Some(VK_S),
        "T" => Some(VK_T),
        "U" => Some(VK_U),
        "V" => Some(VK_V),
        "W" => Some(VK_W),
        "X" => Some(VK_X),
        "Y" => Some(VK_Y),
        "Z" => Some(VK_Z),
        "SPACE" | " " => Some(VK_SPACE),
        "ENTER" | "RETURN" => Some(VK_RETURN),
        "TAB" => Some(VK_TAB),
        "ESC" | "ESCAPE" => Some(VK_ESCAPE),
        "BACKSPACE" | "BACK" => Some(VK_BACK),
        "CAPS" | "CAPSLOCK" => Some(VK_CAPITAL),
        "CTRL" | "LCTRL" => Some(VK_LCONTROL),
        "SHIFT" | "LSHIFT" => Some(VK_LSHIFT),
        "RSHIFT" => Some(VK_RSHIFT),
        "ALT" | "LALT" => Some(VK_LMENU),
        "INSERT" | "INS" => Some(VK_INSERT),
        "DELETE" | "DEL" => Some(VK_DELETE),
        "HOME" => Some(VK_HOME),
        "END" => Some(VK_END),
        "PGUP" | "PAGEUP" => Some(VK_PRIOR),
        "PGDN" | "PAGEDOWN" => Some(VK_NEXT),
        "UP" => Some(VK_UP),
        "DOWN" => Some(VK_DOWN),
        "LEFT" => Some(VK_LEFT),
        "RIGHT" => Some(VK_RIGHT),
        "F1" => Some(VK_F1),
        "F2" => Some(VK_F2),
        "F3" => Some(VK_F3),
        "F4" => Some(VK_F4),
        "F5" => Some(VK_F5),
        "F6" => Some(VK_F6),
        "F7" => Some(VK_F7),
        "F8" => Some(VK_F8),
        "F9" => Some(VK_F9),
        "F10" => Some(VK_F10),
        "F11" => Some(VK_F11),
        "F12" => Some(VK_F12),
        _ => None,
    }
}

fn is_extended_key(vk: VIRTUAL_KEY) -> bool {
    matches!(
        vk,
        VK_INSERT | VK_DELETE | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT
    )
}

fn dispatch_key_event(vk: VIRTUAL_KEY, key_up: bool) -> bool {
    let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
    let mut flags = KEYEVENTF_SCANCODE;
    if is_extended_key(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if key_up {
        flags |= KEYEVENTF_KEYUP;
    }

    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: KEYBD_EVENT_FLAGS(flags.0),
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };

    let sent = unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    sent == 1
}

/// Guard RAII que garantiza la liberación de la tecla al salir del ámbito.
struct KeyReleaseGuard(VIRTUAL_KEY);

impl Drop for KeyReleaseGuard {
    fn drop(&mut self) {
        let _ = dispatch_key_event(self.0, true);
        track_key_up(self.0 .0);
    }
}

/// Libera de emergencia todas las teclas registradas como presionadas.
pub fn release_all_keys() {
    let vks: Vec<u16> = {
        let mut guard = PRESSED_KEYS.lock().unwrap();
        match guard.as_mut() {
            Some(set) => set.drain().collect(),
            None => Vec::new(),
        }
    };
    for vk in vks {
        let _ = dispatch_key_event(VIRTUAL_KEY(vk), true);
    }
}

/// Envía una pulsación de tecla real vía `SendInput` solo si `target_hwnd` está en primer plano.
pub fn send_key_to_window(target_hwnd: isize, key_str: &str) -> bool {
    let Some(vk) = parse_virtual_key(key_str) else {
        return false;
    };

    if target_hwnd != 0 {
        let fg = unsafe { GetForegroundWindow() };
        if fg.0 as isize != target_hwnd {
            return false;
        }
    }

    if !dispatch_key_event(vk, false) {
        return false;
    }
    track_key_down(vk.0);
    let _guard = KeyReleaseGuard(vk);

    thread::sleep(Duration::from_millis(30));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_expected_keys() {
        assert_eq!(parse_virtual_key("q"), Some(VK_Q));
        assert_eq!(parse_virtual_key("SPACE"), Some(VK_SPACE));
        assert_eq!(parse_virtual_key("f4"), Some(VK_F4));
        assert_eq!(parse_virtual_key("1"), Some(VK_1));
        assert_eq!(parse_virtual_key("esc"), Some(VK_ESCAPE));
        assert_eq!(parse_virtual_key("shift"), Some(VK_LSHIFT));
        assert_eq!(parse_virtual_key("unknown_key"), None);
    }
}
