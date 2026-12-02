//! Capa nativa Win32 / NT Native API con manejo RAII de handles.

use std::collections::HashSet;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows::core::{s, w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, HANDLE, HMODULE, HWND, LPARAM,
    MAX_PATH, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, Process32FirstW, Process32NextW,
    MODULEENTRY32W, PROCESSENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetClassLongPtrW, GetIconInfo, GetWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
    SendMessageTimeoutW, SendMessageW, SetForegroundWindow, SetWindowDisplayAffinity,
    SetWindowTextW, ShowWindow, GCLP_HICON, GCLP_HICONSM, GWL_EXSTYLE, GW_OWNER, HICON, ICONINFO,
    ICON_BIG, ICON_SMALL, SMTO_ABORTIFHUNG, SW_RESTORE, SW_SHOW, WDA_EXCLUDEFROMCAPTURE,
    WDA_NONE, WM_GETICON, WM_SETICON, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

const STATUS_SUCCESS: i32 = 0;
const PROCESS_VM_READ: u32 = 0x0010;
const PROCESS_VM_WRITE: u32 = 0x0020;
const PROCESS_VM_OPERATION: u32 = 0x0008;
const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
const PROCESS_ACCESS: u32 =
    PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION | PROCESS_QUERY_INFORMATION;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const STILL_ACTIVE_CODE: u32 = 259;

#[repr(C)]
struct ObjectAttributes {
    length: u32,
    root_directory: *mut c_void,
    object_name: *mut c_void,
    attributes: u32,
    security_descriptor: *mut c_void,
    security_quality_of_service: *mut c_void,
}

#[repr(C)]
struct ClientId {
    unique_process: *mut c_void,
    unique_thread: *mut c_void,
}

type FnNtOpenProcess = unsafe extern "system" fn(
    process_handle: *mut HANDLE,
    desired_access: u32,
    object_attributes: *mut ObjectAttributes,
    client_id: *mut ClientId,
) -> i32;

type FnNtClose = unsafe extern "system" fn(handle: HANDLE) -> i32;

type FnNtReadVirtualMemory = unsafe extern "system" fn(
    process_handle: HANDLE,
    base_address: *const c_void,
    buffer: *mut c_void,
    number_of_bytes_to_read: usize,
    number_of_bytes_read: *mut usize,
) -> i32;

type FnNtWriteVirtualMemory = unsafe extern "system" fn(
    process_handle: HANDLE,
    base_address: *mut c_void,
    buffer: *const c_void,
    number_of_bytes_to_write: usize,
    number_of_bytes_written: *mut usize,
) -> i32;

type FnNtProtectVirtualMemory = unsafe extern "system" fn(
    process_handle: HANDLE,
    base_address: *mut *mut c_void,
    region_size: *mut usize,
    new_protect: u32,
    old_protect: *mut u32,
) -> i32;

struct NtFunctions {
    open_process: FnNtOpenProcess,
    close: FnNtClose,
    read_vm: FnNtReadVirtualMemory,
    write_vm: FnNtWriteVirtualMemory,
    protect_vm: FnNtProtectVirtualMemory,
}

fn load_nt_functions() -> Option<NtFunctions> {
    unsafe {
        let ntdll: HMODULE = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let p_open = GetProcAddress(ntdll, s!("NtOpenProcess"))?;
        let p_close = GetProcAddress(ntdll, s!("NtClose"))?;
        let p_read = GetProcAddress(ntdll, s!("NtReadVirtualMemory"))?;
        let p_write = GetProcAddress(ntdll, s!("NtWriteVirtualMemory"))?;
        let p_protect = GetProcAddress(ntdll, s!("NtProtectVirtualMemory"))?;

        Some(NtFunctions {
            open_process: std::mem::transmute(p_open),
            close: std::mem::transmute(p_close),
            read_vm: std::mem::transmute(p_read),
            write_vm: std::mem::transmute(p_write),
            protect_vm: std::mem::transmute(p_protect),
        })
    }
}

/// Handle RAII al proceso destino abierto vía `NtOpenProcess`.
pub struct ProcessHandle {
    handle: HANDLE,
    nt: NtFunctions,
}

unsafe impl Send for ProcessHandle {}
unsafe impl Sync for ProcessHandle {}

impl ProcessHandle {
    pub fn open(pid: u32) -> Option<Self> {
        let nt = load_nt_functions()?;
        let mut handle = HANDLE::default();
        let mut obj_attrs = ObjectAttributes {
            length: size_of::<ObjectAttributes>() as u32,
            root_directory: null_mut(),
            object_name: null_mut(),
            attributes: 0,
            security_descriptor: null_mut(),
            security_quality_of_service: null_mut(),
        };
        let mut client_id = ClientId {
            unique_process: pid as usize as *mut c_void,
            unique_thread: null_mut(),
        };

        let status = unsafe {
            (nt.open_process)(
                &mut handle,
                PROCESS_ACCESS,
                &mut obj_attrs,
                &mut client_id,
            )
        };

        if status == STATUS_SUCCESS && !handle.is_invalid() {
            Some(Self { handle, nt })
        } else {
            None
        }
    }

    pub fn read_bytes(&self, addr: usize, size: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; size];
        let mut n_read = 0usize;
        let status = unsafe {
            (self.nt.read_vm)(
                self.handle,
                addr as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                size,
                &mut n_read,
            )
        };
        if status == STATUS_SUCCESS && n_read > 0 {
            buf.truncate(n_read);
            Some(buf)
        } else {
            None
        }
    }

    pub fn read_f32(&self, addr: usize) -> Option<f32> {
        let mut buf = [0u8; 4];
        let mut n_read = 0usize;
        let status = unsafe {
            (self.nt.read_vm)(
                self.handle,
                addr as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                4,
                &mut n_read,
            )
        };
        if status == STATUS_SUCCESS && n_read == 4 {
            Some(f32::from_le_bytes(buf))
        } else {
            None
        }
    }

    pub fn write_bytes(&self, addr: usize, data: &[u8]) -> bool {
        let size = data.len();
        let mut n_written = 0usize;

        let status = unsafe {
            (self.nt.write_vm)(
                self.handle,
                addr as *mut c_void,
                data.as_ptr() as *const c_void,
                size,
                &mut n_written,
            )
        };

        if status == STATUS_SUCCESS && n_written == size {
            return true;
        }

        // Fallback cambiando protección temporalmente si la región es read-only
        let mut base = addr as *mut c_void;
        let mut region = size;
        let mut old_protect = 0u32;

        let prot_status = unsafe {
            (self.nt.protect_vm)(
                self.handle,
                &mut base,
                &mut region,
                PAGE_EXECUTE_READWRITE,
                &mut old_protect,
            )
        };
        if prot_status != STATUS_SUCCESS {
            return false;
        }

        let write_status = unsafe {
            (self.nt.write_vm)(
                self.handle,
                addr as *mut c_void,
                data.as_ptr() as *const c_void,
                size,
                &mut n_written,
            )
        };

        unsafe {
            let mut dummy = 0u32;
            (self.nt.protect_vm)(self.handle, &mut base, &mut region, old_protect, &mut dummy);
        }

        write_status == STATUS_SUCCESS && n_written == size
    }

    pub fn write_f32(&self, addr: usize, val: f32) -> bool {
        self.write_bytes(addr, &val.to_le_bytes())
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                (self.nt.close)(self.handle);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct ModuleRegion {
    pub name: String,
    pub base: usize,
    pub size: usize,
}

/// Convierte un buffer UTF-16 null-terminated a `String`.
fn utf16_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

/// Enumera procesos activos cuyo nombre contiene `target_filter` (case-insensitive).
pub fn list_processes_by_name(target_filter: &str) -> Vec<ProcessInfo> {
    let filter_lower = target_filter.to_lowercase();
    let mut results = Vec::new();

    let snapshot = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
        Ok(h) => h,
        Err(_) => return results,
    };

    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            let exe_name = utf16_slice_to_string(&entry.szExeFile);
            if exe_name.to_lowercase().contains(&filter_lower) {
                let title = get_window_title_by_pid(entry.th32ProcessID)
                    .unwrap_or_else(|| exe_name.clone());
                results.push(ProcessInfo {
                    pid: entry.th32ProcessID,
                    name: exe_name,
                    title,
                });
            }
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }

    unsafe {
        let _ = CloseHandle(snapshot);
    }
    results
}

/// Obtiene la región del módulo principal (o el coincidente con `preferred_name`) de un PID.
pub fn get_main_module(pid: u32, preferred_name: &str) -> Option<ModuleRegion> {
    let snapshot =
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) }.ok()?;

    let mut entry: MODULEENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<MODULEENTRY32W>() as u32;

    let preferred_lower = preferred_name.to_lowercase();
    let mut first_mod: Option<ModuleRegion> = None;
    let mut matched_mod: Option<ModuleRegion> = None;

    if unsafe { Module32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            let name = utf16_slice_to_string(&entry.szModule);
            let region = ModuleRegion {
                name: name.clone(),
                base: entry.modBaseAddr as usize,
                size: entry.modBaseSize as usize,
            };

            if first_mod.is_none() {
                first_mod = Some(region.clone());
            }
            if name.to_lowercase() == preferred_lower {
                matched_mod = Some(region);
                break;
            }
            if unsafe { Module32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }

    unsafe {
        let _ = CloseHandle(snapshot);
    }

    matched_mod.or(first_mod)
}

/// Verifica si un PID sigue activo en Windows.
pub fn is_process_alive(pid: u32) -> bool {
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return false;
    };
    let mut exit_code = 0u32;
    let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) }.is_ok();
    unsafe {
        let _ = CloseHandle(handle);
    }
    ok && exit_code == STILL_ACTIVE_CODE
}

pub fn is_window_valid(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe { IsWindow(HWND(hwnd as *mut c_void)).as_bool() }
}

pub fn get_hwnd_by_pid(pid: u32) -> Option<isize> {
    struct SearchState {
        target_pid: u32,
        found: Option<isize>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam.0 as *mut SearchState);
        let mut win_pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        if win_pid == state.target_pid && IsWindowVisible(hwnd).as_bool() {
            state.found = Some(hwnd.0 as isize);
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut state = SearchState {
        target_pid: pid,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut state as *mut _ as isize));
    }
    state.found
}

pub fn get_window_title_by_pid(pid: u32) -> Option<String> {
    let hwnd = get_hwnd_by_pid(pid)?;
    get_window_text(HWND(hwnd as *mut c_void))
}

fn get_window_text(hwnd: HWND) -> Option<String> {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return None;
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if copied <= 0 {
        return None;
    }
    let text = String::from_utf16_lossy(&buf[..copied as usize])
        .trim()
        .to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Lista ventanas visibles únicas `(título, hwnd)` para camuflaje.
pub fn get_visible_windows() -> Vec<(String, isize)> {
    struct ListState {
        my_pid: u32,
        items: Vec<(String, isize)>,
        seen: HashSet<String>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam.0 as *mut ListState);
        if IsWindowVisible(hwnd).as_bool() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == state.my_pid {
                return BOOL(1);
            }
            let has_owner = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.0.is_null());
            if has_owner {
                return BOOL(1);
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let is_tool = (ex_style & WS_EX_TOOLWINDOW.0) != 0;
            let is_app = (ex_style & WS_EX_APPWINDOW.0) != 0;
            if is_tool && !is_app {
                return BOOL(1);
            }
            if let Some(title) = get_window_text(hwnd) {
                if title != "Program Manager"
                    && title != "Settings"
                    && title != "Windows Input Experience"
                    && state.seen.insert(title.clone())
                {
                    state.items.push((title, hwnd.0 as isize));
                }
            }
        }
        BOOL(1)
    }

    let mut state = ListState {
        my_pid: unsafe { GetCurrentProcessId() },
        items: Vec::new(),
        seen: HashSet::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut state as *mut _ as isize));
    }
    state.items.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    state.items
}

/// Activa o desactiva la protección `WDA_EXCLUDEFROMCAPTURE` sobre el HWND propio.
pub fn set_window_stealth(hwnd: isize, enabled: bool) -> bool {
    if hwnd == 0 {
        return false;
    }
    let affinity = if enabled { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    unsafe { SetWindowDisplayAffinity(HWND(hwnd as *mut c_void), affinity).is_ok() }
}

pub fn set_window_title(hwnd: isize, title: &str) -> bool {
    if hwnd == 0 {
        return false;
    }
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SetWindowTextW(HWND(hwnd as *mut c_void), PCWSTR(wide.as_ptr())).is_ok() }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SavedIcons {
    pub big: isize,
    pub small: isize,
}

pub fn save_window_icons(hwnd: isize) -> SavedIcons {
    let h = HWND(hwnd as *mut c_void);
    unsafe {
        let mut big = SendMessageW(h, WM_GETICON, WPARAM(ICON_BIG as usize), LPARAM(0)).0;
        if big == 0 {
            big = GetClassLongPtrW(h, GCLP_HICON) as isize;
        }
        let mut small = SendMessageW(h, WM_GETICON, WPARAM(ICON_SMALL as usize), LPARAM(0)).0;
        if small == 0 {
            small = GetClassLongPtrW(h, GCLP_HICONSM) as isize;
        }
        SavedIcons { big, small }
    }
}

pub fn restore_window_icons(hwnd: isize, saved: SavedIcons) {
    let h = HWND(hwnd as *mut c_void);
    unsafe {
        if saved.big != 0 {
            SendMessageW(h, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(saved.big));
        }
        if saved.small != 0 {
            SendMessageW(h, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(saved.small));
        }
    }
}

/// Clona el icono de `source_hwnd` en `target_hwnd` directamente en memoria usando Win32
/// (`ExtractIconExW` del `.exe` asociado y fallback `WM_GETICON`).
/// Devuelve `Some(SavedIcons)` si creó nuevos `HICON` propios que deben destruirse luego con `destroy_cloned_icons`.
pub fn clone_window_icon_native(source_hwnd: isize, target_hwnd: isize) -> (bool, Option<SavedIcons>) {
    let src = HWND(source_hwnd as *mut c_void);
    let dst = HWND(target_hwnd as *mut c_void);

    // 1. Intentar extraer iconos directamente desde el ejecutable del proceso origen
    let mut src_pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(src, Some(&mut src_pid));
    }

    if src_pid != 0 {
        if let Ok(proc_h) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, src_pid) } {
            let mut path_buf = vec![0u16; MAX_PATH as usize];
            let mut size = path_buf.len() as u32;
            let ok = unsafe {
                QueryFullProcessImageNameW(
                    proc_h,
                    PROCESS_NAME_WIN32,
                    PWSTR(path_buf.as_mut_ptr()),
                    &mut size,
                )
            }
            .is_ok();
            unsafe {
                let _ = CloseHandle(proc_h);
            }

            if ok && size > 0 {
                let mut big_icon = HICON::default();
                let mut small_icon = HICON::default();
                let extracted = unsafe {
                    ExtractIconExW(
                        PCWSTR(path_buf.as_ptr()),
                        0,
                        Some(&mut big_icon),
                        Some(&mut small_icon),
                        1,
                    )
                };
                if extracted > 0 {
                    let owned = SavedIcons {
                        big: if !big_icon.is_invalid() { big_icon.0 as isize } else { 0 },
                        small: if !small_icon.is_invalid() { small_icon.0 as isize } else { 0 },
                    };
                    unsafe {
                        if owned.big != 0 {
                            SendMessageW(dst, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(owned.big));
                        }
                        if owned.small != 0 {
                            SendMessageW(dst, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(owned.small));
                        }
                    }
                    return (true, Some(owned));
                }
            }
        }
    }

    // 2. Fallback: copiar handles de icono prestados de la ventana origen (no se destruyen)
    let icons = save_window_icons(source_hwnd);
    if icons.big == 0 && icons.small == 0 {
        return (false, None);
    }
    restore_window_icons(target_hwnd, icons);
    (true, None)
}

/// Libera los handles `HICON` creados por `ExtractIconExW` para evitar fugas GDI.
pub fn destroy_cloned_icons(icons: SavedIcons) {
    unsafe {
        if icons.big != 0 {
            let _ = DestroyIcon(HICON(icons.big as *mut c_void));
        }
        if icons.small != 0 {
            let _ = DestroyIcon(HICON(icons.small as *mut c_void));
        }
    }
}

/// Guard RAII para garantizar una única instancia activa de Phantom OS.
pub struct SingleInstanceGuard {
    mutex: HANDLE,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.mutex.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.mutex);
            }
        }
    }
}

fn current_exe_image_lower() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.to_string_lossy().to_lowercase())
}

fn get_process_image_lower(pid: u32) -> Option<String> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = vec![0u16; MAX_PATH as usize];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
    }
    .is_ok();
    unsafe {
        let _ = CloseHandle(h);
    }
    if ok && len > 0 {
        Some(String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    } else {
        None
    }
}

/// Si ya existe otra instancia corriendo, restaura su ventana (incluso si está en bandeja) y devuelve `None`.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    let mutex = unsafe { CreateMutexW(None, false, w!("Local\\PhantomOS_Native_SingleInstance")) }.ok()?;
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            let _ = CloseHandle(mutex);
        }
        focus_existing_instance();
        return None;
    }
    Some(SingleInstanceGuard { mutex })
}

fn focus_existing_instance() {
    struct Search {
        my_pid: u32,
        my_exe: String,
        target: Option<HWND>,
    }

    let Some(my_exe) = current_exe_image_lower() else {
        return;
    };

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let st = &mut *(lparam.0 as *mut Search);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == st.my_pid {
            return BOOL(1);
        }
        // Solo ventanas principales sin dueño y con título
        let has_owner = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.0.is_null());
        if has_owner || GetWindowTextLengthW(hwnd) <= 0 {
            return BOOL(1);
        }
        if let Some(exe) = get_process_image_lower(pid) {
            if exe == st.my_exe {
                st.target = Some(hwnd);
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut state = Search {
        my_pid: unsafe { GetCurrentProcessId() },
        my_exe,
        target: None,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut state as *mut _ as isize));
        if let Some(hwnd) = state.target {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Resultado de aplicar camuflaje de icono desde ventana en vivo o ejecutable.
pub struct CamoIconResult {
    pub icon_cloned: bool,
    pub cloned_icons: Option<SavedIcons>,
    pub tray_rgba: Option<(Vec<u8>, u32, u32)>,
    pub source_kind: &'static str,
}

fn env_path(var: &str, rel: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|base| PathBuf::from(base).join(rel))
}

/// Resuelve la ruta del ejecutable para un preset conocido de Windows.
pub fn resolve_preset_exe_path(preset_name: &str) -> Option<PathBuf> {
    let lower = preset_name.trim().to_ascii_lowercase();
    let mut candidates: Vec<PathBuf> = Vec::new();

    if lower.contains("chrome") {
        if let Some(p) = env_path("ProgramFiles", r"Google\Chrome\Application\chrome.exe") {
            candidates.push(p);
        }
        if let Some(p) = env_path("ProgramFiles(x86)", r"Google\Chrome\Application\chrome.exe") {
            candidates.push(p);
        }
        if let Some(p) = env_path("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe") {
            candidates.push(p);
        }
    } else if lower.contains("firefox") {
        if let Some(p) = env_path("ProgramFiles", r"Mozilla Firefox\firefox.exe") {
            candidates.push(p);
        }
        if let Some(p) = env_path("ProgramFiles(x86)", r"Mozilla Firefox\firefox.exe") {
            candidates.push(p);
        }
    } else if lower.contains("discord") {
        if let Some(dir) = env_path("LOCALAPPDATA", "Discord") {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if name.to_string_lossy().starts_with("app-") {
                        candidates.push(entry.path().join("Discord.exe"));
                    }
                }
            }
            candidates.push(dir.join("Update.exe"));
        }
    } else if lower.contains("spotify") {
        if let Some(p) = env_path("APPDATA", r"Spotify\Spotify.exe") {
            candidates.push(p);
        }
        if let Some(p) = env_path("LOCALAPPDATA", r"Microsoft\WindowsApps\Spotify.exe") {
            candidates.push(p);
        }
    } else if lower.contains("bloc de notas") || lower.contains("notepad") {
        if let Some(p) = env_path("SystemRoot", r"System32\notepad.exe") {
            candidates.push(p);
        }
    } else if lower.contains("calculadora") || lower.contains("calculator") {
        if let Some(p) = env_path("SystemRoot", r"System32\calc.exe") {
            candidates.push(p);
        }
    } else if lower.contains("explorador") || lower.contains("explorer") {
        if let Some(p) = env_path("SystemRoot", "explorer.exe") {
            candidates.push(p);
        }
    } else if lower.contains("edge") {
        if let Some(p) = env_path("ProgramFiles(x86)", r"Microsoft\Edge\Application\msedge.exe") {
            candidates.push(p);
        }
        if let Some(p) = env_path("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe") {
            candidates.push(p);
        }
    } else if lower.contains("steam") {
        if let Some(p) = env_path("ProgramFiles(x86)", r"Steam\steam.exe") {
            candidates.push(p);
        }
        if let Some(p) = env_path("ProgramFiles", r"Steam\steam.exe") {
            candidates.push(p);
        }
    } else if lower.contains("visual studio code") || lower == "code" {
        if let Some(p) = env_path("LOCALAPPDATA", r"Programs\Microsoft VS Code\Code.exe") {
            candidates.push(p);
        }
        if let Some(p) = env_path("ProgramFiles", r"Microsoft VS Code\Code.exe") {
            candidates.push(p);
        }
    }

    candidates.into_iter().find(|p| p.is_file())
}

fn get_process_exe_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize * 2];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

fn extract_hicons_from_exe(exe_path: &Path) -> Option<(isize, isize)> {
    let wide: Vec<u16> = exe_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut big = HICON::default();
    let mut small = HICON::default();
    let count = unsafe {
        ExtractIconExW(
            PCWSTR(wide.as_ptr()),
            0,
            Some(&mut big),
            Some(&mut small),
            1,
        )
    };
    if count == 0 || (big.0.is_null() && small.0.is_null()) {
        return None;
    }
    let big_id = big.0 as isize;
    let small_id = if !small.0.is_null() {
        small.0 as isize
    } else {
        big_id
    };
    Some((
        if big_id != 0 { big_id } else { small_id },
        small_id,
    ))
}

fn send_geticon_timeout(hwnd: HWND, icon_kind: usize) -> isize {
    let mut result: usize = 0;
    let res = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            WPARAM(icon_kind),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            120,
            Some(&mut result),
        )
    };
    if res.0 != 0 {
        result as isize
    } else {
        0
    }
}

/// Convierte un `HICON` de Windows en bytes RGBA `(rgba, width, height)` para Tray/eframe.
pub fn hicon_to_rgba(hicon_raw: isize) -> Option<(Vec<u8>, u32, u32)> {
    if hicon_raw == 0 {
        return None;
    }
    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(HICON(hicon_raw as *mut c_void), &mut info).is_err() {
            return None;
        }

        let target_bm = if !info.hbmColor.is_invalid() {
            info.hbmColor
        } else {
            info.hbmMask
        };
        if target_bm.is_invalid() {
            return None;
        }

        let mut bmp: BITMAP = zeroed();
        let got = GetObjectW(
            target_bm,
            size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut c_void),
        );
        if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
            if !info.hbmColor.is_invalid() {
                let _ = DeleteObject(info.hbmColor);
            }
            if !info.hbmMask.is_invalid() {
                let _ = DeleteObject(info.hbmMask);
            }
            return None;
        }

        let w = bmp.bmWidth as u32;
        let h = bmp.bmHeight as u32;
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bmp.bmWidth,
                biHeight: -(bmp.bmHeight), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..zeroed()
            },
            ..zeroed()
        };

        let mut rgba = vec![0u8; (w * h * 4) as usize];
        let hdc = GetDC(None);
        let lines = if !hdc.is_invalid() {
            let n = GetDIBits(
                hdc,
                target_bm,
                0,
                h,
                Some(rgba.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            let _ = ReleaseDC(None, hdc);
            n
        } else {
            0
        };

        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(info.hbmMask);
        }

        if lines == 0 {
            return None;
        }

        // BGRA -> RGBA y fallback de alfa si el icono antiguo no trae canal alpha
        let all_zero_alpha = rgba.chunks_exact(4).all(|px| px[3] == 0);
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
            if all_zero_alpha && (px[0] != 0 || px[1] != 0 || px[2] != 0) {
                px[3] = 255;
            }
        }

        Some((rgba, w, h))
    }
}

/// Aplica el icono del objetivo (ventana en vivo con timeout, ejecutable de la ventana, o preset en disco).
pub fn apply_camouflage_icon(
    source_hwnd: Option<isize>,
    preset_name: &str,
    target_hwnd: isize,
) -> CamoIconResult {
    let target = HWND(target_hwnd as *mut c_void);

    // 1) Ventana en vivo: intentar primero su ejecutable (nunca cuelga y evita fallos cross-process),
    // y como fallback WM_GETICON con SendMessageTimeoutW.
    if let Some(src_raw) = source_hwnd {
        let src = HWND(src_raw as *mut c_void);
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(src, Some(&mut pid));
        }
        if pid != 0 {
            if let Some(exe) = get_process_exe_path(pid) {
                if let Some((big, small)) = extract_hicons_from_exe(&exe) {
                    unsafe {
                        SendMessageW(target, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(big));
                        SendMessageW(target, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(small));
                    }
                    let tray_rgba = hicon_to_rgba(small).or_else(|| hicon_to_rgba(big));
                    return CamoIconResult {
                        icon_cloned: true,
                        cloned_icons: Some(SavedIcons {
                            big,
                            small: if small != big { small } else { 0 },
                        }),
                        tray_rgba,
                        source_kind: "live-exe",
                    };
                }
            }
        }

        let big = send_geticon_timeout(src, ICON_BIG as usize);
        let small = send_geticon_timeout(src, ICON_SMALL as usize);
        if big != 0 || small != 0 {
            let eff_big = if big != 0 { big } else { small };
            let eff_small = if small != 0 { small } else { big };
            unsafe {
                SendMessageW(target, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(eff_big));
                SendMessageW(target, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(eff_small));
            }
            let tray_rgba = hicon_to_rgba(eff_small).or_else(|| hicon_to_rgba(eff_big));
            return CamoIconResult {
                icon_cloned: true,
                cloned_icons: None,
                tray_rgba,
                source_kind: "live-hwnd",
            };
        }
    }

    // 2) Preset cerrado: buscar ejecutable en rutas conocidas de Windows
    if let Some(exe) = resolve_preset_exe_path(preset_name) {
        if let Some((big, small)) = extract_hicons_from_exe(&exe) {
            unsafe {
                SendMessageW(target, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(big));
                SendMessageW(target, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(small));
            }
            let tray_rgba = hicon_to_rgba(small).or_else(|| hicon_to_rgba(big));
            return CamoIconResult {
                icon_cloned: true,
                cloned_icons: Some(SavedIcons {
                    big,
                    small: if small != big { small } else { 0 },
                }),
                tray_rgba,
                source_kind: "preset-exe",
            };
        }
    }

    CamoIconResult {
        icon_cloned: false,
        cloned_icons: None,
        tray_rgba: None,
        source_kind: "none",
    }
}

/// Verifica si existe `null` helper sin warnings.
#[allow(dead_code)]
fn _unused_null_marker() {
    let _ = null::<u8>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_exe_resolver_handles_unknown_safely() {
        assert!(resolve_preset_exe_path("Aplicacion Inexistente XYZ 999").is_none());
    }

    #[test]
    fn preset_exe_resolver_finds_system_notepad() {
        let found = resolve_preset_exe_path("Bloc de notas");
        assert!(found.is_some(), "notepad.exe should exist in System32 on Windows");
    }

    #[test]
    fn hicon_to_rgba_rejects_zero() {
        assert!(hicon_to_rgba(0).is_none());
    }
}
