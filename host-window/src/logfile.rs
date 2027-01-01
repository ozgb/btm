//! The log file of a run (specs/host-window.md, section 4.9): the host's log lines, errors, panics and the crash line.
//!
//! Each line goes to the system as it is written, so a program that dies keeps what it had logged. `BTM_HOST_LOG` names the
//! file in place of the one in the user's data directory, and is then neither rotated nor bounded.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The ordinary lines of a run stop here.
const MAX: usize = 1 << 20;
/// Errors are written past `MAX`, up to this much more: why a program ended comes last.
const RESERVE: usize = 64 << 10;
/// A line is cut at this many bytes.
const LINE: usize = 4096;
/// How many programs at once have a log each.
const SLOTS: usize = 4;

/// One program's log, which no other program writes while this one lives.
pub struct LogFile {
    file: File,
    path: PathBuf,
    written: usize,
    /// Locked while the log is this program's.
    _lock: File,
}

impl LogFile {
    /// The first log of `dir` that no running program holds: `btm.log`, else `btm-2.log` and so on. The log of the run before
    /// is kept as `btm.previous.log`. None where it cannot be written.
    pub fn open(dir: &Path) -> Option<LogFile> {
        std::fs::create_dir_all(dir).ok()?;
        for slot in 1..=SLOTS {
            let name = match slot {
                1 => "btm".to_string(),
                n => format!("btm-{n}"),
            };
            let lock = OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(format!("{name}.lock")))
                .ok()?;
            if lock.try_lock().is_err() {
                continue;
            }
            let path = dir.join(format!("{name}.log"));
            let kept = match std::fs::rename(&path, dir.join(format!("{name}.previous.log"))) {
                Err(e) => e.kind() != std::io::ErrorKind::NotFound,
                Ok(()) => false,
            };
            // where the old log cannot be moved away it is added to, not lost
            let mut o = OpenOptions::new();
            o.create(true);
            if kept {
                o.append(true);
            } else {
                o.write(true).truncate(true);
            }
            let file = o.open(&path).ok()?;
            return Some(LogFile { file, path, written: 0, _lock: lock });
        }
        None
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes a line, without what a log must not hold. `error` is a line that is written when the ordinary ones are full.
    pub fn write(&mut self, text: &str, error: bool) {
        let max = if error { MAX + RESERVE } else { MAX };
        let mut line = clean(text);
        line.push('\n');
        if self.written + line.len() > max {
            return;
        }
        self.written += line.len();
        let _ = self.file.write_all(line.as_bytes());
    }

    /// Writes a line of the program's own, as it is, with nothing allocated.
    fn write_crash(&mut self, text: &str) {
        if self.written + text.len() < MAX + RESERVE {
            self.written += text.len() + 1;
            let _ = self.file.write_all(text.as_bytes());
            let _ = self.file.write_all(b"\n");
        }
    }
}

/// The line without invite and reply codes, secrets and IPv4 addresses, and not longer than `LINE`.
pub fn clean(text: &str) -> String {
    let mut out = without_addresses(&without_secrets(&without_codes(text)));
    if out.len() > LINE {
        let mut end = LINE;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
    }
    out
}

/// The characters of a code after `BTM`, and the alphabet they are of (`btm-net`'s `invite.rs`, which this crate does not use).
const CODE: usize = 20;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Whether these upper-case characters are a code that is read as one: 100 bits, the version 1 first and a check of 8 last.
fn is_code(body: &[u8]) -> bool {
    if body.len() != CODE {
        return false;
    }
    let mut v: u128 = 0;
    for c in body {
        let c = match c {
            b'O' => b'0',
            b'I' | b'L' => b'1',
            c => *c,
        };
        let Some(d) = ALPHABET.iter().position(|a| *a == c) else {
            return false;
        };
        v = v << 5 | d as u128;
    }
    let mut crc = 0u8;
    for i in (8..100).rev() {
        let top = (crc >> 7) ^ ((v >> i) & 1) as u8;
        crc <<= 1;
        if top != 0 {
            crc ^= 0x07;
        }
    }
    v >> 98 == 1 && crc == v as u8
}

/// The line with every code hidden. A code is hidden in every form that is read as one: either case, with or without `BTM`, with
/// any dashes and spaces in it. One that was mistyped or is of the earlier form is hidden where it still looks like a code: after
/// `BTM-`, or after `btm` in the printed groups of four or in one piece.
fn without_codes(text: &str) -> String {
    let mut hide: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("BTM-").map(|at| at + from) {
        let code = &text[at + 4..];
        let end = code.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(code.len());
        if code[..end].bytes().filter(|b| *b != b'-').count() >= CODE {
            hide.push((at, at + 4 + end));
        }
        from = at + 4;
    }
    // the runs of letters and digits, and whether only dashes and white space part one from the one before it
    let mut groups: Vec<(usize, usize, bool)> = Vec::new();
    let mut start = None;
    let mut joined = false;
    for (i, c) in text.char_indices().chain([(text.len(), '.')]) {
        if c.is_ascii_alphanumeric() {
            start.get_or_insert(i);
            continue;
        }
        if let Some(s) = start.take() {
            groups.push((s, i, joined));
            joined = true;
        }
        joined &= c == '-' || c.is_whitespace();
    }
    let upper = |g: &(usize, usize, bool)| text[g.0..g.1].to_ascii_uppercase().into_bytes();
    for (i, first) in groups.iter().enumerate() {
        let word = upper(first);
        let prefixed = word.starts_with(b"BTM");
        if prefixed && word.len() >= 3 + CODE && word.iter().any(u8::is_ascii_digit) {
            hide.push((first.0, first.1));
        }
        let fours = &groups[i + 1..];
        if word == b"BTM" && fours.len() >= 5 && fours[..5].iter().all(|g| g.2 && g.1 - g.0 == 4) {
            hide.push((first.0, fours[4].1));
        }
        let mut chars = Vec::new();
        for (j, g) in groups[i..].iter().enumerate() {
            if j > 0 && !g.2 {
                break;
            }
            chars.extend(upper(g));
            if chars.len() > 3 + CODE {
                break;
            }
            if is_code(&chars) || chars.starts_with(b"BTM") && is_code(&chars[3..]) {
                hide.push((first.0, g.1));
            }
        }
    }
    hide.sort_unstable();
    let mut out = String::new();
    let mut done = 0;
    for (start, end) in hide {
        if start >= done {
            out.push_str(&text[done..start]);
            out.push_str("BTM-[hidden]");
        }
        done = done.max(end);
    }
    out.push_str(&text[done..]);
    out
}

/// The line with what follows `--secret` hidden, whatever it is made of.
fn without_secrets(text: &str) -> String {
    let mut out = String::new();
    let mut follows = false;
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end_matches(char::is_whitespace);
        let space = &piece[word.len()..];
        if word.is_empty() {
            out.push_str(space);
            continue;
        }
        // btm's own messages go on with these, and `-` says where the secret comes from: none of them is one
        if follows && !matches!(word, "-" | "-:" | "is" | "needs") {
            out.push_str("[hidden]");
        } else if let Some(at) = word.find("--secret=") {
            out.push_str(&word[..at]);
            out.push_str("--secret=[hidden]");
        } else {
            out.push_str(word);
        }
        follows = word.ends_with("--secret");
        out.push_str(space);
    }
    out
}

fn without_addresses(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let start = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let number = rest[..end].trim_end_matches('.');
        if number.parse::<std::net::Ipv4Addr>().is_ok() {
            out.push_str("[address]");
        } else {
            out.push_str(number);
        }
        out.push_str(&rest[number.len()..end]);
        rest = &rest[end..];
    }
    out
}

/// The log's file, apart from the log so that naming it waits for nothing, and the log.
static LOG: OnceLock<(PathBuf, Mutex<LogFile>)> = OnceLock::new();
/// The file `BTM_HOST_LOG` names, open from `start` on, for the line of a fault.
static NAMED: OnceLock<File> = OnceLock::new();

fn named() -> Option<PathBuf> {
    std::env::var_os("BTM_HOST_LOG").filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Starts the log of this run in `dir`, or in the file `BTM_HOST_LOG` names, and gives the file. None where there is none:
/// that is no error.
pub fn start(dir: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(p) = named() {
        let file = OpenOptions::new().create(true).append(true).open(&p).ok()?;
        let _ = NAMED.set(file);
        return Some(p);
    }
    if LOG.get().is_none() {
        let log = LogFile::open(&dir?)?;
        let _ = LOG.set((log.path.clone(), Mutex::new(log)));
    }
    path()
}

/// The file this run logs to.
pub fn path() -> Option<PathBuf> {
    named().or_else(|| LOG.get().map(|(p, _)| p.clone()))
}

fn to_named(path: &Path, text: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(format!("{}\n", clean(text)).as_bytes());
    }
}

pub(crate) fn write(text: &str, error: bool) {
    if let Some(p) = named() {
        to_named(&p, text);
    } else if let Some((_, l)) = LOG.get() {
        l.lock().unwrap_or_else(|e| e.into_inner()).write(text, error);
    }
}

/// The line of a fault, from inside the handler of it: nothing is allocated, and the log is not waited for, as the faulting
/// thread may hold it. The line is the program's own, with nothing to leave out of it.
pub fn crash(text: &str) {
    if let Some(mut f) = NAMED.get() {
        let _ = f.write_all(text.as_bytes());
        let _ = f.write_all(b"\n");
    } else if let Some(Ok(mut l)) = LOG.get().map(|(_, l)| l.try_lock()) {
        l.write_crash(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("btm-logfile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap_or_default()
    }

    #[test]
    fn a_log_is_made_and_the_run_before_is_kept() {
        let d = dir("rotate").join("deeper");
        for run in ["one", "two", "three"] {
            let mut l = LogFile::open(&d).unwrap();
            l.write(run, false);
            // on disk at once, with the file still open
            assert_eq!(read(l.path()), format!("{run}\n"));
        }
        assert_eq!(read(&d.join("btm.log")), "three\n");
        assert_eq!(read(&d.join("btm.previous.log")), "two\n");
    }

    #[test]
    fn two_programs_at_once_have_a_log_each() {
        let d = dir("two");
        let mut a = LogFile::open(&d).unwrap();
        a.write("a", false);
        let mut b = LogFile::open(&d).unwrap();
        b.write("b", false);
        a.write("a again", false);
        assert_eq!((read(&d.join("btm.log")), read(&d.join("btm-2.log"))), ("a\na again\n".into(), "b\n".into()));
        let more: Vec<_> = (0..2).map(|_| LogFile::open(&d).unwrap()).collect();
        assert!(LogFile::open(&d).is_none(), "{}", more.len());
        drop(a);
        assert_eq!(LogFile::open(&d).unwrap().path(), d.join("btm.log"));
        assert_eq!(read(&d.join("btm.previous.log")), "a\na again\n");
    }

    #[test]
    fn a_log_is_bounded_and_still_takes_the_error_at_its_end() {
        let d = dir("bound");
        let mut l = LogFile::open(&d).unwrap();
        for _ in 0..2000 {
            l.write(&"x".repeat(10_000), false);
        }
        l.write("ordinary", false);
        l.write("why it ended", true);
        let text = read(l.path());
        assert!(text.len() <= MAX + 100 && text.lines().all(|x| x.len() <= LINE));
        assert!(text.ends_with("why it ended\n"));
        for _ in 0..100 {
            l.write(&"y".repeat(4000), true);
        }
        assert!(read(l.path()).len() <= MAX + RESERVE);
    }

    #[test]
    fn a_directory_that_cannot_be_written_gives_no_log() {
        let d = dir("file");
        std::fs::write(&d, "a file").unwrap();
        assert!(LogFile::open(&d).is_none());
        assert!(LogFile::open(&d.join("under")).is_none());
        let _ = std::fs::remove_file(&d);
    }

    #[test]
    fn codes_secrets_and_addresses_are_left_out() {
        for (text, want) in [
            ("join BTM-25ZG-0001-XT3P-MHTP-ZXSX.", "join BTM-[hidden]."),
            // mistyped or of the earlier form
            ("BTM-25ZG-0001-XT3P-MHTP-ZXSX-SGR8-AZZP-PG0C", "BTM-[hidden]"),
            ("btm 9zzz zzzz zzzz zzzz zzzz!", "BTM-[hidden]!"),
            ("btm9zzzzzzzzzzzzzzzzzzz", "BTM-[hidden]"),
            ("BTM-short BTM-25ZG0001XT3PMHTPZXSX", "BTM-short BTM-[hidden]"),
            ("btm could not open the window of the game", "btm could not open the window of the game"),
            ("C:/t/btm-playtest-errors-14068/no-such-game", "C:/t/btm-playtest-errors-14068/no-such-game"),
            ("BTM-short stays", "BTM-short stays"),
            ("cannot reach 192.168.1.7:4000, or 8.8.8.8.", "cannot reach [address]:4000, or [address]."),
            ("unknown argument --secret 00ff00ff00", "unknown argument --secret [hidden]"),
            ("--secret  not-hex! and on", "--secret  [hidden] and on"),
            ("unknown argument --secret=Zz!9 x", "unknown argument --secret=[hidden] x"),
            ("netplay: --secret is 10 hex digits", "netplay: --secret is 10 hex digits"),
            ("btm 0.6.1, driver 31.0.101.5333, é 1.2", "btm 0.6.1, driver 31.0.101.5333, é 1.2"),
        ] {
            assert_eq!(clean(text), want);
        }
    }
}
