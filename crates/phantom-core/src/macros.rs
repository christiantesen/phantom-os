//! Motor de macros: Auto-Potas (Spammer por hook global) y Combo Rotativo (L-CTRL).

use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LCONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    HHOOK, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

use crate::config::ComboStep;
use crate::input::{parse_virtual_key, release_all_keys, send_key_to_window};
use crate::winapi::{get_hwnd_by_pid, is_window_valid};
use crate::zoom::{LogEvent, LogLevel};

static GLOBAL_HOOK_STATE: Mutex<Option<Arc<MacroSharedState>>> = Mutex::new(None);

struct MacroSharedState {
    pid: u32,
    hwnd: Mutex<isize>,
    log_tx: Option<Sender<LogEvent>>,

    // Spammer
    spammer_active: AtomicBool,
    spammer_keys: Mutex<Vec<String>>,
    spammer_delay_ms: AtomicU32,
    spammer_hotkey_vk: AtomicU16,
    spammer_signal: (Mutex<bool>, Condvar),
    last_toggle_ms: Mutex<Option<Instant>>,

    // Combo
    combo_active: AtomicBool,
    combo_sequence: Mutex<Vec<ComboStep>>,
    combo_cancel_key: Mutex<String>,
    combo_signal: (Mutex<bool>, Condvar),
}

impl MacroSharedState {
    fn log(&self, msg: impl Into<String>, level: LogLevel) {
        if let Some(tx) = &self.log_tx {
            let _ = tx.try_send(LogEvent {
                message: msg.into(),
                level,
            });
        }
    }

    fn refresh_hwnd(&self) -> isize {
        let mut guard = self.hwnd.lock().unwrap();
        if *guard == 0 || !is_window_valid(*guard) {
            *guard = get_hwnd_by_pid(self.pid).unwrap_or(0);
        }
        *guard
    }

    fn toggle_spammer(&self) {
        {
            let mut last = self.last_toggle_ms.lock().unwrap();
            let now = Instant::now();
            if let Some(prev) = *last {
                if now.duration_since(prev) < Duration::from_millis(300) {
                    return;
                }
            }
            *last = Some(now);
        }

        let was_active = self.spammer_active.load(Ordering::Acquire);
        if was_active {
            self.spammer_active.store(false, Ordering::Release);
            let (lock, cvar) = &self.spammer_signal;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
            release_all_keys();
            self.log("Auto-Potas desactivado.", LogLevel::Info);
        } else {
            if self.spammer_keys.lock().unwrap().is_empty() {
                return;
            }
            self.spammer_active.store(true, Ordering::Release);
            let (lock, cvar) = &self.spammer_signal;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
            self.log("Auto-Potas ACTIVADO.", LogLevel::Info);
        }
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN) {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if let Ok(guard) = GLOBAL_HOOK_STATE.try_lock() {
            if let Some(state) = guard.as_ref() {
                let target_vk = state.spammer_hotkey_vk.load(Ordering::Relaxed);
                if kb.vkCode as u16 == target_vk {
                    let cloned = Arc::clone(state);
                    thread::spawn(move || cloned.toggle_spammer());
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

pub struct MacroEngine {
    state: Arc<MacroSharedState>,
    shutdown: Arc<AtomicBool>,
    hook_thread_id: Arc<AtomicU32>,
    hook_thread: Option<JoinHandle<()>>,
    spammer_thread: Option<JoinHandle<()>>,
    combo_thread: Option<JoinHandle<()>>,
}

impl MacroEngine {
    pub fn new(pid: u32, log_tx: Option<Sender<LogEvent>>) -> Self {
        let hwnd = get_hwnd_by_pid(pid).unwrap_or(0);
        let default_vk = parse_virtual_key("F4").map(|v| v.0).unwrap_or(0x73);

        let state = Arc::new(MacroSharedState {
            pid,
            hwnd: Mutex::new(hwnd),
            log_tx,
            spammer_active: AtomicBool::new(false),
            spammer_keys: Mutex::new(vec!["Q".into(), "W".into(), "E".into()]),
            spammer_delay_ms: AtomicU32::new(200),
            spammer_hotkey_vk: AtomicU16::new(default_vk),
            spammer_signal: (Mutex::new(false), Condvar::new()),
            last_toggle_ms: Mutex::new(None),
            combo_active: AtomicBool::new(false),
            combo_sequence: Mutex::new(Vec::new()),
            combo_cancel_key: Mutex::new(String::new()),
            combo_signal: (Mutex::new(false), Condvar::new()),
        });

        *GLOBAL_HOOK_STATE.lock().unwrap() = Some(Arc::clone(&state));

        let shutdown = Arc::new(AtomicBool::new(false));
        let hook_thread_id = Arc::new(AtomicU32::new(0));

        let hook_thread = Self::spawn_hook_thread(Arc::clone(&shutdown), Arc::clone(&hook_thread_id));
        let spammer_thread = Self::spawn_spammer_thread(Arc::clone(&state), Arc::clone(&shutdown));
        let combo_thread = Self::spawn_combo_thread(Arc::clone(&state), Arc::clone(&shutdown));

        Self {
            state,
            shutdown,
            hook_thread_id,
            hook_thread: Some(hook_thread),
            spammer_thread: Some(spammer_thread),
            combo_thread: Some(combo_thread),
        }
    }

    fn spawn_hook_thread(
        shutdown: Arc<AtomicBool>,
        thread_id_out: Arc<AtomicU32>,
    ) -> JoinHandle<()> {
        thread::spawn(move || unsafe {
            let tid = GetCurrentThreadId();
            thread_id_out.store(tid, Ordering::Release);

            let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), None, 0) else {
                return;
            };

            let mut msg = MSG::default();
            while !shutdown.load(Ordering::Acquire) {
                let res = GetMessageW(&mut msg, None, 0, 0).0;
                if res <= 0 {
                    break;
                }
            }

            let _ = UnhookWindowsHookEx(hook);
        })
    }

    fn spawn_spammer_thread(state: Arc<MacroSharedState>, shutdown: Arc<AtomicBool>) -> JoinHandle<()> {
        thread::spawn(move || {
            while !shutdown.load(Ordering::Acquire) {
                if !state.spammer_active.load(Ordering::Acquire) {
                    let (lock, cvar) = &state.spammer_signal;
                    let mut notified = lock.lock().unwrap();
                    while !*notified && !state.spammer_active.load(Ordering::Acquire) && !shutdown.load(Ordering::Acquire) {
                        notified = cvar.wait(notified).unwrap();
                    }
                    *notified = false;
                    continue;
                }

                let hwnd = state.refresh_hwnd();
                let keys = state.spammer_keys.lock().unwrap().clone();
                let delay_ms = state.spammer_delay_ms.load(Ordering::Relaxed) as u64;

                for k in &keys {
                    if !state.spammer_active.load(Ordering::Acquire) || shutdown.load(Ordering::Acquire) {
                        break;
                    }
                    send_key_to_window(hwnd, k);
                }

                // Espera interrumpible vía Condvar
                let (lock, cvar) = &state.spammer_signal;
                let guard = lock.lock().unwrap();
                let _ = cvar.wait_timeout(guard, Duration::from_millis(delay_ms.max(10)));
            }
            release_all_keys();
        })
    }

    fn spawn_combo_thread(state: Arc<MacroSharedState>, shutdown: Arc<AtomicBool>) -> JoinHandle<()> {
        thread::spawn(move || {
            let mut idx = 0usize;
            let mut last_cancel = false;

            while !shutdown.load(Ordering::Acquire) {
                if !state.combo_active.load(Ordering::Acquire) {
                    idx = 0;
                    last_cancel = false;
                    let (lock, cvar) = &state.combo_signal;
                    let mut notified = lock.lock().unwrap();
                    while !*notified && !state.combo_active.load(Ordering::Acquire) && !shutdown.load(Ordering::Acquire) {
                        notified = cvar.wait(notified).unwrap();
                    }
                    *notified = false;
                    continue;
                }

                let hwnd = state.refresh_hwnd();

                // Cancel key por detección de flanco
                let cancel_key = state.combo_cancel_key.lock().unwrap().clone();
                if let Some(vk_cancel) = parse_virtual_key(&cancel_key) {
                    let is_canceling = unsafe { GetAsyncKeyState(vk_cancel.0 as i32) } < 0;
                    if is_canceling && !last_cancel {
                        state.combo_active.store(false, Ordering::Release);
                        release_all_keys();
                        last_cancel = is_canceling;
                        continue;
                    }
                    last_cancel = is_canceling;
                }

                let is_ctrl = unsafe { GetAsyncKeyState(VK_LCONTROL.0 as i32) } < 0;
                if is_ctrl {
                    let sequence = state.combo_sequence.lock().unwrap().clone();
                    if sequence.is_empty() {
                        thread::sleep(Duration::from_millis(30));
                        continue;
                    }
                    idx %= sequence.len();
                    let step = &sequence[idx];
                    if !step.key.is_empty() {
                        send_key_to_window(hwnd, &step.key);
                    }
                    let wait_ms = (step.delay_secs.max(0.01) * 1000.0) as u64;
                    let (lock, cvar) = &state.combo_signal;
                    let guard = lock.lock().unwrap();
                    let _ = cvar.wait_timeout(guard, Duration::from_millis(wait_ms));
                    idx = (idx + 1) % sequence.len();
                } else {
                    idx = 0;
                    thread::sleep(Duration::from_millis(30));
                }
            }
            release_all_keys();
        })
    }

    /// Actualiza la configuración del Auto-Potas. Devuelve `false` si la hotkey no es válida.
    pub fn update_spammer(&self, keys: Vec<String>, delay_secs: f32, hotkey: &str) -> bool {
        let Some(vk) = parse_virtual_key(hotkey) else {
            return false;
        };
        *self.state.spammer_keys.lock().unwrap() = keys;
        let ms = (delay_secs.max(0.01) * 1000.0) as u32;
        self.state.spammer_delay_ms.store(ms, Ordering::Relaxed);
        self.state.spammer_hotkey_vk.store(vk.0, Ordering::Relaxed);
        true
    }

    pub fn update_combo(&self, sequence: Vec<ComboStep>, cancel_key: &str) {
        *self.state.combo_sequence.lock().unwrap() = sequence;
        *self.state.combo_cancel_key.lock().unwrap() = cancel_key.trim().to_string();
    }

    pub fn start_combo(&self) {
        if self.state.combo_sequence.lock().unwrap().is_empty() {
            return;
        }
        self.state.combo_active.store(true, Ordering::Release);
        let (lock, cvar) = &self.state.combo_signal;
        *lock.lock().unwrap() = true;
        cvar.notify_all();
    }

    pub fn stop_combo(&self) {
        self.state.combo_active.store(false, Ordering::Release);
        let (lock, cvar) = &self.state.combo_signal;
        *lock.lock().unwrap() = true;
        cvar.notify_all();
        release_all_keys();
    }

    pub fn is_combo_active(&self) -> bool {
        self.state.combo_active.load(Ordering::Acquire)
    }

    pub fn is_spammer_active(&self) -> bool {
        self.state.spammer_active.load(Ordering::Acquire)
    }

    pub fn cleanup(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        self.state.spammer_active.store(false, Ordering::Release);
        self.state.combo_active.store(false, Ordering::Release);

        {
            let (lock, cvar) = &self.state.spammer_signal;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        {
            let (lock, cvar) = &self.state.combo_signal;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }

        let tid = self.hook_thread_id.load(Ordering::Acquire);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }

        if let Some(jh) = self.hook_thread.take() {
            let _ = jh.join();
        }
        if let Some(jh) = self.spammer_thread.take() {
            let _ = jh.join();
        }
        if let Some(jh) = self.combo_thread.take() {
            let _ = jh.join();
        }

        *GLOBAL_HOOK_STATE.lock().unwrap() = None;
        release_all_keys();
    }
}

impl Drop for MacroEngine {
    fn drop(&mut self) {
        self.cleanup();
    }
}
