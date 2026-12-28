//! What a live battle does for the makers of its mods (`specs/mods.md`, section 4.20): the keys that show the costs and start the match
//! again, and the client scripts of mod folders, which follow their files.
use super::super::super::client;
use super::super::super::frame_types::FInput;
use super::super::super::host::Host;
use crate::mods::input::LaunchArgs;
use crate::mods::reload::{self, Renewed, Watch};
use crate::mods::session::{Files, Session};
use crate::mods::{author, session};

const CTRL: i32 = 17;
const F11: i32 = 122;
const F12: i32 = 123;

#[derive(Default)]
pub struct Author {
    ctrl: bool,
    /// The key whose press was taken here: its repeats and its release are too.
    taken: Option<i32>,
    watch: Watch,
    /// The player asked for the match to start again.
    asked: bool,
    /// Nobody else plays the match: it can start again.
    pub alone: bool,
    /// The arguments and the session of the match that starts again.
    before: Option<(LaunchArgs, Option<Session>)>,
    /// The files that the presentation and the window read are other ones: the next frame says so.
    pub new_files: bool,
}

impl Author {
    /// A loaded match is about to be played. A press of the match before, in its last frame, asks nothing of this one.
    pub fn begin(&mut self, alone: bool) {
        self.alone = alone;
        self.asked = false;
    }

    /// Takes the presses of a battle's frame that are for the maker of a mod.
    pub fn take(&mut self, inputs: &mut Vec<FInput>, battle: bool) {
        let shows = battle && session::has_mods();
        let again = self.alone && session::has_folders();
        inputs.retain(|e| {
            if e.a == CTRL && matches!(e.kind, 1 | 2) {
                self.ctrl = e.kind == 1;
            }
            if self.taken == Some(e.a) && matches!(e.kind, 1 | 2) {
                self.taken = self.taken.filter(|_| e.kind == 1);
                return false;
            }
            let ours = e.kind == 1 && self.ctrl && shows && (e.a == F11 || e.a == F12 && again);
            if ours {
                self.taken = Some(e.a);
                match e.a {
                    F11 => author::set_costs(!author::costs()),
                    _ => self.asked = true,
                }
            }
            !ours
        });
    }

    /// In a frame of a match with nobody else: starts the client scripts anew whose folder changed. The session to start the match again
    /// with, when the player asked for that and it can be resolved. `text`: the match's text, when it is played from one.
    pub fn follow(&mut self, h: &mut Host, text: Option<&str>) -> Option<Renewed> {
        if std::mem::take(&mut self.asked) {
            match reload::renew(text) {
                Ok(r) => return Some(r),
                Err(e) => author::notice("not started again", &e),
            }
        }
        self.before = None;
        if self.watch.poll() {
            match reload::renew(text) {
                Ok(r) => self.new_files |= scripts_anew(h, r),
                Err(e) => author::notice("not taken", &e),
            }
        }
        None
    }

    /// Makes a session the one the match starts again with.
    pub fn enter(&mut self, r: Renewed) {
        self.new_files = true;
        self.before = Some((session::launch(), session::active_session()));
        session::set_launch(r.args);
        session::activate(Some(r.session));
    }

    /// The machine can't be made with the mods that the match was to start again with: those of before are back. False when there are none.
    pub fn back(&mut self, why: &str) -> bool {
        let Some((args, s)) = self.before.take() else { return false };
        author::notice("the match starts again with the mods as they were", why);
        session::set_launch(args);
        session::activate(s);
        self.new_files = true;
        true
    }
}

/// The launch arguments and the session of the menus' machine, and the files that are drawn with it. A room of the menus reads the mod
/// folders again and makes a session of its own the active one, for its match only.
pub struct MenuMods {
    args: LaunchArgs,
    session: Option<Session>,
    files: (Files, Vec<Vec<u8>>),
}

impl MenuMods {
    pub fn now() -> MenuMods {
        MenuMods { args: session::launch(), session: session::active_session(), files: files() }
    }

    /// Whether the active session has other files to draw.
    pub fn differ(&self) -> bool {
        self.files != files()
    }

    /// The room is over, or came to no match: the menus' machine goes on with what it was made with, and what changed in a folder since
    /// is told in its next match.
    pub fn back(self) {
        session::set_launch(self.args);
        session::activate(self.session);
    }
}

fn files() -> (Files, Vec<Vec<u8>>) {
    (session::view_files(), session::hidden())
}

/// Takes the client side of a session with the folders as they are now. The match keeps its own mods. Whether the files that only this
/// player reads are other ones.
fn scripts_anew(h: &mut Host, r: Renewed) -> bool {
    let waiting = reload::waiting(&r.session);
    let mut s = r.session;
    let old = session::active_session().unwrap_or_default();
    reload::keep_match(&old.script_mods, &mut s.script_mods);
    let started = client::renew(h, s.script_mods.clone());
    if !waiting.is_empty() {
        s.view = old.view.clone();
    }
    let new_files = s.view != old.view;
    if let Some(f) = h.files.as_mut().filter(|_| new_files) {
        f.set_view_files(s.view.clone().unwrap_or_default());
    }
    // the set the match was started with is the one its hashes and its record name
    s.set = old.set;
    s.computers = old.computers;
    session::set_launch(r.args);
    session::activate(Some(s));
    for name in started {
        eprintln!("mods: {name}: a file of its folder changed: its client side starts anew");
    }
    for name in waiting {
        author::notice(&name, "a file for the match changed: Ctrl+F12 starts the match again with it");
    }
    new_files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_get_back_what_a_room_took() {
        let _one = crate::mods::machine_test::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let of = |digest: u8, text: &[u8]| {
            let view = vec![(b"units/a.fbi".to_vec(), std::sync::Arc::new(text.to_vec()) as files::vfs::ModFile)];
            let mut args = LaunchArgs::default();
            args.client_mods.push([digest; 32]);
            (args, Session { view: Some(view), client_mods: vec![([digest; 32], Default::default())], ..Default::default() })
        };
        let take = |(args, s): (LaunchArgs, Session)| {
            session::set_launch(args);
            session::activate(Some(s));
        };
        take(of(1, b"old"));
        let menus = MenuMods::now();
        take(of(2, b"old"));
        assert!(!menus.differ(), "the same files under another digest");
        take(of(2, b"new"));
        assert!(menus.differ());
        menus.back();
        assert_eq!((session::launch().client_mods, session::active_session().unwrap().client_mods[0].0), (vec![[1; 32]], [1; 32]));
        assert_eq!(session::view_files()[0].1.held(), Some(&b"old"[..]));
        session::set_launch(LaunchArgs::default());
        session::activate(None);
    }

    #[test]
    fn only_a_press_with_ctrl_in_a_battle_with_mods_is_taken() {
        let _one = crate::mods::machine_test::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let e = |kind, a| FInput { kind, a, b: 0 };
        let mut a = Author { alone: true, ..Default::default() };
        let left = |a: &mut Author, v: &[FInput], battle| {
            let mut v = v.to_vec();
            a.take(&mut v, battle);
            v
        };
        let press = [e(1, CTRL), e(1, F11), e(2, F11), e(2, CTRL)];
        // no mods
        assert_eq!(left(&mut a, &press, true), press);
        assert!(!author::costs());
        session::activate(Some(session::Session { client_mods: vec![([1; 32], Default::default())], ..Default::default() }));
        assert_eq!(left(&mut a, &press, false), press);
        assert_eq!(left(&mut a, &press[1..3], true), press[1..3]);
        assert_eq!(left(&mut a, &press[..2], true), press[..1]);
        assert!(author::costs());
        // its repeats and its release go with it, in later frames too
        assert_eq!(left(&mut a, &[e(1, F11), e(2, CTRL), e(2, F11)], true), [e(2, CTRL)]);
        // no folders: the match can't start again
        let restart = [e(1, CTRL), e(1, F12), e(2, F12)];
        assert_eq!(left(&mut a, &restart, true), restart);
        // what was asked of a match that is over is not asked of the next
        a.asked = true;
        a.begin(true);
        assert!(a.alone && !a.asked);
        author::set_costs(false);
        session::activate(None);
    }
}
