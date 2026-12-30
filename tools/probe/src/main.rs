//! Starts an application, reports when its window becomes visible, and measures the memory of
//! its whole process tree on request. Same instrument for Electron and Tauri.
//! stdin: "mem" prints a sample, "picture <file.bmp>" saves what the window shows, "uia <limit>" prints what UI Automation gives to a screen reader, "answer <n>" picks the n-th button of an open question, "file-dialog" tells what the open file dialog of Windows offers, "file-dialog filter <n>", "file-dialog name <text>" (then its Open button), "file-dialog picture <file.bmp>" and "file-dialog cancel" use it, "dialogs" counts the open ones, "click <x> <y>" presses the left button there in the window, "rclick" the right one, "hover" only moves there, "drag <x> <y> <x> <y>..." holds the left button along the way, "size <w> <h>" changes the window, "size max" maximizes it, "kill" ends the tree, "close" sends WM_CLOSE and waits for the tree to exit.
mod uia;

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};
use windows_sys::Win32::System::Environment::GetCommandLineW;
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::StationsAndDesktops::CreateDesktopW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetKeyboardState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64() * 1000.0
}

/// (pid, parent, executable) for every process.
fn processes() -> Vec<(u32, u32, String)> {
    let mut list = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            list.push((entry.th32ProcessID, entry.th32ParentProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    list
}

/// Messages to this window only, as Windows sends them: no input reaches the desktop. The window's own key state says the
/// button is held, as with a real mouse: without it Windows ends at once the move that a press on the title bar starts,
/// and a click that a person would lose looks good. Returns the part of the window and whether that move began.
fn mouse(window: HWND, path: &[(i32, i32)], button: Option<bool>) -> (u32, bool) {
    let pack = |x: i32, y: i32| ((y as u32) << 16 | (x as u32 & 0xffff)) as LPARAM;
    let pause = || std::thread::sleep(Duration::from_millis(60));
    unsafe {
        let info = |thread| {
            let mut info: GUITHREADINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            GetGUIThreadInfo(thread, &mut info);
            info
        };
        let owner = GetWindowThreadProcessId(window, std::ptr::null_mut());
        // The three messages of one kind: for the inside of the window, and for its frame.
        let send = |(x, y): (i32, i32), inside: u32, frame: u32, held: usize| {
            let mut point = POINT { x, y };
            ClientToScreen(window, &mut point);
            let hit = SendMessageW(window, WM_NCHITTEST, 0, pack(point.x, point.y)) as u32;
            // A window that took the mouse gets everything as its inside.
            if hit == HTCLIENT || !info(owner).hwndCapture.is_null() {
                PostMessageW(window, inside, held, pack(x, y));
            } else {
                PostMessageW(window, frame, hit as usize, pack(point.x, point.y));
            }
            pause();
            hit
        };
        let start = path[0];
        let hit = send(start, WM_MOUSEMOVE, WM_NCMOUSEMOVE, 0);
        let Some(right) = button else { return (hit, false) };
        let (key, held) = if right { (VK_RBUTTON, 2) } else { (VK_LBUTTON, 1) };
        let (down, up) = match right {
            true => ((WM_RBUTTONDOWN, WM_NCRBUTTONDOWN), (WM_RBUTTONUP, WM_NCRBUTTONUP)),
            false => ((WM_LBUTTONDOWN, WM_NCLBUTTONDOWN), (WM_LBUTTONUP, WM_NCLBUTTONUP)),
        };
        let own = GetCurrentThreadId();
        AttachThreadInput(own, owner, 1);
        let state = |value| {
            let mut keys = [0u8; 256];
            keys[key as usize] = value;
            SetKeyboardState(keys.as_ptr());
        };
        state(0x80);
        send(start, down.0, down.1, held);
        let moving = info(owner).flags & GUI_INMOVESIZE != 0;
        for place in &path[1..] {
            send(*place, WM_MOUSEMOVE, WM_NCMOUSEMOVE, held);
        }
        state(0);
        send(*path.last().unwrap(), up.0, up.1, 0);
        AttachThreadInput(own, owner, 0);
        (hit, moving)
    }
}

unsafe extern "system" fn visit_question(window: HWND, data: LPARAM) -> i32 {
    let search = &mut *(data as *mut Search);
    let (mut owner, mut class) = (0, [0u16; 8]);
    GetWindowThreadProcessId(window, &mut owner);
    let length = GetClassNameW(window, class.as_mut_ptr(), 8) as usize;
    if owner == search.pid && IsWindowVisible(window) != 0 && String::from_utf16_lossy(&class[..length]) == "#32770" {
        search.found = window;
        return 0;
    }
    1
}

/// Waits for the question of the program, a dialog of Windows, saves its picture and answers it.
/// GPUI numbers the buttons -1, -2, -3.
fn answer(pid: u32, button: i32, path: Option<&str>) -> bool {
    const TDM_CLICK_BUTTON: u32 = WM_USER + 102;
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(10) {
        let mut search = Search { pid, found: std::ptr::null_mut() };
        unsafe { EnumWindows(Some(visit_question), &raw mut search as LPARAM) };
        if !search.found.is_null() {
            std::thread::sleep(Duration::from_millis(400));
            if let Some(path) = path {
                let _ = picture(search.found, path);
            }
            unsafe { SendMessageW(search.found, TDM_CLICK_BUTTON, -button as usize, 0) };
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Every visible dialog of Windows that belongs to the program.
fn dialogs(pid: u32) -> Vec<HWND> {
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
        let (pid, found) = &mut *(data as *mut (u32, Vec<HWND>));
        let mut search = Search { pid: *pid, found: std::ptr::null_mut() };
        if visit_question(window, &raw mut search as LPARAM) == 0 { found.push(window) }
        1
    }
    let mut search = (pid, Vec::new());
    unsafe { EnumWindows(Some(visit), &raw mut search as LPARAM) };
    search.1
}

/// The visible control with this number, however deep: the dialog of Windows nests its controls.
fn control(dialog: HWND, id: i32) -> HWND {
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
        let (id, found) = &mut *(data as *mut (i32, HWND));
        if GetDlgCtrlID(window) != *id || IsWindowVisible(window) == 0 { return 1 }
        *found = window;
        0
    }
    let mut search = (id, std::ptr::null_mut());
    unsafe { EnumChildWindows(dialog, Some(visit), &raw mut search as LPARAM) };
    search.1
}

/// Finds the native Save As type list, whose control ID differs from the Open dialog.
fn save_types(dialog: HWND) -> HWND {
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
        let mut class = [0u16; 16];
        let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) as usize;
        if IsWindowVisible(window) != 0 && String::from_utf16_lossy(&class[..length]) == "ComboBox"
            && SendMessageW(window, CB_GETCOUNT, 0, 0) > 0
        {
            *(data as *mut HWND) = window;
            return 0;
        }
        1
    }
    let mut found: HWND = std::ptr::null_mut();
    unsafe { EnumChildWindows(dialog, Some(visit), (&raw mut found) as LPARAM) };
    found
}

/// Uses the program's native file picker through messages to its own controls.
fn file_dialog(pid: u32, action: &str) -> Option<String> {
    // The numbers `dlgs.h` gives to the list of file types and to the file name.
    const TYPES: i32 = 0x470;
    const NAME: i32 = 0x47c;
    /// The file name in the dialog that saves, which numbers its list of types otherwise.
    const NEW_NAME: i32 = 0x3e9;
    let begin = Instant::now();
    let (dialog, types) = loop {
        let ready = dialogs(pid).into_iter().map(|dialog| (dialog, control(dialog, TYPES)));
        let ready = ready.into_iter().find(|(dialog, types)| !types.is_null() || !control(*dialog, NEW_NAME).is_null());
        if let Some(ready) = ready { break ready }
        if begin.elapsed() > Duration::from_secs(10) { return None }
        std::thread::sleep(Duration::from_millis(20));
    };
    std::thread::sleep(Duration::from_millis(600));
    let saving = types.is_null();
    let types = if saving { save_types(dialog) } else { types };
    let (word, rest) = action.split_once(' ').unwrap_or((action, ""));
    unsafe {
        match word {
            "" => {
                let filters: Vec<String> = (0..SendMessageW(types, CB_GETCOUNT, 0, 0).max(0) as usize).map(|index| {
                    let mut text = vec![0u16; SendMessageW(types, CB_GETLBTEXTLEN, index, 0) as usize + 1];
                    SendMessageW(types, CB_GETLBTEXT, index, text.as_mut_ptr() as LPARAM);
                    uia::quote(&String::from_utf16_lossy(&text[..text.len() - 1]))
                }).collect();
                let chosen = SendMessageW(types, CB_GETCURSEL, 0, 0);
                let files: Vec<String> = uia::files(dialog as isize).ok()?.iter().map(|name| uia::quote(name)).collect();
                return Some(format!(",\"chosen\":{chosen},\"filters\":[{}],\"files\":[{}]", filters.join(","), files.join(",")));
            }
            "filter" => {
                if types.is_null() || SendMessageW(types, CB_SETCURSEL, rest.parse().ok()?, 0) == CB_ERR as isize {
                    return None;
                }
                let id = GetDlgCtrlID(types) as usize;
                for told in [CBN_SELCHANGE, CBN_SELENDOK] {
                    SendMessageW(GetParent(types), WM_COMMAND, (told << 16) as usize | id, types as LPARAM);
                }
            }
            "name" => {
                let text: Vec<u16> = rest.encode_utf16().chain([0]).collect();
                let field = control(dialog, if saving { NEW_NAME } else { NAME });
                if field.is_null() { return None }
                SendMessageW(field, WM_SETTEXT, 0, text.as_ptr() as LPARAM);
                if saving {
                    // A programmatic text change may leave the picker using the name cached when the filter changed.
                    let parent = GetParent(field);
                    SendMessageW(parent, WM_COMMAND, (EN_CHANGE << 16) as usize | GetDlgCtrlID(field) as usize, field as LPARAM);
                }
                PostMessageW(dialog, WM_COMMAND, IDOK as usize, GetDlgItem(dialog, IDOK) as LPARAM);
            }
            "picture" => picture(dialog, rest).ok()?,
            "cancel" => { PostMessageW(dialog, WM_COMMAND, IDCANCEL as usize, GetDlgItem(dialog, IDCANCEL) as LPARAM); }
            _ => return None,
        }
    }
    std::thread::sleep(Duration::from_millis(600));
    Some(String::new())
}

/// The root and its descendants. Parents always start before children, so a few passes settle it.
fn tree(root: u32) -> Vec<(u32, String)> {
    let all = processes();
    let mut ids = HashSet::from([root]);
    while all.iter().filter(|(pid, parent, _)| ids.contains(parent) && ids.insert(*pid)).count() > 0 {}
    all.into_iter().filter(|(pid, _, _)| ids.contains(pid)).map(|(pid, _, name)| (pid, name)).collect()
}

/// Private working set (never shared pages) and private commit, in bytes.
fn memory(pid: u32) -> Option<(usize, usize)> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        counters.cb = size;
        let ok = K32GetProcessMemoryInfo(handle, (&raw mut counters).cast(), size);
        CloseHandle(handle);
        (ok != 0).then_some((counters.PrivateWorkingSetSize, counters.PrivateUsage))
    }
}

struct Search {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
    let search = &mut *(data as *mut Search);
    let mut owner = 0;
    let mut rect: RECT = std::mem::zeroed();
    GetWindowThreadProcessId(window, &mut owner);
    GetWindowRect(window, &mut rect);
    if owner == search.pid && IsWindowVisible(window) != 0 && rect.right - rect.left > 400 && rect.bottom - rect.top > 300 {
        search.found = window;
        return 0;
    }
    1
}

fn visible_window(pid: u32) -> Option<HWND> {
    let mut search = Search { pid, found: std::ptr::null_mut() };
    unsafe { EnumWindows(Some(visit), &raw mut search as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}

/// Asks the window to draw itself into a 32-bit BMP. Nothing is read from the visible desktop.
fn picture(window: HWND, path: &str) -> std::io::Result<()> {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    const PW_RENDERFULLCONTENT: u32 = 2;
    unsafe {
        let mut area = std::mem::zeroed();
        GetWindowRect(window, &mut area);
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let screen = GetDC(std::ptr::null_mut());
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(memory, bitmap);
        PrintWindow(window, memory, PW_RENDERFULLCONTENT);
        SelectObject(memory, previous);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: width, biHeight: height, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        GetDIBits(memory, bitmap, 0, height as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        let mut file = b"BM".to_vec();
        for value in [54 + pixels.len() as u32, 0, 54, 40, width as u32, height as u32, 1 | 32 << 16, 0, pixels.len() as u32, 0, 0, 0, 0] {
            file.extend(value.to_le_bytes());
        }
        file.extend(pixels);
        std::fs::write(path, file)
    }
}

fn say(line: String) {
    println!("{line}");
    std::io::stdout().flush().unwrap();
}

fn kill(pid: u32) {
    let handles: Vec<_> = tree(pid).into_iter()
        .map(|(pid, _)| unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid) })
        .filter(|handle| !handle.is_null())
        .collect();
    for handle in &handles { unsafe { TerminateProcess(*handle, 1) }; }
    for handle in &handles { unsafe { WaitForSingleObject(*handle, 5000); CloseHandle(*handle) }; }
}

/// Runs this same command on a separate desktop, where windows cannot take the focus, receive the
/// keyboard of the person at the computer, or cover their screen.
fn relaunch_on_private_desktop() {
    let name: Vec<u16> = "mc-poc\0".encode_utf16().collect();
    unsafe {
        const GENERIC_ALL: u32 = 0x1000_0000;
        let desktop = CreateDesktopW(name.as_ptr(), std::ptr::null(), std::ptr::null(), 0, GENERIC_ALL, std::ptr::null());
        assert!(!desktop.is_null(), "desktop");
        std::env::set_var("MC_POC_ON_DESKTOP", "1");
        let mut startup: STARTUPINFOW = std::mem::zeroed();
        startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        startup.lpDesktop = name.as_ptr().cast_mut();
        startup.dwFlags = STARTF_USESTDHANDLES;
        startup.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
        startup.hStdOutput = GetStdHandle(STD_OUTPUT_HANDLE);
        startup.hStdError = GetStdHandle(STD_ERROR_HANDLE);
        let mut process: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessW(std::ptr::null(), GetCommandLineW().cast_mut(), std::ptr::null(), std::ptr::null(),
            1, 0, std::ptr::null(), std::ptr::null(), &startup, &mut process);
        assert!(ok != 0, "relaunch");
        WaitForSingleObject(process.hProcess, INFINITE);
    }
}

fn main() {
    // In place of an installer, for `tools/updates.mjs`: it only leaves a mark that it was started.
    if std::env::args().nth(1).as_deref() == Some("--updated") {
        let program = std::env::current_exe().expect("program");
        return std::fs::write(program.with_extension("ran"), "").expect("mark");
    }
    if std::env::var_os("MC_POC_ON_DESKTOP").is_none() {
        return relaunch_on_private_desktop();
    }
    let mut args = std::env::args_os().skip(1).peekable();
    // "--run program args": a helper without a window of its own, up to one minute.
    if args.next_if(|arg| arg == "--run").is_some() {
        let mut child = std::process::Command::new(args.next().expect("program")).args(args).spawn().expect("spawn");
        for _ in 0..600 {
            if let Some(status) = child.try_wait().expect("wait") { return println!("{status}") }
            std::thread::sleep(Duration::from_millis(100));
        }
        kill(child.id());
        return println!("ended after one minute");
    }
    let program = args.next().expect("program");
    let started = now_ms();
    let mut child = std::process::Command::new(program).args(args).spawn().expect("spawn");
    let pid = child.id();
    say(format!("{{\"event\":\"spawn\",\"at\":{started},\"pid\":{pid}}}"));
    let deadline = Instant::now() + Duration::from_secs(60);
    let window = loop {
        if let Some(window) = visible_window(pid) {
            break window;
        }
        if Instant::now() > deadline {
            kill(pid);
            panic!("no visible window");
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    say(format!("{{\"event\":\"visible\",\"at\":{}}}", now_ms()));

    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match line.as_str() {
            "mem" => {
                let list: Vec<String> = tree(pid).into_iter().map(|(pid, name)| match memory(pid) {
                    Some((working, commit)) => format!("{{\"pid\":{pid},\"name\":\"{name}\",\"privateWorkingSet\":{working},\"privateBytes\":{commit}}}"),
                    None => format!("{{\"pid\":{pid},\"name\":\"{name}\",\"error\":true}}"),
                }).collect();
                say(format!("{{\"event\":\"mem\",\"processes\":[{}]}}", list.join(",")));
            }
            line if line.starts_with("picture ") => {
                let done = picture(window, &line[8..]).is_ok();
                say(format!("{{\"event\":\"picture\",\"done\":{done}}}"));
            }
            line if line.starts_with("uia") => {
                let limit = line[3..].trim().parse().unwrap_or(400);
                let report = uia::report(window as isize, limit).unwrap_or_else(|error| format!("{{\"event\":\"uia\",\"error\":{:?}}}", error.to_string()));
                say(report);
            }
            line if ["click ", "rclick ", "hover ", "drag "].iter().any(|name| line.starts_with(name)) => {
                let (name, numbers) = line.split_once(' ').unwrap();
                let numbers: Vec<i32> = numbers.split(' ').filter_map(|n| n.parse().ok()).collect();
                let path: Vec<_> = numbers.chunks_exact(2).map(|place| (place[0], place[1])).collect();
                let button = (name != "hover").then_some(name == "rclick");
                let (hit, moving) = mouse(window, &path, button);
                say(format!("{{\"event\":\"{name}\",\"hit\":{hit},\"moving\":{moving}}}"));
            }
            line if line.starts_with("size ") => {
                let numbers: Vec<i32> = line[5..].split(' ').filter_map(|n| n.parse().ok()).collect();
                unsafe {
                    match numbers[..] {
                        [width, height] => { SetWindowPos(window, std::ptr::null_mut(), 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
                        _ => { ShowWindow(window, SW_MAXIMIZE); }
                    }
                }
                say("{\"event\":\"size\"}".into());
            }
            line if line.starts_with("answer ") => {
                let mut parts = line[7..].splitn(2, ' ');
                let button = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
                say(format!("{{\"event\":\"answer\",\"done\":{}}}", answer(pid, button, parts.next())));
            }
            line if line.starts_with("file-dialog") => {
                let told = file_dialog(pid, line[11..].trim());
                say(format!("{{\"event\":\"file-dialog\",\"done\":{}{}}}", told.is_some(), told.unwrap_or_default()));
            }
            "dialogs" => say(format!("{{\"event\":\"dialogs\",\"count\":{}}}", dialogs(pid).len())),
            // Only the foreground of the private desktop changes; the visible one has its own.
            "focus" => {
                let done = unsafe { SetForegroundWindow(window); GetForegroundWindow() == window };
                say(format!("{{\"event\":\"focus\",\"done\":{done}}}"));
            }
            "kill" => {
                kill(pid);
                say("{\"event\":\"killed\"}".into());
                return;
            }
            "close" => {
                let members = tree(pid);
                unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
                let begin = Instant::now();
                let exited = loop {
                    if child.try_wait().ok().flatten().is_some() { break true; }
                    if begin.elapsed() > Duration::from_secs(15) { break false; }
                    std::thread::sleep(Duration::from_millis(5));
                };
                let elapsed = begin.elapsed().as_millis();
                // Helpers may outlive the root; the profile can only be reused once they are gone.
                while begin.elapsed() < Duration::from_secs(20) {
                    let alive = processes();
                    if !members.iter().any(|(id, name)| alive.iter().any(|(p, _, n)| p == id && n == name)) { break; }
                    std::thread::sleep(Duration::from_millis(20));
                }
                say(format!("{{\"event\":\"closed\",\"clean\":{exited},\"ms\":{elapsed}}}"));
                return;
            }
            _ => {}
        }
    }
    // The script ended early: leave nothing behind.
    kill(pid);
}
