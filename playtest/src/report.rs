//! Why a run ended, told to a player who sees no terminal (specs/host-window.md, section 4.9): the message box and the log file.

use host_window::{errorbox, logfile};
use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;

/// What tells whether anybody is there to read a box, and whether another way tells them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// `--headless`: a scripted run.
    pub headless: bool,
    /// `--net-out` is given: the lobby, or a script, reads the reason there.
    pub net_out: bool,
    /// Standard error goes into a file or a pipe: whoever started btm keeps it.
    pub stderr_kept: bool,
    /// Other programs share the console: a terminal that stays when btm ends.
    pub terminal_stays: bool,
}

/// How a run ended badly.
#[derive(Clone, Copy, Debug)]
pub enum End<'a> {
    /// The command line is wrong.
    CommandLine(&'a str),
    /// An error of the run.
    Error(&'a str),
    /// A match between people that ended with this exit status, and the reason it left, if any.
    Status(i32, &'a str),
    /// A panic.
    Panic(&'a str),
    /// The host failed: no window, or the graphics adapter lost. With the GPU renderer and mod shaders on or off.
    Host { cause: &'a str, gpu_renderer: bool, mod_shaders: bool },
    /// A fault that the system raised.
    Crash,
}

/// The most of a reason that a box shows: a longer one is in the log.
const DETAIL: usize = 900;

/// An error without the usage text that follows one of the command line: that is for a terminal.
fn reason(error: &str) -> &str {
    error.split("\nusage:").next().unwrap_or(error).trim()
}

/// Whether the reason of a match between people says that the player ended it.
fn chosen(why: &str) -> bool {
    why.starts_with("lockstep: the player ") || why.starts_with("lockstep: ended before tick 1: left")
}

/// Whether Rust ends the program at once after a panic with this message: one that reaches a function it may not pass through, one
/// in a destructor while another unwinds, or a broken promise of unsafe code. (`PanicHookInfo::can_unwind` is not stable.)
fn ends_here(message: &str) -> bool {
    matches!(message, "panic in a function that cannot unwind" | "panic in a destructor during cleanup") || message.starts_with("unsafe precondition")
}

impl Run {
    /// Whether a box may be shown at all.
    pub fn may_show(&self) -> bool {
        !self.headless && !self.net_out && !self.stderr_kept
    }

    /// The text of the box, or None for no box.
    pub fn box_text(&self, end: End, log: Option<&Path>) -> Option<String> {
        if !self.may_show() || matches!(end, End::CommandLine(_)) && self.terminal_stays {
            return None;
        }
        let (says, detail, help) = match end {
            End::CommandLine(e) => (
                "btm could not start: something is wrong on its command line. If you used a shortcut, look at its \"Target\".",
                e,
                String::new(),
            ),
            End::Error(e) if e.starts_with("no game directory") => ("btm can't find your Total Annihilation folder.", e, String::new()),
            End::Error(e) => ("btm stopped because of an error.", e, String::new()),
            // closing the window or leaving is no news to the player; a match out of step is
            End::Status(code, why) if code != 4 && chosen(why) => return None,
            End::Status(code, why) => (
                match code {
                    2 => "The match did not start.",
                    3 => "The connection to the match was lost.",
                    4 => "The match went out of step between the players, so btm stopped it.",
                    _ => "btm stopped because of an error.",
                },
                why,
                String::new(),
            ),
            End::Panic(e) => ("btm stopped because of a fault in the program. This is a bug: please report it.", e, String::new()),
            End::Host { cause, gpu_renderer, mod_shaders } => {
                let lost = cause.starts_with("the graphics adapter is lost");
                let says = if lost {
                    "btm stopped because your graphics card stopped answering. Its driver may have failed, restarted or been updated."
                } else {
                    "btm could not open its window."
                };
                let mut help = String::from("Things that may help:");
                if gpu_renderer && mod_shaders {
                    help.push_str("\n- Turn mod shaders off: --no-mod-shaders, or mod_shaders = false in the settings file.");
                }
                if gpu_renderer {
                    help.push_str("\n- Turn the GPU renderer off: --no-gpu-renderer, or gpu_renderer = false in the settings file.");
                }
                help.push_str("\n- Update your graphics driver.\n- Restart the computer.");
                (says, cause, help)
            }
            End::Crash => ("btm crashed. This is a bug: please report it.", "", String::new()),
        };
        let mut text = says.to_string();
        let detail = reason(detail);
        if !detail.is_empty() {
            text.push_str("\n\n");
            match detail.char_indices().nth(DETAIL) {
                Some((end, _)) => text.extend([&detail[..end], "..."]),
                None => text.push_str(detail),
            }
        }
        if !help.is_empty() {
            text.push_str("\n\n");
            text.push_str(&help);
        }
        match log {
            Some(p) => text.push_str(&format!("\n\nThe log of this run, to send when you report a problem:\n{}", p.display())),
            None => text.push_str("\n\nNo log file could be written."),
        }
        Some(text)
    }
}

static RUN: OnceLock<Run> = OnceLock::new();
static GPU: AtomicBool = AtomicBool::new(false);
static SHADERS: AtomicBool = AtomicBool::new(false);
thread_local! {
    /// The thread's last two panics, the last one last: for the box of one that ends the program on the spot.
    static BEFORE: RefCell<[String; 2]> = const { RefCell::new([String::new(), String::new()]) };
}
static PANICS: AtomicU32 = AtomicU32::new(0);
/// A panic that goes on being caught, such as one for each frame, is logged this many times.
const PANICS_LOGGED: u32 = 50;

/// What standard error and the console say of who is there. A test knob that stands a file for the box makes it as if nobody
/// else kept standard error, since a test keeps it.
fn who() -> (bool, bool) {
    let kept = errorbox::knob().is_none() && stderr_kept();
    (kept, terminal_stays())
}

#[cfg(windows)]
fn stderr_kept() -> bool {
    use std::io::IsTerminal;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileType(file: *mut std::ffi::c_void) -> u32;
    }
    let e = std::io::stderr();
    // SAFETY: the call takes any handle, a null one too
    let kind = unsafe { GetFileType(e.as_raw_handle().cast()) };
    keeps(e.is_terminal(), kind)
}

/// Whether what goes to a handle of this type stays: a file (1) or a pipe (3), and no terminal (which some have as a pipe).
/// The null device is a character device (2).
#[cfg(any(windows, test))]
fn keeps(terminal: bool, file_type: u32) -> bool {
    !terminal && matches!(file_type, 1 | 3)
}

/// There is a box on Windows only.
#[cfg(not(windows))]
fn stderr_kept() -> bool {
    false
}

#[cfg(windows)]
fn terminal_stays() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    let mut list = [0u32; 2];
    // SAFETY: the list holds the two entries it says it holds
    unsafe { GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32) > 1 }
}

#[cfg(not(windows))]
fn terminal_stays() -> bool {
    std::io::IsTerminal::is_terminal(&std::io::stderr())
}

fn run() -> Run {
    RUN.get().copied().unwrap_or(Run { headless: true, ..Run::default() })
}

fn text(end: End) -> Option<String> {
    run().box_text(end, logfile::path().as_deref())
}

/// Starts the log and arranges the boxes, for a run that plays: before anything that can fail.
pub fn start(argv: &[String]) {
    let (stderr_kept, terminal_stays) = who();
    let has = |f: &str| argv.iter().any(|a| a == f);
    let r = Run { headless: has("--headless"), net_out: has("--net-out"), stderr_kept, terminal_stays };
    let _ = RUN.set(r);
    if !r.headless && logfile::start(dirs::data_local_dir().map(|d| d.join("btm"))).is_some() {
        let version = btm_netplay::version_text("btm-playtest");
        host_window::log_line(&format!("{} on {} {}", version.trim_end(), std::env::consts::OS, std::env::consts::ARCH));
    } else if r.headless {
        // only the file that BTM_HOST_LOG names
        logfile::start(None);
    }
    btm_netplay::note_crashes(logfile::crash);
    hook_panics();
    errorbox::on_fatal(|cause| {
        let (gpu_renderer, mod_shaders) = (GPU.load(Ordering::Relaxed), SHADERS.load(Ordering::Relaxed));
        text(End::Host { cause, gpu_renderer, mod_shaders })
    });
    if let Some(t) = text(End::Crash) {
        errorbox::on_crash("btm", &t);
        errorbox::on_abort(aborted);
    }
}

/// The settings that the advice of a lost graphics adapter depends on.
#[cfg(feature = "gpu-renderer")]
pub fn graphics(gpu_renderer: bool, mod_shaders: bool) {
    GPU.store(gpu_renderer, Ordering::Relaxed);
    SHADERS.store(mod_shaders, Ordering::Relaxed);
    if gpu_renderer {
        host_window::log_line(&format!("the GPU renderer is on, mod shaders are {}", if mod_shaders { "on" } else { "off" }));
    }
}

/// The C runtime is aborting the program. While a panic unwinds that is a second one in a destructor, and the first is told.
fn aborted() {
    let messages = BEFORE.try_with(|b| b.try_borrow().map(|b| b.clone()).unwrap_or_default()).unwrap_or_default();
    let [before, last] = &messages;
    let end = if std::thread::panicking() { End::Panic(if before.is_empty() { last } else { before }) } else { End::Crash };
    if let Some(t) = text(end) {
        if errorbox::claim() {
            errorbox::show("btm", &t);
        }
    }
}

fn hook_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        let what = info.payload_as_str().unwrap_or("no message");
        let ends = ends_here(what);
        if ends || PANICS.fetch_add(1, Ordering::Relaxed) < PANICS_LOGGED {
            let thread = std::thread::current();
            let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
            host_window::log_error(&format!("panic on thread {:?}{at}: {what}", thread.name().unwrap_or("unnamed")));
        }
        let _ = BEFORE.try_with(|b| {
            let Ok(mut b) = b.try_borrow_mut() else { return };
            if !ends {
                b.swap(0, 1);
                b[1] = what.to_string();
                return;
            }
            // a destructor's panic comes on top of the one that was unwinding, which is the one to tell
            let first = if what == "panic in a destructor during cleanup" && !b[0].is_empty() { &b[0] } else { &b[1] };
            if let Some(t) = text(End::Panic(first)) {
                if errorbox::claim() {
                    errorbox::show("btm", &t);
                }
            }
        });
    }));
}

/// Logs how the run ended and, where there is a box for it, stops the sound, takes the window away and shows it.
pub fn ended(end: End) {
    match end {
        End::CommandLine(e) | End::Error(e) => host_window::log_error(&format!("btm-playtest: {}", reason(e))),
        End::Status(code, why) => host_window::log_error(&format!("ended with status {code}: {why}")),
        // the hook logged it
        End::Panic(_) | End::Host { .. } | End::Crash => {}
    }
    if let Some(t) = text(end) {
        // taken already: a failure of the host has its box up, and that thread ends the program
        if errorbox::claim() {
            // the sound stops and the window goes first: nothing draws it while the box is up
            host_window::slots::close_program();
            errorbox::show("btm", &t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERSON: Run = Run { headless: false, net_out: false, stderr_kept: false, terminal_stays: false };
    const TERMINAL: Run = Run { terminal_stays: true, ..PERSON };

    #[test]
    fn no_box_where_nobody_would_close_it_or_another_tells() {
        let ends = [End::CommandLine("x"), End::Error("x"), End::Status(3, "x"), End::Panic("x"), End::Crash, End::Host { cause: "x", gpu_renderer: false, mod_shaders: false }];
        for r in [Run { headless: true, ..PERSON }, Run { net_out: true, ..PERSON }, Run { stderr_kept: true, ..PERSON }] {
            assert!(ends.iter().all(|e| r.box_text(*e, None).is_none()), "{r:?}");
        }
        assert!(ends.iter().all(|e| PERSON.box_text(*e, None).is_some()));
        // only the command line's errors are left to the terminal
        assert!(TERMINAL.box_text(ends[0], None).is_none());
        assert!(ends[1..].iter().all(|e| TERMINAL.box_text(*e, None).is_some()));
    }

    #[test]
    fn the_box_says_what_happened_and_where_the_log_is() {
        let log = Path::new("btm.log");
        let of = |e| PERSON.box_text(e, Some(log)).unwrap();
        let tail = "\n\nThe log of this run, to send when you report a problem:\nbtm.log";
        assert_eq!(of(End::Error("no sounds")), format!("btm stopped because of an error.\n\nno sounds{tail}"));
        assert_eq!(
            of(End::CommandLine("unknown argument --x\nusage: btm-playtest ...")),
            format!("btm could not start: something is wrong on its command line. If you used a shortcut, look at its \"Target\".\n\nunknown argument --x{tail}")
        );
        assert_eq!(of(End::Error("no game directory C:/x\nusage: btm-playtest ...")), format!("btm can't find your Total Annihilation folder.\n\nno game directory C:/x{tail}"));
        assert!(of(End::Status(3, "lockstep: the host is gone")).starts_with("The connection to the match was lost.\n\nlockstep: the host is gone\n"));
        assert!(of(End::Panic("index out of bounds")).contains("please report it.\n\nindex out of bounds\n"));
        assert_eq!(of(End::Crash), format!("btm crashed. This is a bug: please report it.{tail}"));
        assert!(PERSON.box_text(End::Crash, None).unwrap().ends_with("No log file could be written."));
        let long = of(End::Error(&"é".repeat(5000)));
        assert!(long.chars().count() < 1100 && long.contains("é...\n"));
    }

    #[test]
    fn an_end_the_player_chose_gets_no_box() {
        for why in ["lockstep: the player closed the match; 0 ticks", "lockstep: the player left the match; x", "lockstep: ended before tick 1: left"] {
            assert!(PERSON.box_text(End::Status(2, why), None).is_none() && PERSON.box_text(End::Status(3, why), None).is_none(), "{why}");
            assert!(PERSON.box_text(End::Status(4, why), None).is_some());
        }
        assert!(PERSON.box_text(End::Status(2, "lockstep: ended before tick 1: the host is gone"), None).is_some());
    }

    #[test]
    fn standard_error_is_kept_by_a_file_or_a_pipe() {
        assert!(keeps(false, 1) && keeps(false, 3));
        assert!(!keeps(false, 2) && !keeps(false, 0) && !keeps(true, 3));
    }

    /// Codes as the program makes them, in the forms they are read in, are in no log.
    #[test]
    fn no_form_of_a_code_is_logged() {
        use btm_net::invite::Invite;
        let mut n = 0x9E37_79B9_7F4A_7C15u64;
        for i in 0..200u32 {
            n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let secret: [u8; 5] = n.to_be_bytes()[..5].try_into().unwrap();
            let invite = Invite { addr: std::net::Ipv4Addr::new(10, (n >> 8) as u8, (n >> 16) as u8, 1), port: 1 + (n >> 32) as u16 % 60000, secret, symmetric: i & 1 != 0, mapped: i & 2 != 0 };
            let code = invite.encode();
            let body = code[4..].replace('-', "");
            let alike = body.replace('0', "o").replace('1', "l");
            let spaced: Vec<String> = body.chars().map(String::from).collect();
            for form in [code.clone(), code.to_lowercase(), code.replace('-', ""), code.replace('-', " "), code[4..].to_string(), body.clone(), body.to_lowercase(), body.replace('1', "I"), alike, spaced.join(" "), format!("BTM {body}")] {
                assert_eq!(Invite::decode(&form), Ok(invite.clone()), "{form}");
                for line in [form.clone(), format!("unknown argument {form}"), format!("join \"{form}\", then"), format!("x\n{form}\nand")] {
                    let left = host_window::logfile::clean(&line);
                    assert!(left.contains("BTM-[hidden]") && !left.to_ascii_uppercase().replace([' ', '-'], "").contains(&body[4..16]), "{line} -> {left}");
                }
            }
        }
    }

    /// The test runs itself again to be the program that ends on the spot, with a file for the box.
    #[test]
    fn a_panic_that_cannot_unwind_is_told_with_the_first_message() {
        const NAME: &str = "report::tests::a_panic_that_cannot_unwind_is_told_with_the_first_message";
        if let Ok(how) = std::env::var("BTM_TEST_ABORT") {
            #[cfg(windows)]
            {
                #[link(name = "kernel32")]
                extern "system" {
                    fn SetErrorMode(mode: u32) -> u32;
                }
                // SAFETY: the system shows nothing of its own for this process
                unsafe { SetErrorMode(3) };
            }
            start(&[]);
            struct Again;
            impl Drop for Again {
                fn drop(&mut self) {
                    panic!("second");
                }
            }
            extern "C" fn no_way_out() {
                panic!("first");
            }
            if how == "destructor" {
                let _again = Again;
                panic!("first");
            }
            no_way_out();
        }
        for how in ["destructor", "extern"] {
            let file = |n: &str| std::env::temp_dir().join(format!("btm-abort-{n}-{how}-{}.txt", std::process::id()));
            let (boxed, log) = (file("box"), file("log"));
            let _ = std::fs::remove_file(&boxed);
            let _ = std::fs::remove_file(&log);
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args([NAME, "--exact"])
                .env("BTM_TEST_ABORT", how)
                .env("BTM_ERROR_BOX_FILE", &boxed)
                .env("BTM_HOST_LOG", &log)
                .output()
                .unwrap();
            assert!(!out.status.success(), "{how}");
            let want = format!("btm\nbtm stopped because of a fault in the program. This is a bug: please report it.\n\nfirst\n\nThe log of this run, to send when you report a problem:\n{}\n", log.display());
            assert_eq!(std::fs::read_to_string(&boxed).unwrap_or_default(), want, "{how}");
            let _ = std::fs::remove_file(&boxed);
            let _ = std::fs::remove_file(&log);
        }
    }

    #[test]
    fn a_lost_adapter_is_told_with_what_may_help() {
        let of = |cause, gpu_renderer, mod_shaders| PERSON.box_text(End::Host { cause, gpu_renderer, mod_shaders }, None).unwrap();
        let lost = of("the graphics adapter is lost: Parent device is lost", true, true);
        assert!(lost.starts_with("btm stopped because your graphics card stopped answering."));
        assert!(lost.contains("--no-mod-shaders") && lost.contains("--no-gpu-renderer") && lost.contains("Parent device is lost"));
        let plain = of("the graphics adapter is lost: x", false, true);
        assert!(!plain.contains("--no-") && plain.contains("graphics driver"));
        assert!(of("the window could not be opened: x", true, false).starts_with("btm could not open its window."));
        assert!(!of("x", true, false).contains("--no-mod-shaders"));
    }
}
