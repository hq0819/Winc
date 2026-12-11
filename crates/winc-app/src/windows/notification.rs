//! 屏幕右上角的 Agent 完成通知：一个无边框置顶小窗口。
//!
//! Windows 的系统 Toast 只能显示在右下角，位置由系统决定。这里自己画一个窗口，固定在工作区
//! 右上角，点击后回到对应的 Agent 会话，几秒后自动消失。

// 窗口过程与 GDI 调用；每个 `unsafe` 块都有 `// SAFETY:` 说明。
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CALCRECT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE,
    DT_WORD_ELLIPSIS, DT_WORDBREAK, DeleteObject, DrawTextW, Ellipse, EndPaint, FF_DONTCARE,
    FillRect, FrameRect, GetDC, GetStockObject, HBRUSH, HFONT, NULL_PEN, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AW_BLEND, AnimateWindow, CreateWindowExW, DI_NORMAL, DefWindowProcW, DestroyIcon,
    DestroyWindow, DispatchMessageW, DrawIconEx, GWLP_USERDATA, GetClientRect, GetMessageW,
    GetWindowLongPtrW, HICON, IDC_ARROW, IDC_HAND, KillTimer, LoadCursorW, MSG, PostMessageW,
    PostQuitMessage, RegisterClassW, SPI_GETWORKAREA, SW_SHOWNOACTIVATE, SetCursor, SetTimer,
    SetWindowLongPtrW, ShowWindow, SystemParametersInfoW, TranslateMessage, WM_CLOSE, WM_DESTROY,
    WM_ERASEBKGND, WM_LBUTTONUP, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::app::UserEvent;
use crate::app::agent::AgentNotification;
use crate::winc::WindowProxy;

/// 通知在屏幕上停留的时间。
const VISIBLE: Duration = Duration::from_secs(6);
/// 通知窗口的逻辑尺寸；高度至少这么高，正文更长时按行数加高。
const WIDTH: f32 = 360.0;
const HEIGHT: f32 = 84.0;
/// 正文一行的高度（逻辑像素）和最多显示的行数；超出时最后一行用省略号。
const BODY_LINE: f32 = 17.0;
const MAX_BODY_LINES: i32 = 5;
/// 距工作区边缘的间距（逻辑像素）。
const MARGIN: f32 = 16.0;
/// 卡片内边距（逻辑像素）。
const PAD: f32 = 14.0;
/// 左侧应用图标的尺寸和与文字的间距（逻辑像素）。
const ICON: f32 = 18.0;
const ICON_GAP: f32 = 10.0;

/// 通知卡片的颜色，取自当前主题。
#[derive(Clone, Copy)]
pub struct NotificationStyle {
    pub background: cpui_render::Color,
    pub border: cpui_render::Color,
    pub title: cpui_render::Color,
    pub body: cpui_render::Color,
    pub accent: cpui_render::Color,
}

/// 当前显示的窗口；新通知替换旧通知。
static CURRENT: AtomicIsize = AtomicIsize::new(0);

/// 在屏幕右上角显示一条通知；点击后回到对应的会话。
pub fn show_notification(
    title: &str,
    body: &str,
    style: NotificationStyle,
    proxy: WindowProxy,
    notice: AgentNotification,
) {
    let title = title.to_owned();
    let body = body.to_owned();
    let _ = std::thread::Builder::new()
        .name("winc-notification".to_owned())
        .spawn(move || run(&title, &body, style, proxy, notice));
}

struct State {
    title: Vec<u16>,
    body: Vec<u16>,
    proxy: WindowProxy,
    notice: AgentNotification,
    title_font: HFONT,
    body_font: HFONT,
    background: HBRUSH,
    border: HBRUSH,
    accent: HBRUSH,
    icon: HICON,
    title_color: COLORREF,
    body_color: COLORREF,
}

fn run(
    title: &str,
    body: &str,
    style: NotificationStyle,
    proxy: WindowProxy,
    notice: AgentNotification,
) {
    let scale = (dpi() as f32 / 96.0).max(1.0);
    let width = (WIDTH * scale).round() as i32;

    let class_name: Vec<u16> = "WincNotification\0".encode_utf16().collect();
    let face: Vec<u16> = "Microsoft YaHei UI\0".encode_utf16().collect();
    // SAFETY: 只取本模块的实例句柄；空名字表示当前进程。
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };
    // SAFETY: 类名和窗口过程在进程内有效；重复注册同类名时返回 0，已有注册可直接使用。
    unsafe { RegisterClassW(&class) };

    // SAFETY: 字体、画刷都由本线程创建，窗口销毁时统一释放。
    let (title_font, body_font, background, border, accent) = unsafe {
        (
            CreateFontW(
                -((14.0 * scale).round() as i32),
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            ),
            CreateFontW(
                -((12.5 * scale).round() as i32),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            ),
            CreateSolidBrush(colorref(style.background)),
            CreateSolidBrush(colorref(style.border)),
            CreateSolidBrush(colorref(style.accent)),
        )
    };

    // 按正文折行后的行数决定窗口高度：默认两行的高度，最多 `MAX_BODY_LINES` 行，超出时末行省略。
    let pad = (PAD * scale).round() as i32;
    let title_h = (20.0 * scale).round() as i32;
    let gap = (5.0 * scale).round() as i32;
    let line_h = (BODY_LINE * scale).round() as i32;
    let icon_size = (ICON * scale).round() as i32;
    let body: Vec<u16> = body.encode_utf16().chain([0]).collect();
    let body_w = width - pad - (pad + icon_size + (ICON_GAP * scale).round() as i32);
    let lines = unsafe { wrapped_lines(&body, body_font, body_w, line_h) }.clamp(1, MAX_BODY_LINES);
    let height = (pad + title_h + gap + lines * line_h + pad).max((HEIGHT * scale).round() as i32);
    let (x, y) = top_right(width, scale);

    let state = Box::new(State {
        title: title.encode_utf16().chain([0]).collect(),
        body,
        proxy,
        notice,
        title_font,
        body_font,
        background,
        border,
        accent,
        icon: load_icon(),
        title_color: colorref(style.title),
        body_color: colorref(style.body),
    });

    // SAFETY: 窗口过程只在本线程的消息循环中运行；`state` 在窗口销毁前一直有效。
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            hinstance,
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        unsafe {
            DeleteObject(title_font as _);
            DeleteObject(body_font as _);
            DeleteObject(background as _);
            DeleteObject(border as _);
            DeleteObject(accent as _);
            if !state.icon.is_null() {
                DestroyIcon(state.icon);
            }
        }
        return;
    }
    let state = Box::into_raw(state);
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize) };

    // 替换正在显示的通知，避免叠在一起。
    let previous = CURRENT.swap(hwnd as isize, Ordering::SeqCst);
    if previous != 0 && previous != hwnd as isize {
        unsafe { PostMessageW(previous as HWND, WM_CLOSE, 0, 0) };
    }

    // 圆角与淡入；旧系统上失败时保持直角。去掉 DWM 默认的强调色边框。
    let rounded = DWMWCP_ROUND;
    let no_border = DWMWA_COLOR_NONE;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const rounded).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&raw const no_border).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        );
        AnimateWindow(hwnd, 160, AW_BLEND);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, 1, VISIBLE.as_millis() as u32, None);
    }

    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: 标准消息循环；`message` 是有效的栈变量。
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn dpi() -> u32 {
    // SAFETY: 没有参数；只读取系统 DPI。
    unsafe { GetDpiForSystem() }.max(96)
}

/// 返回正文按 `width` 折行后的行数；测量失败时按三行处理。
unsafe fn wrapped_lines(text: &[u16], font: HFONT, width: i32, line_h: i32) -> i32 {
    // SAFETY: 屏幕 DC 在本次测量后立即释放；字体在窗口销毁前一直有效。
    let hdc = unsafe { GetDC(null_mut()) };
    if hdc.is_null() {
        return 3;
    }
    let old = unsafe { SelectObject(hdc, font as _) };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: 0,
    };
    // SAFETY: `text` 以 NUL 结尾；`rect` 是有效的栈变量，只用来量高度。
    unsafe {
        DrawTextW(
            hdc,
            text.as_ptr(),
            -1,
            &mut rect,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(hdc, old);
        ReleaseDC(null_mut(), hdc);
    }
    (((rect.bottom - rect.top) as f32 / line_h as f32).ceil() as i32).max(1)
}

/// 从本程序的可执行文件取应用图标；取不到时返回空，绘制时退回主题色圆点。
fn load_icon() -> HICON {
    let Ok(exe) = std::env::current_exe() else {
        return null_mut();
    };
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    let mut large: HICON = null_mut();
    let mut small: HICON = null_mut();
    // SAFETY: 路径以 NUL 结尾；返回的图标由调用方负责释放。
    let count = unsafe { ExtractIconExW(path.as_ptr(), 0, &mut large, &mut small, 1) };
    if count == 0 {
        return null_mut();
    }
    if large.is_null() {
        return small;
    }
    if !small.is_null() {
        // SAFETY: `small` 是本函数刚取得的图标；只保留大图标，绘制时缩放。
        unsafe { DestroyIcon(small) };
    }
    large
}

/// 工作区右上角的位置（物理像素）。
fn top_right(width: i32, scale: f32) -> (i32, i32) {
    let mut work: RECT = unsafe { std::mem::zeroed() };
    // SAFETY: 向 `work` 写入工作区矩形；`work` 是有效的栈变量。
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) };
    if ok == 0 {
        work = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
    }
    let margin = (MARGIN * scale).round() as i32;
    (work.right - width - margin, work.top + margin)
}

fn colorref(color: cpui_render::Color) -> COLORREF {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
    channel(color.r) | (channel(color.g) << 8) | (channel(color.b) << 16)
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            // SAFETY: 窗口在这次调用期间有效；状态指针在创建时写入，销毁前一直有效。
            unsafe { paint(hwnd) };
            0
        }
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            // SAFETY: 加载系统手形光标，不持有资源。
            unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
            1
        }
        WM_LBUTTONUP => {
            if let Some(state) = unsafe { state(hwnd) } {
                let _ = state
                    .proxy
                    .send_event(UserEvent::AgentNotification(state.notice.clone()));
            }
            // SAFETY: 窗口在消息循环中，可以销毁。
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_TIMER => {
            // SAFETY: 同上；自动消失。
            unsafe {
                KillTimer(hwnd, 1);
                DestroyWindow(hwnd);
            }
            0
        }
        WM_CLOSE => {
            // SAFETY: 同上；被更新的通知替换时关闭。
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            let current = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
            if !current.is_null() {
                CURRENT
                    .compare_exchange(hwnd as isize, 0, Ordering::SeqCst, Ordering::SeqCst)
                    .ok();
                // SAFETY: 指针由 `Box::into_raw` 创建，只在这里收回一次。
                let state = unsafe { Box::from_raw(current) };
                unsafe {
                    DeleteObject(state.title_font as _);
                    DeleteObject(state.body_font as _);
                    DeleteObject(state.background as _);
                    DeleteObject(state.border as _);
                    DeleteObject(state.accent as _);
                    if !state.icon.is_null() {
                        DestroyIcon(state.icon);
                    }
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
                drop(state);
            }
            // SAFETY: 窗口销毁后结束本线程的消息循环。
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

unsafe fn state(hwnd: HWND) -> Option<&'static State> {
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    // SAFETY: 指针在窗口创建时写入，销毁时清空；生命周期覆盖窗口的绘制和点击消息。
    (!pointer.is_null()).then(|| unsafe { &*pointer })
}

unsafe fn paint(hwnd: HWND) {
    let Some(state) = (unsafe { state(hwnd) }) else {
        return;
    };
    // SAFETY: 标准绘制流程；`ps` 是有效的栈变量。
    let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_null() {
        return;
    }
    let scale = dpi() as f32 / 96.0;
    let mut client: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetClientRect(hwnd, &mut client) };
    // SAFETY: 画刷、字体和 DC 都在本次绘制期间有效。
    unsafe {
        FillRect(hdc, &client, state.background);
        FrameRect(hdc, &client, state.border);
        SetBkMode(hdc, TRANSPARENT as i32);
    }
    let pad = (PAD * scale).round() as i32;
    let icon_size = (ICON * scale).round() as i32;
    let title_top = pad;
    let title_height = (20.0 * scale).round() as i32;
    let title_bottom = pad + title_height;
    let icon_top = pad + (title_height - icon_size).max(0) / 2;
    unsafe {
        if !state.icon.is_null() {
            DrawIconEx(
                hdc,
                pad,
                icon_top,
                state.icon,
                icon_size,
                icon_size,
                0,
                null_mut(),
                DI_NORMAL,
            );
        } else {
            // 取不到应用图标时用主题色圆点占位。
            let dot = (8.0 * scale).round() as i32;
            let dot_x = pad + (icon_size - dot).max(0) / 2;
            let dot_y = icon_top + (icon_size - dot).max(0) / 2;
            SelectObject(hdc, GetStockObject(NULL_PEN));
            SelectObject(hdc, state.accent);
            Ellipse(hdc, dot_x, dot_y, dot_x + dot, dot_y + dot);
        }
    }
    let left = pad + icon_size + (ICON_GAP * scale).round() as i32;
    let right = client.right - pad;
    let mut title_rect = RECT {
        left,
        top: title_top,
        right,
        bottom: title_bottom,
    };
    unsafe {
        SelectObject(hdc, state.title_font as _);
        SetTextColor(hdc, state.title_color);
        DrawTextW(
            hdc,
            state.title.as_ptr(),
            -1,
            &mut title_rect,
            DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }
    let mut body_rect = RECT {
        left,
        top: title_bottom + (5.0 * scale).round() as i32,
        right,
        bottom: client.bottom - pad,
    };
    unsafe {
        SelectObject(hdc, state.body_font as _);
        SetTextColor(hdc, state.body_color);
        DrawTextW(
            hdc,
            state.body.as_ptr(),
            -1,
            &mut body_rect,
            DT_WORDBREAK | DT_WORD_ELLIPSIS | DT_NOPREFIX,
        );
        EndPaint(hwnd, &ps);
    }
}
