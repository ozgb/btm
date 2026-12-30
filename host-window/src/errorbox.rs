//! A message box for an error that ends the program, for a player who sees no terminal (specs/host-window.md, section 4.9).
//!
//! The box is the program's to ask for: the host shows none unless `on_fatal` was given one, so that no check or test of the
//! host waits for a person. A test knob makes a file stand for the box: with `BTM_ERROR_BOX_FILE` set, `show` adds the title
//! and the text to that file and shows nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread::ThreadId;

/// Set with the first box: the mixer's output is silence from then on.
static SILENT: AtomicBool = AtomicBool::new(false);
/// The thread that ends the program with a box.
static CLAIM: OnceLock<ThreadId> = OnceLock::new();
/// The text of the box for a failure of the host, by its cause.
static ON_FATAL: OnceLock<fn(&str) -> Option<String>> = OnceLock::new();

/// The file that stands for the box, when the test knob names one.
pub fn knob() -> Option<std::ffi::OsString> {
    std::env::var_os("BTM_ERROR_BOX_FILE").filter(|v| !v.is_empty())
}

pub(crate) fn silent() -> bool {
    SILENT.load(Ordering::Relaxed)
}

/// What the box says when the host fails: `text` of the cause, or None for no box.
pub fn on_fatal(text: fn(&str) -> Option<String>) {
    let _ = ON_FATAL.set(text);
}

/// Makes this thread the one that shows the program's box. False when the box is taken already: there is one at most.
pub fn claim() -> bool {
    CLAIM.set(std::thread::current().id()).is_ok()
}

/// Waits without end while another thread has a box up, so that ending the program does not take the box away: that thread ends
/// the program when the box is closed. The thread's window messages go on being taken on Windows: the window that is to be hidden
/// may be this thread's.
pub(crate) fn wait_for_box() {
    if CLAIM.get().is_some_and(|t| *t != std::thread::current().id()) {
        #[cfg(windows)]
        win::pump_for_ever();
        #[cfg(not(windows))]
        loop {
            std::thread::park();
        }
    }
}

/// The box of a failure of the host, if the program gave one and none is up.
pub(crate) fn fatal(cause: &str) {
    if let Some(text) = ON_FATAL.get().and_then(|f| f(cause)) {
        if claim() {
            show("btm", &text);
        }
    }
}

/// Shows `text` in a box above every window and waits until it is closed; the sound stops and the pointer is let go. Only
/// Windows has a box; elsewhere this does nothing.
///
/// The box has a thread of its own, so that it never runs inside the game window's own message handling, whatever the calling
/// thread holds.
pub fn show(title: &str, text: &str) {
    SILENT.store(true, Ordering::Relaxed);
    if let Some(file) = knob() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
            let _ = f.write_all(format!("{title}\n{text}\n").as_bytes());
        }
        return;
    }
    #[cfg(windows)]
    {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide(title));
        std::thread::scope(|s| {
            let made = std::thread::Builder::new().spawn_scoped(s, || win::message_box(&title, &text));
            if made.is_err() {
                win::message_box(&title, &text);
            }
        });
    }
    #[cfg(not(windows))]
    let _ = (title, text);
}

/// Shows `text` when the program dies of a fault that the system raises and nothing handles, such as an access violation. The
/// fault then goes on as it would have. Only on Windows.
pub fn on_crash(title: &str, text: &str) {
    #[cfg(windows)]
    win::on_crash(title, text);
    #[cfg(not(windows))]
    let _ = (title, text);
}

/// Calls `told` when the C runtime aborts the program, on the aborting thread: that is how Windows ends one whose destructor
/// panics while another panic unwinds, without telling the panic hook. Only on Windows.
pub fn on_abort(told: fn()) {
    #[cfg(windows)]
    {
        static TOLD: OnceLock<fn()> = OnceLock::new();
        extern "C" fn aborting(_: libc::c_int) {
            if let Some(f) = TOLD.get() {
                f();
            }
        }
        if TOLD.set(told).is_ok() {
            // SAFETY: the handler is a function of this program and stays; the abort goes on when it returns
            unsafe { libc::signal(libc::SIGABRT, aborting as extern "C" fn(libc::c_int) as libc::sighandler_t) };
        }
    }
    #[cfg(not(windows))]
    let _ = told;
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use std::sync::OnceLock;

    const MB_ICONERROR: u32 = 0x10;
    const MB_SETFOREGROUND: u32 = 0x1_0000;
    const MB_TOPMOST: u32 = 0x4_0000;
    const INFINITE: u32 = u32::MAX;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
        fn ClipCursor(rect: *const c_void) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn SetUnhandledExceptionFilter(filter: unsafe extern "system" fn(*mut c_void) -> i32) -> *mut c_void;
        fn CreateThread(
            security: *mut c_void,
            stack: usize,
            start: unsafe extern "system" fn(*mut c_void) -> u32,
            parameter: *mut c_void,
            flags: u32,
            id: *mut u32,
        ) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
    }

    #[repr(C)]
    struct Message {
        window: *mut c_void,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        point: [i32; 2],
        private: u32,
    }

    /// Takes and dispatches this thread's messages until the program ends.
    pub fn pump_for_ever() -> ! {
        #[link(name = "user32")]
        extern "system" {
            fn GetMessageW(message: *mut Message, window: *mut c_void, first: u32, last: u32) -> i32;
            fn DispatchMessageW(message: *const Message) -> isize;
        }
        loop {
            let mut m = Message { window: std::ptr::null_mut(), message: 0, wparam: 0, lparam: 0, time: 0, point: [0; 2], private: 0 };
            // SAFETY: the message is this function's own, and is dispatched only when it was filled
            unsafe {
                if GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&m);
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
    }

    /// Both strings end in a NUL.
    pub fn message_box(title: &[u16], text: &[u16]) {
        // SAFETY: both strings end in a NUL and live until the calls return; there is no owner window
        unsafe {
            // the game confines the pointer to its window, where the box may not be
            ClipCursor(std::ptr::null());
            MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST);
        }
    }

    /// The crash's box, made beforehand: nothing is allocated while the program is failing.
    static CRASH: OnceLock<(Vec<u16>, Vec<u16>, bool)> = OnceLock::new();

    unsafe extern "system" fn crash_box(_: *mut c_void) -> u32 {
        if let Some((title, text, false)) = CRASH.get().map(|(a, b, c)| (a, b, *c)) {
            message_box(title, text);
        }
        0
    }

    unsafe extern "system" fn filter(_: *mut c_void) -> i32 {
        const CONTINUE_SEARCH: i32 = 0;
        if !super::claim() {
            return CONTINUE_SEARCH;
        }
        super::SILENT.store(true, Ordering::Relaxed);
        match CRASH.get() {
            // the test knob: the file is written here, on the faulting thread
            Some((title, text, true)) => {
                let s = |w: &[u16]| String::from_utf16_lossy(&w[..w.len() - 1]);
                super::show(&s(title), &s(text));
            }
            // a new thread: this one may have little stack left
            Some(_) => {
                let t = CreateThread(std::ptr::null_mut(), 0, crash_box, std::ptr::null_mut(), 0, std::ptr::null_mut());
                if !t.is_null() {
                    WaitForSingleObject(t, INFINITE);
                }
            }
            None => {}
        }
        CONTINUE_SEARCH
    }

    pub fn on_crash(title: &str, text: &str) {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        if CRASH.set((wide(title), wide(text), super::knob().is_some())).is_ok() {
            // SAFETY: the filter is a function of this program and stays
            unsafe { SetUnhandledExceptionFilter(filter) };
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// The test runs itself again to be the program that crashes, with a file for the box.
    #[test]
    fn a_crash_is_told_in_the_box() {
        if std::env::var_os("BTM_TEST_CRASH").is_some() {
            #[link(name = "kernel32")]
            extern "system" {
                fn SetErrorMode(mode: u32) -> u32;
            }
            // SAFETY: the system shows nothing of its own for this process; the write faults, which is the test
            unsafe {
                SetErrorMode(3);
                super::on_crash("btm", "crashed");
                std::ptr::write_volatile(std::hint::black_box(8usize) as *mut u8, 0);
            }
        }
        let file = std::env::temp_dir().join(format!("btm-errorbox-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["errorbox::tests::a_crash_is_told_in_the_box", "--exact"])
            .env("BTM_ERROR_BOX_FILE", &file)
            .env("BTM_TEST_CRASH", "1")
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert_eq!(std::fs::read_to_string(&file).unwrap_or_default(), "btm\ncrashed\n");
        let _ = std::fs::remove_file(&file);
    }
}
