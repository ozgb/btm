//! Tests of the game namespace and of the loader built on it.

#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use std::time::Duration;

use super::hpi_write::ArchiveFile;
use super::test_support::{authored_archive, write_file, TempDir};
use super::{FindSource, GameFiles, LoadOutcome, ReadAtOutcome, ReadOutcome};

fn archive(files: &[(&str, &str)], compress: bool) -> Vec<u8> {
    let files: Vec<ArchiveFile> = files.iter().map(|(p, d)| ArchiveFile::new(p, d)).collect();
    authored_archive(&files, compress)
}

fn names(entries: &[super::FindEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|e| String::from_utf8_lossy(&e.name).into_owned())
        .collect()
}

#[test]
fn the_mount_sequence_takes_the_groups_in_order_and_skips_what_it_must() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    let names = [
        "z.ufo",
        "B.CCX",
        "a.ccx",
        "rev31.gp3",
        "d.hpi",
        "C.HPI",
        "ex.hpi",
        "e_x.hpi",
    ];
    for name in names {
        write_file(dir.join(name), &good);
    }
    // Not an archive, and a valid archive the game does not mount.
    write_file(dir.join("x.hpi"), "not an archive");
    write_file(dir.join("rev32.gp3"), &good);
    let mut files = GameFiles::new(dir.path());
    let mounted = files.mount().mounted;
    let want = [
        "rev31.gp3",
        "a.ccx",
        "B.CCX",
        "z.ufo",
        "C.HPI",
        "d.hpi",
        "ex.hpi",
        "e_x.hpi",
    ];
    assert_eq!(mounted, want);
    assert_eq!(
        files.mount().mounted,
        mounted,
        "a second mount adds nothing"
    );
}

#[test]
fn a_mount_adds_ten_hpi_archives_and_the_next_goes_on() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    for n in 1..=12 {
        write_file(dir.join(format!("h{n:02}.hpi")), &good);
    }
    write_file(dir.join("h05bad.hpi"), "no");
    let mut files = GameFiles::new(dir.path());
    let first = files.mount().mounted;
    assert_eq!(first.len(), 10);
    assert!(!first.iter().any(|n| n == "h05bad.hpi"));
    assert_eq!(files.mount().mounted.len(), 12);
}

#[test]
fn an_archive_with_a_bad_header_or_footer_is_refused() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    let mut bad_magic = good.clone();
    bad_magic[0] = b'X';
    let mut bad_version = good.clone();
    bad_version[5] = 1;
    let mut lower = good.clone();
    let end = lower.len();
    lower[end - 36..end - 26].copy_from_slice(b"copyright ");
    let mut year = good.clone();
    year[end - 26..end - 22].copy_from_slice(b"ab12");
    for (name, data) in [
        ("1.hpi", &good),
        ("2.hpi", &bad_magic),
        ("3.hpi", &bad_version),
        ("4.hpi", &lower),
        ("5.hpi", &year),
    ] {
        write_file(dir.join(name), data);
    }
    let mut files = GameFiles::new(dir.path());
    assert_eq!(files.mount().mounted, ["1.hpi", "5.hpi"]);
}

#[test]
fn the_disk_comes_first_then_an_earlier_archive() {
    let dir = TempDir::new();
    write_file(dir.join("units/arm.fbi"), "disk");
    let a = [
        ("units/arm.fbi", "a"),
        ("units/core.fbi", "core a"),
        ("a/b.txt", "x"),
    ];
    let b = [
        ("units/arm.fbi", "b"),
        ("units/core.fbi", "core b"),
        ("units/only_b.fbi", "ob"),
    ];
    write_file(dir.join("a.hpi"), archive(&a, false));
    write_file(dir.join("b.hpi"), archive(&b, true));
    let mut files = GameFiles::new(dir.path());
    files.mount();
    assert_eq!(
        files.load(b"units\\arm.fbi"),
        LoadOutcome::Data(b"disk".to_vec())
    );
    assert_eq!(
        files.load(b"UNITS\\ARM.FBI"),
        LoadOutcome::Data(b"disk".to_vec())
    );
    assert_eq!(
        files.load(b"units/arm.fbi"),
        LoadOutcome::Data(b"disk".to_vec())
    );
    assert_eq!(
        files.load(b"units\\core.fbi"),
        LoadOutcome::Data(b"core a".to_vec())
    );
    // What every machine with these archives has alike: the loose file is passed over.
    assert_eq!(
        files.load_packed(b"UNITS\\ARM.FBI"),
        LoadOutcome::Data(b"a".to_vec())
    );
    write_file(dir.join("units/loose.fbi"), "disk");
    assert_eq!(files.load_packed(b"units\\loose.fbi"), LoadOutcome::Nothing);
    assert_eq!(
        files.load(b"Units\\Only_B.fbi"),
        LoadOutcome::Data(b"ob".to_vec())
    );
    // An archive path is split at `\` only, and a disk name takes both.
    assert_eq!(files.load(b"units/core.fbi"), LoadOutcome::Nothing);
    assert_eq!(files.load(b"units"), LoadOutcome::Nothing);
    assert_eq!(files.load(b""), LoadOutcome::Nothing);
    assert_eq!(files.length_by_name(b"units\\only_b.fbi"), 2);
    assert_eq!(files.length_by_name(b"units\\nothing"), 0);
}

#[test]
fn a_file_added_or_removed_is_seen_once_its_directory_is_looked_at_again() {
    let dir = TempDir::new();
    write_file(dir.join("units/arm.fbi"), "disk");
    let mut files = GameFiles::new(dir.path());
    // every lookup looks, so this is of the listings kept by modification time
    files.trust_for = Duration::ZERO;
    assert_eq!(
        files.load(b"units\\arm.fbi"),
        LoadOutcome::Data(b"disk".to_vec())
    );
    assert_eq!(files.load(b"units\\core.fbi"), LoadOutcome::Nothing);
    // the listings of the root and of units are kept now; the directory changes
    write_file(dir.join("units/core.fbi"), "core");
    assert_eq!(
        files.load(b"units\\core.fbi"),
        LoadOutcome::Data(b"core".to_vec())
    );
    std::fs::remove_file(dir.join("units/arm.fbi")).unwrap();
    assert_eq!(files.load(b"units\\arm.fbi"), LoadOutcome::Nothing);
    write_file(dir.join("maps/a.ota"), "map");
    assert_eq!(files.length_by_name(b"maps\\a.ota"), 3);
}

#[test]
fn a_trusted_look_at_a_directory_is_kept_until_it_is_forgotten() {
    let dir = TempDir::new();
    write_file(dir.join("units/arm.fbi"), "disk");
    let mut files = GameFiles::new(dir.path());
    files.trust_for = Duration::from_secs(3600);
    let disk = LoadOutcome::Data(b"disk".to_vec());
    assert_eq!(files.load(b"units\\arm.fbi"), disk);
    assert_eq!(files.load(b"units\\core.fbi"), LoadOutcome::Nothing);
    assert_eq!(files.load(b"maps\\a.ota"), LoadOutcome::Nothing);
    write_file(dir.join("units/core.fbi"), "core");
    write_file(dir.join("maps/a.ota"), "map");
    assert_eq!(files.load(b"units\\core.fbi"), LoadOutcome::Nothing);
    assert_eq!(files.load(b"maps\\a.ota"), LoadOutcome::Nothing);
    files.forget_disk();
    assert_eq!(files.length_by_name(b"units\\core.fbi"), 4);
    assert_eq!(files.length_by_name(b"maps\\a.ota"), 3);
    // What is gone is gone at once: the file itself is still looked at.
    std::fs::remove_file(dir.join("units/arm.fbi")).unwrap();
    assert_eq!(files.load(b"units\\arm.fbi"), LoadOutcome::Nothing);
    std::fs::remove_dir_all(dir.join("maps")).unwrap();
    assert_eq!(files.load(b"maps\\a.ota"), LoadOutcome::Nothing);
    assert_eq!(files.length_by_name(b"maps\\a.ota"), 0);
    // A mount looks again.
    write_file(dir.join("guis/a.gui"), "gui");
    write_file(dir.join("units/new.fbi"), "new");
    assert_eq!(files.load(b"units\\new.fbi"), LoadOutcome::Nothing);
    files.mount();
    assert_eq!(files.length_by_name(b"units\\new.fbi"), 3);
    assert_eq!(files.length_by_name(b"guis\\a.gui"), 3);
}

#[test]
fn a_new_file_is_seen_after_the_time_a_look_is_trusted() {
    let dir = TempDir::new();
    write_file(dir.join("units/arm.fbi"), "disk");
    let files = GameFiles::new(dir.path());
    assert_eq!(files.load(b"units\\core.fbi"), LoadOutcome::Nothing);
    write_file(dir.join("units/core.fbi"), "core");
    std::thread::sleep(files.trust_for + Duration::from_millis(50));
    assert_eq!(files.length_by_name(b"units\\core.fbi"), 4);
}

#[test]
fn a_listing_leaves_out_the_hidden_files_and_keeps_the_directories() {
    let dir = TempDir::new();
    write_file(dir.join("units/arm.fbi"), "disk");
    let a = [("units/arm.fbi", "a"), ("units/core.fbi", "core a")];
    let b = [("units/core.fbi", "core b"), ("units/new.fbi", "n")];
    write_file(dir.join("a.hpi"), archive(&a, false));
    write_file(dir.join("b.hpi"), archive(&b, false));
    let mut files = GameFiles::new(dir.path());
    let before = files.find(b"units\\*", -1, 1);
    assert_eq!(names(&before), [".", "..", "arm.fbi"]);
    files.mount();
    let all = files.find(b"units\\*", -1, 1);
    assert_eq!(names(&all), [".", "..", "arm.fbi", "core.fbi", "new.fbi"]);
    assert_eq!(all[3].source, FindSource::Archive(0));
    assert_eq!(all[4].source, FindSource::Archive(1));
    assert_eq!(all[3].attributes, 1);
    assert_eq!(all[3].size, 6);
    // The disk alone, and one archive at a time.
    assert_eq!(
        names(&files.find(b"units\\*", -1, 0)),
        [".", "..", "arm.fbi"]
    );
    assert_eq!(names(&files.find(b"units\\*", 1, 0)), ["new.fbi"]);
    assert_eq!(
        names(&files.find(b"units\\*", 0, 1)),
        ["core.fbi", "new.fbi"]
    );
    assert!(files.find(b"units\\*", 2, 1).is_empty());
    // A directory is never hidden.
    let root = files.find(b"*", -1, 1);
    assert_eq!(names(&root).iter().filter(|n| *n == "units").count(), 3);
    // `*.*` means `*`, and the count and the list leave out `.` and `..`.
    assert_eq!(files.find(b"units\\*.*", -1, 1), all);
    assert_eq!(files.count(b"units\\*", false), 3);
    assert_eq!(files.count(b"*", true), 3);
    assert_eq!(files.list(b"units\\*.fbi", false).len(), 3);
}

#[test]
fn a_file_is_hidden_whatever_the_case_of_the_one_before_it() {
    let dir = TempDir::new();
    let first = archive(
        &[("Units\\ArmCom.fbi", "1"), ("units\\corcom.fbi", "2")],
        false,
    );
    let second = archive(
        &[
            ("units\\ARMCOM.FBI", "3"),
            ("UNITS\\armpw.fbi", "4"),
            ("units\\corak.fbi", "5"),
            ("anims\\armpw.fbi", "6"),
        ],
        false,
    );
    write_file(dir.join("a.ccx"), &first);
    write_file(dir.join("b.ccx"), &second);
    std::fs::create_dir(dir.join("uNiTs")).unwrap();
    write_file(dir.join("uNiTs").join("ArmPW.fbi"), "on the disk");
    let mut files = GameFiles::new(dir.path());
    files.mount();
    let listed = |path: &[u8]| {
        let all = files.find(path, 0, 1);
        all.iter()
            .map(|e| (String::from_utf8_lossy(&e.name).into_owned(), e.source))
            .collect::<Vec<_>>()
    };
    let from = |at: usize, name: &str| (name.to_string(), FindSource::Archive(at));
    assert_eq!(
        listed(b"units\\*.fbi"),
        [
            from(0, "ArmCom.fbi"),
            from(0, "corcom.fbi"),
            from(1, "corak.fbi")
        ]
    );
    // The disk has the name in another directory only.
    assert_eq!(listed(b"anims\\*.fbi"), [from(1, "armpw.fbi")]);
    assert_eq!(files.length_by_name(b"UNITS\\armpw.FBI"), 11);
}

#[test]
fn a_tree_goes_depth_first_in_the_order_of_a_search() {
    let dir = TempDir::new();
    write_file(dir.join("units/arm.fbi"), "disk");
    write_file(dir.join("units/sub/deep.fbi"), "deep");
    let a = [("units/core.fbi", "c"), ("units/x/y.fbi", "y")];
    write_file(dir.join("a.hpi"), archive(&a, false));
    let mut files = GameFiles::new(dir.path());
    files.mount();
    let tree: Vec<String> = files
        .tree(b"units", b"*.fbi", -1, 1)
        .iter()
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect();
    let want = [
        "units\\arm.fbi",
        "units\\sub\\deep.fbi",
        "units\\core.fbi",
        "units\\x\\y.fbi",
    ];
    assert_eq!(tree, want);
}

#[test]
fn handles_count_successful_opens_and_seek_by_the_rules_of_each_kind() {
    let dir = TempDir::new();
    write_file(dir.join("loose.bin"), "0123456789");
    write_file(
        dir.join("a.hpi"),
        archive(&[("big.bin", "abcdefghij")], true),
    );
    let mut files = GameFiles::new(dir.path());
    files.mount();
    assert_eq!(files.open(b"nothing"), None);
    assert_eq!(files.open(b"loose.bin"), Some(1));
    assert_eq!(files.open(b"big.bin"), Some(2));
    assert_eq!((files.in_archive(1), files.in_archive(2)), (0, 1));
    assert_eq!(files.seek(1, 4), 4);
    assert_eq!(files.read(1, 100), ReadOutcome::Bytes(b"456789".to_vec()));
    assert_eq!(files.seek(1, -1), 10);
    assert_eq!(files.seek(2, 7), 0);
    assert_eq!(files.tell(2), 7);
    assert_eq!(files.read(2, 100), ReadOutcome::Bytes(b"hij".to_vec()));
    assert_eq!(files.seek(2, -1), 0);
    assert_eq!(files.tell(2), 10);
    assert_eq!(files.length(2), 10);
    assert_eq!(files.close(1), 0);
    assert_eq!(
        files.read_at(b"big.bin", 8, 5),
        ReadAtOutcome::Buffer(b"ij\0\0\0".to_vec())
    );
    assert_eq!(files.read_at(b"nothing", 0, 5), ReadAtOutcome::Nothing);
}

#[test]
fn the_loader_writes_one_line_for_each_call_and_stops_at_a_fatal_error() {
    let dir = TempDir::new();
    write_file(dir.join("t.tdf"), "[A]\n{\nx=1\n}\n");
    write_file(dir.join("ok.tdf"), "[A]{ Name = 1.5 ; name=2 ; }");
    write_file(dir.join("empty.bin"), "");
    let calls = [
        "open\tok.tdf",
        "match\tabc\tA*",
        "load\tempty.bin",
        "tdf\tok.tdf",
        "tdf\tt.tdf",
        "match\ta\ta",
    ]
    .join("\n");
    let out = crate::loader::run(dir.path(), calls.as_bytes());
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5, "{text}");
    assert_eq!(lines[0], "open\t1");
    assert_eq!(lines[1], "match\t1");
    assert_eq!(lines[2], "load\t[-1, null]");
    assert!(
        lines[3].starts_with("tdf\t{\"name\": \"root\""),
        "{}",
        lines[3]
    );
    assert_eq!(lines[4], "fatal\tnull");
}

/// Makes the system refuse to open `path` until what is returned is dropped.
#[cfg(windows)]
fn unopenable(path: &std::path::Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

#[cfg(unix)]
fn unopenable(path: &std::path::Path) -> std::path::PathBuf {
    std::fs::remove_file(path).unwrap();
    std::os::unix::fs::symlink("nowhere", path).unwrap();
    path.to_path_buf()
}

fn mounted_all(dir: &std::path::Path) -> GameFiles {
    let mut f = GameFiles::new(dir);
    let mut n = 0;
    while f.mount().mounted.len() > n {
        n = f.archive_count();
    }
    f
}

#[cfg(any(windows, unix))]
#[test]
fn an_archive_that_was_read_before_and_cannot_be_opened_is_lost() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    write_file(dir.join("a.ccx"), &good);
    write_file(dir.join("b.ccx"), &good);
    write_file(dir.join("c.ccx"), &good);
    // one that never opened is left out and is not lost
    let never = unopenable(&dir.join("c.ccx"));
    let first = mounted_all(dir.path());
    assert_eq!((first.archive_count(), first.lost().len()), (2, 0));
    // its handles go, so that the file can be locked against every other
    drop(first);
    let now = unopenable(&dir.join("b.ccx"));
    let mut second = GameFiles::new(dir.path());
    assert_eq!(second.mount().mounted, ["a.ccx"]);
    assert_eq!(second.lost(), ["b.ccx"]);
    drop((never, now));
    // one that a later pass opens is mounted behind those it should come before
    #[cfg(windows)]
    {
        assert_eq!(second.mount().mounted, ["a.ccx", "b.ccx", "c.ccx"]);
        // and one that had never opened before counts too, once a later pass has opened it
        assert_eq!(second.lost(), ["b.ccx", "c.ccx"]);
    }
}

#[test]
fn an_archive_that_was_read_before_and_is_gone_is_lost() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    let game = dir.join("game");
    std::fs::create_dir(&game).unwrap();
    for name in ["a.ccx", "b.ccx", "c.ufo"] {
        write_file(game.join(name), &good);
    }
    assert!(mounted_all(&game).lost().is_empty());
    std::fs::remove_file(game.join("a.ccx")).unwrap();
    std::fs::rename(game.join("b.ccx"), game.join("b.old")).unwrap();
    assert_eq!(mounted_all(&game).lost(), ["a.ccx", "b.ccx"]);
    // the whole folder can't be listed
    std::fs::rename(&game, dir.join("moved")).unwrap();
    assert_eq!(mounted_all(&game).lost(), ["a.ccx", "b.ccx", "c.ufo"]);
}

#[test]
fn an_archive_that_was_read_before_and_opens_but_is_refused_is_lost() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    write_file(dir.join("a.ccx"), &good);
    assert!(mounted_all(dir.path()).lost().is_empty());
    write_file(dir.join("a.ccx"), "no archive any more");
    assert_eq!(mounted_all(dir.path()).lost(), ["a.ccx"]);
}

#[test]
fn what_is_all_there_is_not_lost() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    let other = TempDir::new();
    write_file(other.join("only-there.ccx"), &good);
    assert!(mounted_all(other.path()).lost().is_empty());
    for n in 1..=12 {
        write_file(dir.join(format!("h{n:02}.hpi")), &good);
    }
    // one mount takes ten: the rest are for the next, and another game folder's are no concern of this one
    let mut once = GameFiles::new(dir.path());
    once.mount();
    assert!(mounted_all(dir.path()).lost().is_empty());
    once.mount();
    assert!(once.lost().is_empty());
    // the same file under a name that differs in case only
    std::fs::rename(dir.join("h01.hpi"), dir.join("H01.HPI")).unwrap();
    assert!(mounted_all(dir.path()).lost().is_empty());
}

#[cfg(any(windows, unix))]
#[test]
fn an_archive_first_opened_by_a_later_pass_is_lost() {
    let dir = TempDir::new();
    let good = archive(&[("a.txt", "one")], false);
    write_file(dir.join("a.ccx"), &good);
    write_file(dir.join("b.ccx"), &good);
    // no mount of the program has opened it yet
    let locked = unopenable(&dir.join("a.ccx"));
    let mut files = GameFiles::new(dir.path());
    assert_eq!(files.mount().mounted, ["b.ccx"]);
    assert!(files.lost().is_empty(), "never opened");
    drop(locked);
    #[cfg(unix)]
    {
        std::fs::remove_file(dir.join("a.ccx")).unwrap();
        write_file(dir.join("a.ccx"), &good);
    }
    // behind the one it should come before
    assert_eq!(files.mount().mounted, ["b.ccx", "a.ccx"]);
    assert_eq!(files.lost(), ["a.ccx"]);
}

/// A name from an old zip is bytes of a code page and no UTF-8. macOS takes no such name.
#[cfg(target_os = "linux")]
#[test]
fn an_archive_whose_name_is_no_utf8_is_lost_only_when_it_is_gone() {
    use std::os::unix::ffi::OsStrExt;
    let dir = TempDir::new();
    let path = dir.path().join(std::ffi::OsStr::from_bytes(b"Caf\xe9.ufo"));
    write_file(path.clone(), archive(&[("a.txt", "one")], false));
    let files = mounted_all(dir.path());
    assert_eq!((files.archive_count(), files.lost().len()), (1, 0));
    assert!(mounted_all(dir.path()).lost().is_empty());
    std::fs::remove_file(path).unwrap();
    assert_eq!(mounted_all(dir.path()).lost(), ["Caf\u{fffd}.ufo"]);
}
