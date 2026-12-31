#[cfg(windows)]
pub mod imp {
    use crate::state::SharedState;
    use std::ffi::OsStr;
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW,
        PostQuitMessage, RegisterClassW, SetForegroundWindow, TrackPopupMenu, TranslateMessage,
        CW_USEDEFAULT, IDI_APPLICATION, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG,
        TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_DESTROY,
        WM_RBUTTONUP, WM_LBUTTONDBLCLK, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };

    const WM_TRAYICON: u32 = WM_APP + 1;
    const ID_OPEN: usize = 1001;
    const ID_PAUSE: usize = 1002;
    const ID_QUIT: usize = 1003;

    static mut GLOBAL_STATE: *const SharedState = std::ptr::null();

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(once(0)).collect()
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAYICON => {
                let event = (lparam & 0xFFFF) as u32;
                if event == WM_LBUTTONDBLCLK {
                    if !GLOBAL_STATE.is_null() {
                        let st = &*GLOBAL_STATE;
                        let port = st.ui_port.load(Ordering::Relaxed);
                        let _ = open::that(format!("http://127.0.0.1:{port}"));
                    }
                    return 0;
                }
                if event == WM_RBUTTONUP {
                    let hmenu = CreatePopupMenu();
                    let paused = if !GLOBAL_STATE.is_null() {
                        let st = &*GLOBAL_STATE;
                        st.config.lock().map(|c| c.paused).unwrap_or(false)
                    } else {
                        false
                    };

                    let open_txt = to_wide("Open Dashboard");
                    let pause_txt = to_wide("Pause Watching");
                    let quit_txt = to_wide("Quit ClipDrop");

                    AppendMenuW(hmenu, MF_STRING, ID_OPEN, open_txt.as_ptr());
                    let pause_flags = if paused {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    };
                    AppendMenuW(hmenu, pause_flags, ID_PAUSE, pause_txt.as_ptr());
                    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
                    AppendMenuW(hmenu, MF_STRING, ID_QUIT, quit_txt.as_ptr());

                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    SetForegroundWindow(hwnd);
                    TrackPopupMenu(
                        hmenu,
                        TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RIGHTBUTTON,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        std::ptr::null(),
                    );
                    DestroyMenu(hmenu);
                    return 0;
                }
            }
            WM_COMMAND => {
                let id = wparam & 0xFFFF;
                if !GLOBAL_STATE.is_null() {
                    let st = &*GLOBAL_STATE;
                    match id {
                        ID_OPEN => {
                            let port = st.ui_port.load(Ordering::Relaxed);
                            let _ = open::that(format!("http://127.0.0.1:{port}"));
                        }
                        ID_PAUSE => {
                            if let Ok(mut cfg) = st.config.lock() {
                                cfg.paused = !cfg.paused;
                                let _ = cfg.save();
                            }
                        }
                        ID_QUIT => {
                            st.should_quit.store(true, Ordering::Relaxed);
                            DestroyWindow(hwnd);
                        }
                        _ => {}
                    }
                }
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run_tray(state: Arc<SharedState>) {
        unsafe {
            GLOBAL_STATE = Arc::as_ptr(&state);

            let hinstance = GetModuleHandleW(std::ptr::null());
            let class_name = to_wide("ClipDropTrayWindowClass");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let window_title = to_wide("ClipDrop");
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                window_title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            );

            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAYICON;
            nid.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);

            let tip = to_wide("ClipDrop — Streaming clips to Android");
            let copy_len = tip.len().min(nid.szTip.len());
            nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

            Shell_NotifyIconW(NIM_ADD, &nid);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            Shell_NotifyIconW(NIM_DELETE, &nid);
            GLOBAL_STATE = std::ptr::null();
        }
    }
}

#[cfg(not(windows))]
pub mod imp {
    use crate::state::SharedState;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    use std::time::Duration;

    pub fn run_tray(state: Arc<SharedState>) {
        while !state.should_quit.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

pub use imp::run_tray;
