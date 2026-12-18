use super::*;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};

const CALLBACK: u32 = WM_APP + 41;
pub(super) const ACTION: u32 = WM_APP + 42;
pub(super) const SETTINGS: usize = 1;
pub(super) const PAUSE: usize = 2;
pub(super) const EXIT: usize = 3;

pub(super) unsafe fn icon(hwnd: HWND, add: bool) {
    let mut data: NOTIFYICONDATAW = zeroed();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    if !add {
        Shell_NotifyIconW(NIM_DELETE, &data);
        return;
    }
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = CALLBACK;
    let tip = wide("khoai-fish");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    if let Ok(exe) = std::env::current_exe() {
        let path = wide_path(&exe.with_file_name("khoai-fish.ico"));
        data.hIcon = LoadImageW(
            null_mut(),
            path.as_ptr(),
            IMAGE_ICON,
            0,
            0,
            LR_LOADFROMFILE | LR_DEFAULTSIZE,
        );
    }
    let owned = !data.hIcon.is_null();
    if !owned {
        data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
        eprintln!("khoai-fish: tray registration failed");
    }
    if owned {
        DestroyIcon(data.hIcon);
    }
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32, event: isize) -> bool {
    // Explorer broadcasts this after a restart, including at Windows sign-in.
    static CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    if msg >= 0xc000
        && msg == *CREATED.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()))
    {
        icon(hwnd, true);
        return true;
    }
    if msg != CALLBACK {
        return false;
    }
    match event as u32 {
        WM_LBUTTONUP => {
            PostMessageW(hwnd, ACTION, SETTINGS, 0);
        }
        WM_RBUTTONUP => {
            PostMessageW(hwnd, ACTION, 0, 0);
        }
        _ => {}
    }
    true
}

pub(super) unsafe fn menu(hwnd: HWND, paused: bool, vi: bool) -> usize {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    let labels = if vi {
        [
            "Cài đặt",
            if paused {
                "Tiếp tục"
            } else {
                "Tạm dừng"
            },
            "Thoát",
        ]
    } else {
        ["Settings", if paused { "Resume" } else { "Pause" }, "Exit"]
    };
    for (id, label) in [SETTINGS, PAUSE, EXIT].into_iter().zip(labels) {
        AppendMenuW(menu, MF_STRING, id, wide(label).as_ptr());
    }
    let mut point: POINT = zeroed();
    GetCursorPos(&mut point);
    SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    command as usize
}

pub(super) fn open_settings() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let ui = exe.with_file_name("khoai-fish-ui.exe");
    std::process::Command::new(if ui.is_file() { ui } else { exe }).spawn()?;
    Ok(())
}
