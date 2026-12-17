#[cfg(target_os = "windows")]
mod imp {
    use std::path::PathBuf;
    use std::process::Child;
    use std::ptr::{null, null_mut};
    use std::sync::{Arc, RwLock};
    use std::time::{Duration, Instant};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, FindWindowW, GetMessageW, KillTimer, PostQuitMessage,
        SetForegroundWindow, SetTimer, ShowWindow, TranslateMessage, MSG, SW_RESTORE, WM_TIMER,
    };

    pub const WINDOW_TITLE: &str = "MiniDrop 文件传输助手";

    pub fn open_browser(url: &str) {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }

    pub fn open_folder(path: &PathBuf) {
        let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
    }

    pub fn focus_existing_ui_window() -> bool {
        let wide: Vec<u16> = WINDOW_TITLE
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let hwnd = FindWindowW(null(), wide.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return true;
            }
        }
        false
    }

    fn find_winui_exe() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let exe_dir = exe.parent()?;

        let beside = exe_dir.join("MiniDrop.UI.exe");
        if beside.is_file() {
            return Some(beside);
        }

        // Dev layout fallback: pc-rust/target/release/minidrop.exe -> ../../.. -> MiniDrop/pc-winui/...
        let dev_release = exe_dir
            .join("..")
            .join("..")
            .join("..")
            .join("pc-winui")
            .join("bin")
            .join("x64")
            .join("Release")
            .join("net8.0-windows10.0.22621.0")
            .join("win-x64")
            .join("MiniDrop.UI.exe");
        if dev_release.is_file() {
            return Some(dev_release);
        }

        None
    }

    pub fn launch_or_focus_ui_standalone(http_port: u16) {
        if focus_existing_ui_window() {
            return;
        }
        if let Some(ui_exe) = find_winui_exe() {
            let _ = std::process::Command::new(ui_exe)
                .args(["--port", &http_port.to_string()])
                .spawn();
        } else {
            open_browser(&format!("http://127.0.0.1:{http_port}"));
        }
    }

    fn spawn_or_focus_ui(
        http_port: u16,
        ui_child: &mut Option<Child>,
        last_spawn: &mut Option<Instant>,
    ) {
        if let Some(child) = ui_child.as_mut() {
            if let Ok(None) = child.try_wait() {
                focus_existing_ui_window();
                return;
            }
        }
        if focus_existing_ui_window() {
            return;
        }
        if let Some(prev) = last_spawn {
            if prev.elapsed() < Duration::from_millis(1200) {
                return;
            }
        }
        if let Some(ui_exe) = find_winui_exe() {
            if let Ok(child) = std::process::Command::new(ui_exe)
                .args(["--port", &http_port.to_string()])
                .spawn()
            {
                *ui_child = Some(child);
                *last_spawn = Some(Instant::now());
            }
        } else {
            open_browser(&format!("http://127.0.0.1:{http_port}"));
            *last_spawn = Some(Instant::now());
        }
    }

    const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/tray_icon_64.rgba");

    fn build_tray_icon() -> Result<Icon, tray_icon::BadIcon> {
        Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), 64, 64)
    }

    pub fn run_tray_loop(
        http_port: u16,
        received_dir: Arc<RwLock<PathBuf>>,
        pin: String,
        auto_open_ui: bool,
    ) {
        let url = format!("http://127.0.0.1:{http_port}");
        let open_ui_item = MenuItem::new("打开 MiniDrop 客户端", true, None);
        let open_web_item = MenuItem::new("在浏览器打开 (WebUI)", true, None);
        let open_dir_item = MenuItem::new("打开接收文件夹", true, None);
        let quit_item = MenuItem::new("退出 MiniDrop", true, None);

        let menu = Menu::new();
        let _ = menu.append(&open_ui_item);
        let _ = menu.append(&open_web_item);
        let _ = menu.append(&open_dir_item);
        let _ = menu.append(&quit_item);

        let icon = build_tray_icon().expect("valid tray icon RGBA");
        let tooltip = format!("MiniDrop 文件传输助手 (端口 {http_port}, PIN {pin})");
        let _tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(tooltip)
            .with_icon(icon)
            .build()
            .expect("failed to create Windows tray icon");

        let open_ui_id = open_ui_item.id().clone();
        let open_web_id = open_web_item.id().clone();
        let open_dir_id = open_dir_item.id().clone();
        let quit_id = quit_item.id().clone();

        let mut ui_child: Option<Child> = None;
        let mut last_spawn: Option<Instant> = None;
        if auto_open_ui {
            spawn_or_focus_ui(http_port, &mut ui_child, &mut last_spawn);
        }

        unsafe {
            let timer_id = SetTimer(null_mut(), 1, 100, None);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);

                if msg.message == WM_TIMER {
                    while let Ok(event) = MenuEvent::receiver().try_recv() {
                        if event.id == open_ui_id {
                            spawn_or_focus_ui(http_port, &mut ui_child, &mut last_spawn);
                        } else if event.id == open_web_id {
                            open_browser(&url);
                        } else if event.id == open_dir_id {
                            if let Ok(dir) = received_dir.read() {
                                open_folder(&dir);
                            }
                        } else if event.id == quit_id {
                            if let Some(child) = ui_child.as_mut() {
                                let _ = child.kill();
                            }
                            PostQuitMessage(0);
                        }
                    }

                    while let Ok(tray_ev) = TrayIconEvent::receiver().try_recv() {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = tray_ev
                        {
                            spawn_or_focus_ui(http_port, &mut ui_child, &mut last_spawn);
                        }
                    }
                }
            }
            if timer_id != 0 {
                KillTimer(null_mut(), timer_id);
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use imp::{focus_existing_ui_window, launch_or_focus_ui_standalone, open_browser, run_tray_loop};

#[cfg(not(target_os = "windows"))]
pub fn open_browser(_url: &str) {}

#[cfg(not(target_os = "windows"))]
pub fn focus_existing_ui_window() -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub fn launch_or_focus_ui_standalone(_http_port: u16) {}

#[cfg(not(target_os = "windows"))]
pub fn run_tray_loop(
    _http_port: u16,
    _received_dir: std::sync::Arc<std::sync::RwLock<std::path::PathBuf>>,
    _pin: String,
    _auto_open_ui: bool,
) {
}
