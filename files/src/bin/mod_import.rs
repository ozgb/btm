//! `btm-mod-import ARCHIVE --store DIR [--name NAME] [--version VERSION] [--leave-out] [--rename FROM=TO]... [--hide PATH]...`:
//! makes a mod of the files of an `.hpi`, `.ufo`, `.ccx` or `.gp3` archive, in the mod store `DIR` (see
//! `btm_files::vfs::import`). `btm-mod-import FOLDER --store DIR` puts the mod of a folder with a `mod.json` there.
//!
//! It prints the mod digest on the standard output and everything else on the error stream.

use std::path::PathBuf;
use std::process::ExitCode;

use btm_files::vfs::{import, import_folder, ImportOptions};

const USAGE: &str =
    "usage: btm-mod-import ARCHIVE --store DIR [--name NAME] [--version VERSION] [--leave-out] [--rename FROM=TO]... [--hide PATH]...\n       btm-mod-import FOLDER --store DIR";

fn arguments() -> Option<(PathBuf, PathBuf, ImportOptions)> {
    let mut options = ImportOptions::default();
    let (mut archive, mut store) = (None, None);
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--store") => store = Some(PathBuf::from(args.next()?)),
            Some("--name") => options.name = Some(args.next()?.into_string().ok()?),
            Some("--version") => options.version = Some(args.next()?.into_string().ok()?),
            Some("--leave-out") => options.leave_out = true,
            Some("--rename") => {
                let text = args.next()?.into_string().ok()?;
                let (from, to) = text.split_once('=')?;
                options.rename.push((from.to_string(), to.to_string()));
            }
            Some("--hide") => options.hide.push(args.next()?.into_string().ok()?),
            Some(flag) if flag.starts_with("--") => return None,
            _ if archive.is_none() => archive = Some(PathBuf::from(arg)),
            _ => return None,
        }
    }
    Some((archive?, store?, options))
}

fn main() -> ExitCode {
    let Some((archive, store, options)) = arguments() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if archive.is_dir() {
        return match import_folder(&archive, &store) {
            Ok(digest) => {
                println!("{digest}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("btm-mod-import: {error}");
                ExitCode::FAILURE
            }
        };
    }
    match import(&archive, &store, &options) {
        Ok(made) => {
            for path in &made.left_out {
                eprintln!("left out, so the game's own file is used if it has one: {path}");
            }
            eprintln!("{} {}: {} files", made.name, made.version, made.parts);
            eprintln!(
                "play it with: --mod-store \"{}\" --mod-set {}",
                store.display(),
                made.digest
            );
            println!("{}", made.digest);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("btm-mod-import: {error}");
            ExitCode::FAILURE
        }
    }
}
