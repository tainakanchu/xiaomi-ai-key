//! Xiaomi Book Pro の AI ボタン (vk=0x16 / sc=0xF2) を捕まえてアプリ (デフォルトは Claude デスクトップ) を
//! 前面に出す / 最小化するトグル常駐ツール。設定は config.rs を参照。
//! 外部クレート無し、Win32 API を直接叩く。
#![windows_subsystem = "windows"]
// HWND / HANDLE / BOOL は Win32 API の型名に合わせる
#![allow(clippy::upper_case_acronyms)]

mod config;

use config::Config;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;

type HWND = *mut c_void;
type HANDLE = *mut c_void;
type BOOL = i32;
type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;
type EnumProc = unsafe extern "system" fn(HWND, isize) -> BOOL;

#[repr(C)]
struct KbdLLHookStruct {
    vk: u32,
    scan: u32,
    flags: u32,
    time: u32,
    extra: usize,
}

#[repr(C)]
struct Msg {
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: [i32; 2],
    private: u32,
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(id: i32, f: HookProc, hmod: HANDLE, tid: u32) -> HANDLE;
    fn CallNextHookEx(h: HANDLE, code: i32, wp: usize, lp: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: HWND, min: u32, max: u32) -> BOOL;
    fn PostThreadMessageW(tid: u32, msg: u32, wp: usize, lp: isize) -> BOOL;
    fn EnumWindows(f: EnumProc, lp: isize) -> BOOL;
    fn IsWindowVisible(h: HWND) -> BOOL;
    fn IsIconic(h: HWND) -> BOOL;
    fn GetWindow(h: HWND, cmd: u32) -> HWND;
    fn GetWindowTextLengthW(h: HWND) -> i32;
    fn GetWindowThreadProcessId(h: HWND, pid: *mut u32) -> u32;
    fn ShowWindow(h: HWND, cmd: i32) -> BOOL;
    fn SetForegroundWindow(h: HWND) -> BOOL;
    fn BringWindowToTop(h: HWND) -> BOOL;
    fn GetForegroundWindow() -> HWND;
    fn AttachThreadInput(a: u32, b: u32, attach: BOOL) -> BOOL;
    fn GetAncestor(h: HWND, flags: u32) -> HWND;
    fn IsWindow(h: HWND) -> BOOL;
    fn MessageBoxW(h: HWND, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HANDLE;
    fn GetCurrentThreadId() -> u32;
    fn GetTickCount64() -> u64;
    fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    fn QueryFullProcessImageNameW(h: HANDLE, flags: u32, buf: *mut u16, len: *mut u32) -> BOOL;
    fn CloseHandle(h: HANDLE) -> BOOL;
    fn CreateMutexW(attr: *mut c_void, owner: BOOL, name: *const u16) -> HANDLE;
    fn GetLastError() -> u32;
}

const WH_KEYBOARD_LL: i32 = 13;
const WM_KEYDOWN: usize = 0x100;
const WM_SYSKEYDOWN: usize = 0x104;
const WM_APP: u32 = 0x8000;
const GW_OWNER: u32 = 4;
const SW_RESTORE: i32 = 9;
const SW_MINIMIZE: i32 = 6;
const GA_ROOTOWNER: u32 = 3;
const MB_ICONWARNING: u32 = 0x30;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const ERROR_ALREADY_EXISTS: u32 = 183;

static CONFIG: OnceLock<Config> = OnceLock::new();
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
static LAST_EVENT: AtomicU64 = AtomicU64::new(0);
/// Claude を呼び出す直前に前面だったウィンドウ (トグルで戻る先)
static PREV_WINDOW: AtomicIsize = AtomicIsize::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe extern "system" fn hook_proc(code: i32, wp: usize, lp: isize) -> isize {
    if code >= 0 {
        let k = &*(lp as *const KbdLLHookStruct);
        let c = cfg();
        if k.vk == c.vk && (c.scan == 0 || k.scan == c.scan) {
            if wp == WM_KEYDOWN || wp == WM_SYSKEYDOWN {
                // AI ボタンは 1 回押すと keydown が ~100ms 間隔で 2 回来るのでまとめる
                let now = GetTickCount64();
                let prev = LAST_EVENT.swap(now, Ordering::Relaxed);
                if now.wrapping_sub(prev) > c.debounce_ms {
                    // フック内で重い処理をすると Windows にフックを外されるので、メインループに投げる
                    PostThreadMessageW(MAIN_THREAD.load(Ordering::Relaxed), WM_APP, 0, 0);
                }
            }
            return 1; // 元のキーとしては流さない (AI ボタンなら IME に行かない)
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

fn cfg() -> &'static Config {
    CONFIG.get_or_init(Config::load)
}

unsafe fn process_path(pid: u32) -> Option<String> {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(h);
    (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

unsafe extern "system" fn enum_proc(h: HWND, lp: isize) -> BOOL {
    if IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() || GetWindowTextLengthW(h) == 0 {
        return 1;
    }
    if is_target_window(h) {
        *(lp as *mut HWND) = h;
        return 0; // 見つかったので列挙終了
    }
    1
}

/// ウィンドウが設定した対象アプリ (デフォルトは Squirrel 版 Claude の claude.exe) のものか
unsafe fn is_target_window(h: HWND) -> bool {
    if h.is_null() {
        return false;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, &mut pid);
    process_path(pid).is_some_and(|path| cfg().matches(&path))
}

unsafe fn find_target_window() -> Option<HWND> {
    let mut found: HWND = null_mut();
    EnumWindows(enum_proc, &mut found as *mut HWND as isize);
    (!found.is_null()).then_some(found)
}

unsafe fn bring_to_front(h: HWND) -> bool {
    if IsIconic(h) != 0 {
        ShowWindow(h, SW_RESTORE);
    }
    // フォアグラウンドロック回避: 今のフォアグラウンドスレッドに一時的に入力をアタッチする
    let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), null_mut());
    let me = GetCurrentThreadId();
    let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, 1) != 0;
    BringWindowToTop(h);
    SetForegroundWindow(h);
    if attached {
        AttachThreadInput(me, fg_thread, 0);
    }
    GetForegroundWindow() == h
}

fn launch_target() {
    // 起動済みでトレイに隠れていても、Electron 系なら single-instance で既存ウィンドウが前に出る
    let _ = std::process::Command::new(&cfg().exe).spawn();
}

fn on_button() {
    unsafe {
        // トグル: 対象アプリが前面なら最小化して、呼び出す直前のウィンドウに戻る
        // (最小化済みのウィンドウが「前面」扱いで残ることがあるので IsIconic も見る)
        let fg = GetForegroundWindow();
        let fg_is_target = is_target_window(fg);
        let root = GetAncestor(fg, GA_ROOTOWNER);
        if cfg().toggle && fg_is_target && IsIconic(root) == 0 {
            ShowWindow(root, SW_MINIMIZE);
            let prev = PREV_WINDOW.swap(0, Ordering::Relaxed) as HWND;
            if !prev.is_null() && IsWindow(prev) != 0 && IsIconic(prev) == 0 {
                bring_to_front(prev);
            }
            return;
        }
        if !fg_is_target {
            PREV_WINDOW.store(fg as isize, Ordering::Relaxed);
        }
        match find_target_window() {
            Some(h) if bring_to_front(h) => {}
            _ => launch_target(), // 未起動 / トレイに隠れてる / 前面化失敗
        }
    }
}

fn main() {
    unsafe {
        let name = wide(r"Local\xiaomi-ai-key");
        let _mutex = CreateMutexW(null_mut(), 1, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return; // 二重起動しない
        }

        let c = cfg();
        if !c.warnings.is_empty() {
            let path = Config::path().map(|p| p.display().to_string()).unwrap_or_default();
            let text = wide(&format!("{path}\n\n{}\n\n読めなかった行はデフォルト値で動きます。", c.warnings.join("\n")));
            let title = wide("xiaomi-ai-key: 設定ファイルの警告");
            MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONWARNING);
        }

        MAIN_THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, hook_proc, GetModuleHandleW(null_mut()), 0);
        if hook.is_null() {
            return;
        }

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd.is_null() && msg.message == WM_APP {
                on_button();
            }
        }
    }
}
