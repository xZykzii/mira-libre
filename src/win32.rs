use std::ffi::{OsStr, OsString};
use std::io;
use std::mem::size_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
pub const BACKGROUND_ARGUMENT: &str = "--background";
const PATH_CAPACITY: usize = 32_768;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const MAX_STARTUP_UNITS: usize = 260;
pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

pub struct Instance(HANDLE);

impl Instance {
    pub fn acquire() -> io::Result<Option<Self>> {
        let name = wide(r"Local\MiraLibre-Desktop");
        // El objeto coordina esta versión con la WPF que usa el mismo archivo.
        let mutex = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if mutex.is_null() {
            return Err(io::Error::last_os_error());
        }
        let instance = Self(mutex);
        let is_existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        Ok((!is_existing).then_some(instance))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn launch_message(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            wide("Mira Libre").as_ptr(),
            MB_OK,
        )
    };
}

pub fn window(class: &str, title: &str, style: u32, procedure: WNDPROC) -> io::Result<HWND> {
    let name = wide(class);
    let title = wide(title);
    // Clase y ventana se crean en el hilo propietario de su cola Win32.
    unsafe {
        let module = GetModuleHandleW(null());
        let info = WNDCLASSW {
            lpfnWndProc: procedure,
            hInstance: module,
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&info) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(io::Error::last_os_error());
        }
        let hwnd = CreateWindowExW(
            style,
            name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(hwnd)
        }
    }
}

pub fn foreground() -> (HWND, u32) {
    let mut pid = 0;
    let hwnd = unsafe { GetForegroundWindow() };
    if !hwnd.is_null() {
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    }
    (hwnd, pid)
}

pub fn executable_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut len = PATH_CAPACITY as u32;
        let mut path = vec![0; PATH_CAPACITY];
        let is_read = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len) != 0;
        CloseHandle(process);
        is_read
            .then(|| OsString::from_wide(&path[..len as usize]))
            .and_then(|path| {
                Path::new(&path)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
    }
}

pub fn client_center(hwnd: HWND) -> Option<[i32; 2]> {
    let mut rect = RECT::default();
    unsafe {
        if hwnd.is_null()
            || IsIconic(hwnd) != 0
            || GetClientRect(hwnd, &mut rect) == 0
            || rect.right <= rect.left
            || rect.bottom <= rect.top
        {
            return None;
        }
        let [x, y] = midpoint(rect);
        let mut point = POINT { x, y };
        (ClientToScreen(hwnd, &mut point) != 0).then_some([point.x, point.y])
    }
}

pub fn work_center(hwnd: HWND) -> Option<[i32; 2]> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            return Some(midpoint(info.rcWork));
        }
    }
    client_center(hwnd)
}

fn midpoint(rect: RECT) -> [i32; 2] {
    [
        rect.left + (rect.right - rect.left) / 2,
        rect.top + (rect.bottom - rect.top) / 2,
    ]
}

pub fn browse_exe(hwnd: HWND) -> io::Result<Option<String>> {
    let mut file = vec![0; PATH_CAPACITY];
    let filter = wide("Aplicaciones de Windows (*.exe)\0*.exe\0");

    let title = wide("Elegir ejecutable del juego");
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    unsafe {
        if GetOpenFileNameW(&mut dialog) == 0 {
            let code = CommDlgExtendedError();
            return if code == 0 {
                Ok(None)
            } else {
                Err(io::Error::other(format!("diálogo {code}")))
            };
        }
    }
    let end = file.iter().position(|&ch| ch == 0).unwrap_or(file.len());
    let path = OsString::from_wide(&file[..end]);
    Ok(Path::new(&path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned()))
}

pub fn startup_enabled() -> io::Result<bool> {
    let key = wide(RUN_KEY);
    let name = wide("MiraLibre");
    let mut data = [0u16; MAX_STARTUP_UNITS + 1];
    let mut bytes = size_of_val(&data) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match status {
        ERROR_SUCCESS => Ok(data[0] != 0),
        ERROR_FILE_NOT_FOUND => Ok(false),
        // Una ruta más larga también representa un registro existente.
        ERROR_MORE_DATA => Ok(true),
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}

pub fn set_startup(is_enabled: bool) -> io::Result<()> {
    let command = if is_enabled {
        Some(startup_command(&std::env::current_exe()?)?)
    } else {
        None
    };
    let run = wide(RUN_KEY);
    let name = wide("MiraLibre");
    let result = match command {
        Some(command) => {
            let mut key = null_mut();
            unsafe {
                let status = RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    run.as_ptr(),
                    0,
                    null(),
                    0,
                    KEY_SET_VALUE,
                    null(),
                    &mut key,
                    null_mut(),
                );
                if status != ERROR_SUCCESS {
                    return Err(io::Error::from_raw_os_error(status as i32));
                }
                let count = size_of_val(command.as_slice()) as u32;
                let status = RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    command.as_ptr().cast(),
                    count,
                );
                RegCloseKey(key);
                status
            }
        }
        None => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr()) },
    };
    if result == ERROR_SUCCESS || (!is_enabled && result == ERROR_FILE_NOT_FOUND) {
        return Ok(());
    }
    Err(io::Error::from_raw_os_error(result as i32))
}

fn startup_command(exe: &Path) -> io::Result<Vec<u16>> {
    let mut command = OsString::from("\"");
    command.push(exe);
    command.push("\" ");
    command.push(BACKGROUND_ARGUMENT);
    let command = wide(command);
    if command.len() > MAX_STARTUP_UNITS + 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "ruta de arranque demasiado larga",
        ));
    }
    Ok(command)
}
const HOST_CLASS: &str = "MiraLibreRustDesktop";
const TRAY_ID: u32 = 1;
const ICON_RESOURCE_ID: usize = 1;
pub const MENU_OPEN: usize = 1;
pub const MENU_EXIT: usize = 2;
pub const SHOW_MENU: usize = 3;
pub const MSG_TRAY: u32 = WM_APP + 1;
pub const MSG_TASKBAR: u32 = WM_APP + 3;
const TRAY_CALLBACK: u32 = WM_APP + 4;
const TRAY_KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
pub fn tray_host() -> io::Result<HWND> {
    let message = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    TASKBAR_CREATED.store(message, Ordering::Relaxed);
    window(
        HOST_CLASS,
        "Mira Libre · Bandeja",
        WS_EX_TOOLWINDOW,
        Some(host_proc),
    )
}

pub fn tray_menu(host: HWND) -> usize {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor);
        AppendMenuW(
            menu,
            MF_STRING,
            MENU_OPEN,
            wide("Abrir Mira Libre").as_ptr(),
        );
        AppendMenuW(menu, MF_STRING, MENU_EXIT, wide("Salir").as_ptr());
        SetForegroundWindow(host);
        let result = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            cursor.x,
            cursor.y,
            0,
            host,
            null(),
        ) as usize;
        PostMessageW(host, WM_NULL, 0, 0);
        DestroyMenu(menu);
        result
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) {
            PostMessageW(hwnd, MSG_TASKBAR, 0, 0);
            return 0;
        }
        if msg == TRAY_CALLBACK {
            let event = lp as u16 as u32;
            let action = match event {
                WM_LBUTTONUP | TRAY_KEY_SELECT => MENU_OPEN,
                WM_RBUTTONUP | WM_CONTEXTMENU => SHOW_MENU,
                _ => return 0,
            };
            PostMessageW(hwnd, MSG_TRAY, action, 0);
            return 0;
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

pub fn tray_info(host: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: host,
        uID: TRAY_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: TRAY_CALLBACK,
        Anonymous: NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        },
        hIcon: unsafe {
            LoadImageW(
                GetModuleHandleW(null()),
                std::ptr::without_provenance(ICON_RESOURCE_ID),
                IMAGE_ICON,
                0,
                0,
                LR_SHARED | LR_DEFAULTSIZE,
            )
        },
        ..Default::default()
    };
    if data.hIcon.is_null() {
        data.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
    }
    let tooltip = wide("Mira Libre");
    data.szTip[..tooltip.len()].copy_from_slice(&tooltip);
    data
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inicia_en_bandeja_con_rutas_que_contienen_espacios_y_unicode() {
        let path = Path::new(r"G:\Una carpeta\Mira Líbre.exe");
        let command = startup_command(path).unwrap();
        assert_eq!(
            String::from_utf16_lossy(&command[..command.len() - 1]),
            format!("\"{}\" --background", path.display())
        );
        assert_eq!(command.last(), Some(&0));
        assert!(startup_command(Path::new(&"a".repeat(MAX_STARTUP_UNITS))).is_err());
    }
}
