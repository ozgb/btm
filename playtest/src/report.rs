//! Why a run ended, told to a player who sees no terminal (specs/host-window.md, section 4.9): the message box and the log file.

use host_window::{errorbox, logfile};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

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
/// The last panic, for the box of one that ends the program on the spot.
static PANIC: Mutex<String> = Mutex::new(String::new());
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
    let e = std::io::stderr();
    !e.as_raw_handle().is_null() && !e.is_terminal()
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

fn hook_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        let what = info.payload_as_str().unwrap_or("no message");
        // Rust ends the program at once after this one: a panic has reached a function it may not pass through
        let ends_here = what == "panic in a function that cannot unwind";
        if ends_here || PANICS.fetch_add(1, Ordering::Relaxed) < PANICS_LOGGED {
            let thread = std::thread::current();
            let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
            host_window::log_error(&format!("panic on thread {:?}{at}: {what}", thread.name().unwrap_or("unnamed")));
        }
        // nothing is waited for here: the panic may come with any lock held
        if let Ok(mut last) = PANIC.try_lock() {
            if ends_here {
                if let Some(t) = text(End::Panic(last.as_str())) {
                    if errorbox::claim() {
                        errorbox::show("btm", &t);
                    }
                }
            } else {
                *last = what.to_string();
            }
        }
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
            if host_window::state::shared().audio.get().is_some() {
                host_window::slots::close_program();
            }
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
