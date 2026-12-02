//! Motor de lectura/escritura y bloqueo continuo del zoom en memoria.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crossbeam_channel::Sender;

use crate::config::{KEEP_ALIVE_INTERVAL_MS, MAP_ZOOM_DEFAULTS, PROCESS_TARGET, SCAN_CHUNK_SIZE, ZOOM_DEFAULT};
use crate::winapi::{get_main_module, get_window_title_by_pid, is_process_alive, ProcessHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warning,
    Danger,
}

#[derive(Debug, Clone)]
pub struct LogEvent {
    pub message: String,
    pub level: LogLevel,
}

fn find_pattern_offsets(haystack: &[u8], needle: &[u8; 4]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut pos = 0usize;
    while pos + 4 <= haystack.len() {
        if let Some(found) = haystack[pos..].windows(4).position(|w| w == needle) {
            let abs = pos + found;
            offsets.push(abs);
            pos = abs + 4;
        } else {
            break;
        }
    }
    offsets
}

pub struct ZoomEngine {
    pub pid: u32,
    pub window_title: String,
    state: Arc<ZoomSharedState>,
    keep_thread: Option<JoinHandle<()>>,
}

struct ZoomSharedState {
    pid: u32,
    handle: Mutex<Option<ProcessHandle>>,
    static_addresses: Mutex<BTreeSet<usize>>,
    addr_failures: Mutex<HashMap<usize, u32>>,
    last_applied: Mutex<Option<f32>>,
    keep_active: AtomicBool,
    keep_value_bits: AtomicU32,
    disk_log_enabled: AtomicBool,
    log_tx: Option<Sender<LogEvent>>,
}

impl ZoomSharedState {
    fn log(&self, msg: impl Into<String>, level: LogLevel) {
        let msg = msg.into();
        if let Some(tx) = &self.log_tx {
            let _ = tx.try_send(LogEvent {
                message: msg.clone(),
                level,
            });
        }
        if self.disk_log_enabled.load(Ordering::Relaxed) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open("phantom_zoom.log") {
                let secs = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let tag = match level {
                    LogLevel::Info => "INFO",
                    LogLevel::Success => "SUCCESS",
                    LogLevel::Warning => "WARNING",
                    LogLevel::Danger => "DANGER",
                };
                let _ = writeln!(file, "[{secs}] [{tag}] {msg}");
            }
        }
    }

    fn ensure_handle(&self) -> bool {
        let mut guard = self.handle.lock().unwrap();
        if let Some(h) = guard.as_ref() {
            let addrs = self.static_addresses.lock().unwrap();
            if let Some(&first) = addrs.iter().next() {
                if h.read_f32(first).is_some() {
                    return true;
                }
            } else {
                return true;
            }
        }
        *guard = ProcessHandle::open(self.pid);
        guard.is_some()
    }

    fn reopen_handle(&self) -> bool {
        let mut guard = self.handle.lock().unwrap();
        *guard = None;
        *guard = ProcessHandle::open(self.pid);
        guard.is_some()
    }

    fn scan(&self, extra_values: &[f32]) -> usize {
        if !self.ensure_handle() {
            return self.static_addresses.lock().unwrap().len();
        }

        let mut scan_floats: Vec<f32> = MAP_ZOOM_DEFAULTS.to_vec();
        for &ev in extra_values {
            if ev.is_finite() && !scan_floats.contains(&ev) {
                scan_floats.push(ev);
            }
        }

        let mut seen_bytes: HashSet<[u8; 4]> = HashSet::new();
        let mut patterns: Vec<[u8; 4]> = Vec::new();
        for &v in &scan_floats {
            let b = v.to_le_bytes();
            if seen_bytes.insert(b) {
                patterns.push(b);
            }
        }

        let Some(module) = get_main_module(self.pid, PROCESS_TARGET) else {
            self.log(
                "[SCAN] Error: No se pudo localizar el módulo principal del juego.",
                LogLevel::Danger,
            );
            return self.static_addresses.lock().unwrap().len();
        };

        self.log(
            format!(
                "[SCAN] Escaneando {} (0x{:X}, {} bytes) para {:?}...",
                module.name, module.base, module.size, scan_floats
            ),
            LogLevel::Info,
        );

        let mut candidates: BTreeSet<usize> = BTreeSet::new();
        {
            let guard = self.handle.lock().unwrap();
            let Some(handle) = guard.as_ref() else {
                return self.static_addresses.lock().unwrap().len();
            };

            let mut offset = 0usize;
            while offset < module.size {
                let to_read = (module.size - offset).min(SCAN_CHUNK_SIZE);
                let chunk_addr = module.base + offset;
                if let Some(data) = handle.read_bytes(chunk_addr, to_read) {
                    for pat in &patterns {
                        for rel in find_pattern_offsets(&data, pat) {
                            candidates.insert(chunk_addr + rel);
                        }
                    }
                }
                offset += SCAN_CHUNK_SIZE;
            }
        }

        // Re-validación puntual usando NtReadVirtualMemory
        let mut verified = Vec::new();
        {
            let guard = self.handle.lock().unwrap();
            if let Some(handle) = guard.as_ref() {
                for &addr in &candidates {
                    if let Some(raw) = handle.read_bytes(addr, 4) {
                        if raw.len() == 4 {
                            let arr: [u8; 4] = [raw[0], raw[1], raw[2], raw[3]];
                            if seen_bytes.contains(&arr) {
                                verified.push(addr);
                            }
                        }
                    }
                }
            }
        }

        let mut addrs = self.static_addresses.lock().unwrap();
        let mut new_count = 0usize;
        for addr in verified {
            if addrs.insert(addr) {
                new_count += 1;
            }
        }
        let total = addrs.len();
        let summary: Vec<String> = addrs.iter().map(|a| format!("0x{a:08X}")).collect();
        drop(addrs);

        self.log(
            format!(
                "[SCAN] {new_count} dirs nuevas ({total} totales): [{}]",
                summary.join(", ")
            ),
            if total > 0 { LogLevel::Success } else { LogLevel::Warning },
        );
        total
    }

    fn rescan(&self, hints: &[f32]) -> usize {
        let mut all_hints = hints.to_vec();
        if let Some(last) = *self.last_applied.lock().unwrap() {
            if !all_hints.contains(&last) {
                all_hints.push(last);
            }
        }
        let keep_val = f32::from_bits(self.keep_value_bits.load(Ordering::Relaxed));
        if !all_hints.contains(&keep_val) {
            all_hints.push(keep_val);
        }
        self.scan(&all_hints)
    }

    fn write(&self, val: f32) -> usize {
        let addrs: Vec<usize> = {
            let guard = self.static_addresses.lock().unwrap();
            guard.iter().copied().collect()
        };
        if addrs.is_empty() {
            return 0;
        }

        if !self.ensure_handle() {
            return 0;
        }

        let mut done = 0usize;
        let mut all_failed_repeatedly = false;

        {
            let guard = self.handle.lock().unwrap();
            let Some(handle) = guard.as_ref() else {
                return 0;
            };
            let mut fails = self.addr_failures.lock().unwrap();
            for &addr in &addrs {
                if handle.write_f32(addr, val) {
                    fails.insert(addr, 0);
                    done += 1;
                } else {
                    let entry = fails.entry(addr).or_insert(0);
                    *entry += 1;
                }
            }
            if done == 0 {
                all_failed_repeatedly = addrs.iter().all(|a| fails.get(a).copied().unwrap_or(0) >= 5);
            }
        }

        if done > 0 {
            *self.last_applied.lock().unwrap() = Some(val);
        } else if all_failed_repeatedly {
            self.log(
                "[WRITE] Fallo repetido en todas las dirs. Reabriendo handle...",
                LogLevel::Warning,
            );
            self.reopen_handle();
        }

        done
    }
}

impl ZoomEngine {
    pub fn new(pid: u32, log_tx: Option<Sender<LogEvent>>) -> Self {
        let window_title = get_window_title_by_pid(pid).unwrap_or_else(|| PROCESS_TARGET.into());
        let handle = ProcessHandle::open(pid);
        let state = Arc::new(ZoomSharedState {
            pid,
            handle: Mutex::new(handle),
            static_addresses: Mutex::new(BTreeSet::new()),
            addr_failures: Mutex::new(HashMap::new()),
            last_applied: Mutex::new(None),
            keep_active: AtomicBool::new(false),
            keep_value_bits: AtomicU32::new(ZOOM_DEFAULT.to_bits()),
            disk_log_enabled: AtomicBool::new(false),
            log_tx,
        });

        Self {
            pid,
            window_title,
            state,
            keep_thread: None,
        }
    }

    pub fn scan(&self, extra_values: &[f32]) -> usize {
        self.state.scan(extra_values)
    }

    pub fn rescan(&self, hints: &[f32]) -> usize {
        self.state.rescan(hints)
    }

    pub fn write(&self, val: f32) -> usize {
        self.state.write(val)
    }

    pub fn read(&self) -> f32 {
        let guard = self.state.handle.lock().unwrap();
        let Some(handle) = guard.as_ref() else {
            return ZOOM_DEFAULT;
        };
        let addrs = self.state.static_addresses.lock().unwrap();
        for &addr in addrs.iter() {
            if let Some(v) = handle.read_f32(addr) {
                return v;
            }
        }
        ZOOM_DEFAULT
    }

    pub fn set_keep_value(&mut self, val: f32) {
        self.state.keep_value_bits.store(val.to_bits(), Ordering::Relaxed);
        if self.state.keep_active.load(Ordering::Acquire) && !self.is_thread_alive() {
            self.spawn_keep_thread();
        }
    }

    pub fn apply_zoom(&mut self, val: f32, auto_keep: bool) -> usize {
        self.set_keep_value(val);
        if self.addr_count() == 0 {
            self.rescan(&[val]);
        }
        let done = self.write(val);
        let total = self.addr_count();
        self.state.log(
            format!("[APPLY] Zoom {val:.1} escrito en {done}/{total} direcciones."),
            if done > 0 { LogLevel::Success } else { LogLevel::Warning },
        );
        if auto_keep {
            self.start_keep(val);
        }
        done
    }

    pub fn start_keep(&mut self, val: f32) {
        self.state.keep_value_bits.store(val.to_bits(), Ordering::Relaxed);
        self.state.keep_active.store(true, Ordering::Release);
        if !self.is_thread_alive() {
            self.spawn_keep_thread();
            self.state.log(
                format!("[START_KEEP] Hilo de mantenimiento lanzado para {val:.1}"),
                LogLevel::Info,
            );
        }
    }

    pub fn stop_keep(&mut self) {
        self.state.keep_active.store(false, Ordering::Release);
        if let Some(jh) = self.keep_thread.take() {
            let _ = jh.join();
        }
        self.state.log("[STOP_KEEP] Mantenimiento detenido por el usuario", LogLevel::Info);
    }

    pub fn is_keeping(&self) -> bool {
        self.state.keep_active.load(Ordering::Acquire) && self.is_thread_alive()
    }

    pub fn addr_count(&self) -> usize {
        self.state.static_addresses.lock().unwrap().len()
    }

    pub fn clear_addresses(&mut self) {
        self.state.static_addresses.lock().unwrap().clear();
        self.state.addr_failures.lock().unwrap().clear();
    }

    pub fn set_disk_log(&self, enabled: bool) {
        self.state.disk_log_enabled.store(enabled, Ordering::Relaxed);
    }

    fn is_thread_alive(&self) -> bool {
        match &self.keep_thread {
            Some(jh) => !jh.is_finished(),
            None => false,
        }
    }

    fn spawn_keep_thread(&mut self) {
        let state = Arc::clone(&self.state);
        self.keep_thread = Some(thread::spawn(move || {
            state.log("[KEEP] Bucle continuo de bloqueo de zoom INICIADO", LogLevel::Info);
            let mut tick_count: u64 = 0;
            let mut consecutive_fails: u32 = 0;

            while state.keep_active.load(Ordering::Acquire) {
                // Evita seguir escribiendo/escaneando si main.exe se cerró
                if !is_process_alive(state.pid) {
                    state.log(
                        format!("[KEEP] El proceso PID {} finalizó. Deteniendo bloqueo.", state.pid),
                        LogLevel::Warning,
                    );
                    state.keep_active.store(false, Ordering::Release);
                    break;
                }

                let target_val = f32::from_bits(state.keep_value_bits.load(Ordering::Relaxed));
                let addrs: Vec<usize> = state.static_addresses.lock().unwrap().iter().copied().collect();

                if !addrs.is_empty() {
                    tick_count += 1;

                    // Read-Before-Write: solo escribir si el juego alteró el valor o no se pudo leer
                    let mut changed = Vec::new();
                    let mut needs_write = false;
                    {
                        let guard = state.handle.lock().unwrap();
                        if let Some(handle) = guard.as_ref() {
                            for &addr in &addrs {
                                match handle.read_f32(addr) {
                                    Some(cur) if (cur - target_val).abs() > 0.01 => {
                                        changed.push(format!("0x{addr:08X}={cur:.1}"));
                                        needs_write = true;
                                    }
                                    None => needs_write = true,
                                    _ => {}
                                }
                            }
                        } else {
                            needs_write = true;
                        }
                    }

                    if !changed.is_empty() {
                        state.log(
                            format!(
                                "[KEEP] ¡El juego alteró el zoom! ({}) -> Re-fijando a {target_val:.1}",
                                changed.join(", ")
                            ),
                            LogLevel::Warning,
                        );
                    }

                    if tick_count % 600 == 0 {
                        let vals: Vec<String> = {
                            let guard = state.handle.lock().unwrap();
                            addrs
                                .iter()
                                .map(|&a| {
                                    let cur = guard.as_ref().and_then(|h| h.read_f32(a));
                                    format!("0x{a:08X}={cur:?}")
                                })
                                .collect()
                        };
                        state.log(
                            format!("[KEEP] Activo ({} dirs: {}) -> Target: {target_val:.1}", addrs.len(), vals.join(", ")),
                            LogLevel::Info,
                        );
                    }

                    if needs_write {
                        let done = state.write(target_val);
                        if done == 0 {
                            consecutive_fails += 1;
                            if consecutive_fails >= 5 {
                                state.log(
                                    "[KEEP] 5 fallos consecutivos de escritura. Reabriendo handle...",
                                    LogLevel::Danger,
                                );
                                state.reopen_handle();
                                consecutive_fails = 0;
                            }
                        } else {
                            consecutive_fails = 0;
                        }
                    } else {
                        consecutive_fails = 0;
                    }

                    thread::sleep(Duration::from_millis(KEEP_ALIVE_INTERVAL_MS));
                } else {
                    state.log(
                        format!("[KEEP] Sin direcciones. Re-escaneando con hint {target_val:.1}..."),
                        LogLevel::Info,
                    );
                    let found = state.rescan(&[target_val]);
                    if found > 0 {
                        state.write(target_val);
                        thread::sleep(Duration::from_millis(KEEP_ALIVE_INTERVAL_MS));
                    } else {
                        thread::sleep(Duration::from_secs(1));
                    }
                }
            }

            state.log("[KEEP] Modo mantener finalizado.", LogLevel::Info);
        }));
    }
}

impl Drop for ZoomEngine {
    fn drop(&mut self) {
        self.stop_keep();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_all_float_pattern_offsets() {
        let mut buf = vec![0u8; 32];
        let pat = 39.0_f32.to_le_bytes();
        buf[4..8].copy_from_slice(&pat);
        buf[20..24].copy_from_slice(&pat);

        let hits = find_pattern_offsets(&buf, &pat);
        assert_eq!(hits, vec![4, 20]);
    }
}
