//! The scenario file (docs/scenario-format.md).
use super::host::{BLOCK_MAX, BLOCK_MIN};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct SlotKeys {
    pub named: bool,
    pub controller: Option<String>,
    pub side: Option<String>,
    pub team: Option<i64>,
    pub color: Option<i64>,
    pub metal: Option<f64>,
    pub energy: Option<f64>,
    pub remote: bool,
    pub metal_storage: Option<f64>,
    pub energy_storage: Option<f64>,
    pub share_metal: Option<f64>,
    pub share_energy: Option<f64>,
    pub share_mapping: Option<i64>,
    /// the player's name (`playerN.name`), for a match between people; None leaves the default name
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub line: usize,
    pub tick: u32,
    /// the frame part of an `input <tick>.<frame>` line
    pub frame: Option<u32>,
    pub text: String,
    /// the bytes of the text (a `console` line is bytes, not characters: specs/engine.md, part P1)
    pub raw: Vec<u8>,
}

/// The display size of a scenario with no `screen` line (engine-play 4.6).
pub const DEFAULT_SCREEN: (i32, i32) = (640, 480);

#[derive(Clone, Debug)]
pub struct Scenario {
    pub path: String,
    /// the file's bytes, which the engine module's `Setup` reads; empty for a scenario a menu's record made (`plan::text_of` writes one)
    pub text: Vec<u8>,
    pub game_seed: u32,
    pub crt_seed: u32,
    pub view_seed: u32,
    pub fpu_control_word: u32,
    pub ticks: u32,
    pub steps_per_frame: u32,
    pub game_type: u32,
    pub campaign: Option<String>,
    pub map: Option<String>,
    pub difficulty: u32,
    pub commander_death: u32,
    pub mapping: u32,
    pub line_of_sight: u32,
    pub los_type: u32,
    /// players of one team see what each other's units see (engine-play.md 4.2, item 5)
    pub share_sight: bool,
    pub start_random: bool,
    pub player_slots: Option<u32>,
    pub local_player: Option<u32>,
    pub frontend: bool,
    pub after_end: Option<u32>,
    pub frames: Vec<u32>,
    pub debug_keys: bool,
    /// the display size of the match: the `screen` line's pair, 640 by 480 without one (the module's `Setup` refuses any other pair)
    pub screen: (i32, i32),
    pub block_bytes: u32,
    /// the line of a `block_bytes` the manifest's range does not allow: `Setup` does not read it in a file with a `load` line, and
    /// specs/engine-core-transition.md, section 4.4, has the scenario's reading refuse it
    pub block_bad: Option<usize>,
    pub search_steps: u32,
    pub roundtrip: Vec<u32>,
    pub quirks_tamper: Option<u32>,
    pub slots: [SlotKeys; 10],
    pub spawns: Vec<Line>,
    pub orders: Vec<Line>,
    pub consoles: Vec<Line>,
    pub inputs: Vec<Line>,
    pub has_load: bool,
    pub has_save: bool,
    /// the keys the file set (to refuse a menu scenario that sets match keys)
    pub keys: HashMap<String, usize>,
}

pub fn parse_num(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, t) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()?
    } else if t.len() > 1 && t.starts_with('0') {
        i64::from_str_radix(&t[1..], 8).ok()?
    } else {
        t.parse::<i64>().ok()?
    };
    Some(if neg { -v } else { v })
}

/// The white bytes of the file's reader: blank, tab, line feed, vertical tab, form feed and carriage return.
fn is_white(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t')
}

fn trim_white_end(mut s: &[u8]) -> &[u8] {
    while let [r @ .., l] = s {
        if !is_white(*l) {
            break;
        }
        s = r;
    }
    s
}

fn trim_white(mut s: &[u8]) -> &[u8] {
    while let [f, r @ ..] = s {
        if !is_white(*f) {
            break;
        }
        s = r;
    }
    while let [r @ .., l] = s {
        if !is_white(*l) {
            break;
        }
        s = r;
    }
    s
}

/// A number of the file as its reader takes one (specs/engine.md, part P2): decimal, `0x` hexadecimal or `0` octal, up to the first byte that
/// is no digit of it, read as 32 bits unsigned: a magnitude above 4294967295 is 4294967295 whatever its sign, and `-` negates the
/// others modulo 2^32. None when there is no digit.
fn read_num(s: &[u8]) -> Option<i64> {
    let s = trim_white(s);
    let (neg, t) = match s.first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let (radix, digits) = match t {
        [b'0', b'x' | b'X', r @ ..] => (16, r),
        [b'0', r @ ..] if !r.is_empty() => (8, r),
        _ => (10, t),
    };
    let mut v: u64 = 0;
    let mut any = radix != 10 || t == b"0";
    let mut wide = false;
    for d in digits {
        let Some(n) = (*d as char).to_digit(radix) else { break };
        v = v * radix as u64 + n as u64;
        if v > u32::MAX as u64 {
            wide = true;
            v = u32::MAX as u64;
        }
        any = true;
    }
    let v = if neg && !wide { (v as u32).wrapping_neg() } else { v as u32 };
    any.then_some(v as i64)
}

/// The text of a script line: one character for each byte, so that a byte above 127 stays the byte (an `input` line's `char`).
fn latin1(b: &[u8]) -> String {
    b.iter().map(|b| *b as char).collect()
}

/// The lines of the file as the module's reader counts them: nothing after a 0x1A byte, a line cut at a NUL byte, and a line of more
/// than 511 bytes as pieces of that many, each a line of its own (`plan::kit_lines` makes the same count).
fn file_lines(text: &[u8]) -> Vec<&[u8]> {
    let text = &text[..text.iter().position(|b| *b == 0x1a).unwrap_or(text.len())];
    let mut out = Vec::new();
    for l in text.split_inclusive(|b| *b == b'\n') {
        let lf = l.last() == Some(&b'\n');
        let mut content = &l[..l.len() - usize::from(lf)];
        if lf && content.last() == Some(&b'\r') {
            content = &content[..content.len() - 1];
        }
        let mut pieces: Vec<&[u8]> = content.chunks(511).collect();
        if pieces.is_empty() || (lf && content.len() % 511 == 0) {
            pieces.push(&[]);
        }
        out.extend(pieces.into_iter().map(|p| &p[..p.iter().position(|b| *b == 0).unwrap_or(p.len())]));
    }
    out
}

/// The file's text as the module's reader sees it (P1): the lines of `file_lines`, each with its LF.
pub fn cooked_text(text: &[u8]) -> String {
    let mut out = Vec::with_capacity(text.len());
    for l in file_lines(text) {
        out.extend_from_slice(l);
        out.push(b'\n');
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A player's name as the match may hold it: at most 20 bytes, cut at a character, with no control character, and no spaces at its ends.
pub fn player_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if out.len() + c.len_utf8() > 20 {
            break;
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    out.trim().to_string()
}

/// A text value: one between double quotes is the text between them, exactly, so a name can end in a space.
fn unquote(val: &str) -> &str {
    match val.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        Some(inner) => inner,
        None => val,
    }
}

/// The scenario file as the core needs it. The module's `Setup` has judged the file (it is given first, and refuses what the
/// reference's reader refuses), so this reads the keys the core uses and refuses nothing: a line or a value it cannot use is left.
pub fn parse_bytes(path: &str, text: &[u8]) -> Scenario {
    let mut s = Scenario {
        path: path.to_string(),
        text: text.to_vec(),
        game_seed: 1,
        crt_seed: 1,
        view_seed: 1,
        fpu_control_word: 0x9001F,
        ticks: 0,
        steps_per_frame: 1,
        game_type: 2,
        campaign: None,
        map: None,
        difficulty: 1,
        commander_death: 1,
        mapping: 1,
        line_of_sight: 1,
        los_type: 1,
        share_sight: false,
        start_random: false,
        player_slots: None,
        local_player: None,
        frontend: false,
        after_end: None,
        frames: Vec::new(),
        debug_keys: false,
        screen: DEFAULT_SCREEN,
        block_bytes: 0,
        block_bad: None,
        search_steps: 0,
        roundtrip: Vec::new(),
        quirks_tamper: None,
        slots: Default::default(),
        spawns: Vec::new(),
        orders: Vec::new(),
        consoles: Vec::new(),
        inputs: Vec::new(),
        has_load: false,
        has_save: false,
        keys: HashMap::new(),
    };
    for (i, raw) in file_lines(text).into_iter().enumerate() {
        let ln = i + 1;
        // P1 steps 1 and 2: skip blanks; a line left empty or starting `#`, LF or CR is ignored; the key ends at the first white byte,
        // one byte after it is skipped whatever it is, then blanks are skipped and the value loses its trailing white space
        let t = &raw[raw.iter().take_while(|b| is_blank(**b)).count()..];
        if t.is_empty() || matches!(t[0], b'#' | b'\n' | b'\r') {
            continue;
        }
        let p = t.iter().position(|b| is_white(*b)).unwrap_or(t.len());
        let key = String::from_utf8_lossy(&t[..p]).into_owned();
        let key = key.as_str();
        let rest = t.get(p + 1..).unwrap_or(&[]);
        let valb = trim_white_end(&rest[rest.iter().take_while(|b| is_blank(**b)).count()..]);
        if valb.is_empty() {
            continue;
        }
        let val = String::from_utf8_lossy(valb).into_owned();
        let val = val.as_str();
        let num = || read_num(valb).unwrap_or(0);
        s.keys.insert(key.to_string(), ln);
        match key {
            "game_seed" => s.game_seed = num() as u32,
            "crt_seed" => s.crt_seed = num() as u32,
            "view_seed" => s.view_seed = num() as u32,
            "fpu_control_word" => s.fpu_control_word = num() as u32,
            "ticks" => s.ticks = num() as u32,
            "steps_per_frame" => s.steps_per_frame = Some(num()).filter(|v| (1..=8).contains(v)).unwrap_or(1) as u32,
            "game_type" => s.game_type = Some(num()).filter(|v| (1..=3).contains(v)).unwrap_or(2) as u32,
            "campaign" => s.campaign = Some(unquote(val).to_string()),
            "map" => s.map = Some(unquote(val).to_string()),
            "difficulty" => s.difficulty = num() as u32,
            "commander_death" => s.commander_death = num() as u32,
            "mapping" => s.mapping = num() as u32,
            "line_of_sight" => s.line_of_sight = num() as u32,
            "los_type" => s.los_type = num() as u32,
            // the mods build of los_radar reads the marks it sets
            #[cfg(feature = "mods")]
            "share_sight" => s.share_sight = num() != 0,
            "start_positions" => match val {
                "fixed" => s.start_random = false,
                "random" => s.start_random = true,
                _ => {}
            },
            "player_slots" => s.player_slots = Some(num() as u32),
            "local_player" => s.local_player = Some(num() as u32),
            "frontend" => s.frontend = num() != 0,
            "after_end" => s.after_end = Some(num() as u32),
            "frames" => {
                s.frames.extend(valb.split(|b| is_blank(*b)).filter(|w| !w.is_empty()).map(|w| read_num(w).unwrap_or(0) as u32));
            }
            "save" => s.has_save = true,
            "load" => s.has_load = true,
            "debug_keys" => s.debug_keys = num() != 0,
            "screen" => {
                let mut w = valb.split(|b| is_blank(*b)).filter(|w| !w.is_empty()).map(|w| read_num(w).unwrap_or(0) as i32);
                if let (Some(x), Some(y)) = (w.next(), w.next()) {
                    s.screen = (x, y);
                }
            }
            // 0 leaves the size to the core
            "block_bytes" => {
                let n = num();
                let ok = n == 0 || (n % 65536 == 0 && (BLOCK_MIN as i64..=BLOCK_MAX as i64).contains(&n));
                s.block_bytes = if ok { n as u32 } else { 0 };
                s.block_bad = if ok { None } else { Some(ln) };
            }
            "search_steps" => s.search_steps = num() as u32,
            "quirks_tamper" => s.quirks_tamper = Some(num() as u32),
            "roundtrip" => s.roundtrip.push(num() as u32),
            "spawn" | "order" | "console" | "input" => {
                let (tick_word, rest) = match valb.iter().position(|b| is_blank(*b)) {
                    Some(p) => (&valb[..p], &valb[p..][valb[p..].iter().take_while(|b| is_blank(**b)).count()..]),
                    None => (valb, &valb[valb.len()..]),
                };
                let (tick, frame) = match tick_word.iter().position(|b| *b == b'.') {
                    Some(d) if key == "input" => (read_num(&tick_word[..d]), read_num(&tick_word[d + 1..])),
                    _ => (read_num(tick_word), None),
                };
                let Some(tick) = tick else { continue };
                let l = Line { line: ln, tick: tick as u32, frame: frame.map(|f| f as u32), text: latin1(rest), raw: rest.to_vec() };
                match key {
                    "spawn" => s.spawns.push(l),
                    "order" => s.orders.push(l),
                    "console" => s.consoles.push(l),
                    _ => s.inputs.push(l),
                }
            }
            k if k.starts_with("player") => {
                let Some((n, sub)) = k[6..].split_once('.') else { continue };
                let Some(n) = n.parse::<usize>().ok().filter(|n| *n <= 9) else { continue };
                let sl = &mut s.slots[n];
                // a name or an AI alone does not make a slot a player's: it is of the player a slot's other keys make
                if sub != "name" && sub != "computer" {
                    sl.named = true;
                }
                // the keys that take any number hold it as a 32-bit signed int
                let f = || read_num(valb).map(|v| v as u32 as i32 as f64).or_else(|| val.parse::<f64>().ok());
                match sub {
                    "controller" => match val {
                        "ai" | "human" => sl.controller = Some(val.to_string()),
                        _ => {}
                    },
                    "side" => sl.side = Some(unquote(val).to_string()),
                    "team" => sl.team = Some(num()),
                    "color" => sl.color = Some(num()),
                    "metal" => sl.metal = Some(f().unwrap_or(0.0)),
                    "energy" => sl.energy = Some(f().unwrap_or(0.0)),
                    "remote" => sl.remote = num() != 0,
                    "metal_storage" => sl.metal_storage = f(),
                    "energy_storage" => sl.energy_storage = f(),
                    "share_metal" => sl.share_metal = f(),
                    "share_energy" => sl.share_energy = f(),
                    "share_mapping" => sl.share_mapping = Some(num()),
                    "name" => sl.name = Some(player_name(val)).filter(|v| !v.is_empty()),
                    _ => {}
                }
            }
            // the other keys are the module's (`quirks`, `pathfinder`, `ai`, `record`, the mods' keys): the core reads nothing of them
            _ => {}
        }
    }
    s
}

/// `parse_bytes` of a text: the core's own scripts (a menu's record) and the tests.
pub fn parse(path: &str, text: &str) -> Scenario {
    parse_bytes(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_value_is_read_exactly_without_its_quotes() {
        let s = parse("t", "ticks 10\ngame_type 1\ncampaign \"Core Campaign - Core Contingency \"\nmap \" Two  Spaces\"\nplayer0.side \"Core\"\n");
        assert_eq!(s.campaign.as_deref(), Some("Core Campaign - Core Contingency "));
        assert_eq!(s.map.as_deref(), Some(" Two  Spaces"));
        assert_eq!(s.slots[0].side.as_deref(), Some("Core"));
    }

    #[test]
    fn a_block_size_is_0_or_whole_pages_of_the_manifests_range() {
        let read = |v: &str| parse("t", &format!("ticks 10\nblock_bytes {v}\n")).block_bytes;
        assert_eq!(["0", "33554432", "67108864", "268435456"].map(read), [0, 33554432, 67108864, 268435456]);
        // a value outside the range is kept as 0 and its line noted: the run refuses it (`plan::refuse_scenario`)
        for v in ["-1", "65536", "33554433", "268500992", "4328521728"] {
            let s = parse("t", &format!("ticks 10\nblock_bytes {v}\n"));
            assert_eq!((s.block_bytes, s.block_bad), (0, Some(2)));
        }
    }

    #[test]
    fn the_reader_takes_what_the_module_accepts() {
        let text = b"game_seed\x0b4294967296\nview_seed 0x1ffffffff\nticks 12\x0c\n\0 junk\nmap A\0 B\ninput 3 char \xe9\n\x1aticks 99\n";
        let s = parse_bytes("t", text);
        assert_eq!((s.game_seed, s.view_seed, s.ticks), (u32::MAX, u32::MAX, 12));
        assert_eq!(s.map.as_deref(), Some("A"));
        assert_eq!((s.inputs.len(), s.inputs[0].line, s.inputs[0].text.as_str()), (1, 6, "char \u{e9}"));
    }

    #[test]
    fn numbers_read_as_32_bits() {
        let n = |s: &str| read_num(s.as_bytes());
        assert_eq!([n("-1"), n("-99999999999"), n("+7"), n("010"), n("0x10"), n("12x")], [Some(4294967295), Some(4294967295), Some(7), Some(8), Some(16), Some(12)]);
        assert_eq!([n("0x"), n("+"), n(""), n("0"), n("08")], [Some(0), None, None, Some(0), Some(0)]);
    }

    #[test]
    fn a_console_line_keeps_its_bytes() {
        let s = parse_bytes("t", b"ticks 5\nconsole 2 +give \xe9\n");
        assert_eq!(s.consoles[0].raw, b"+give \xe9");
    }

    #[test]
    fn a_line_of_511_bytes_and_a_line_without_lf() {
        let mut t = b"ticks 7\n#".to_vec();
        t.extend(std::iter::repeat_n(b'x', 509));
        t.extend(b"\nmap M");
        let s = parse_bytes("t", &t);
        assert_eq!((s.ticks, s.map.as_deref(), s.keys["map"]), (7, Some("M"), 3));
    }

    #[test]
    fn a_line_is_cut_and_lexed_as_p1_says() {
        // a lone CR line is ignored, as is one left empty after its blanks; a CR inside a line is white space
        let s = parse_bytes("t", b"ticks 5\n\rticks 99\n \t\rgame_seed 7\n\r# x\n\rconsole 2 x\nmap\x0b\x0b A \r\n");
        assert_eq!((s.ticks, s.game_seed, s.consoles.len()), (5, 1, 0));
        // one byte after the key is skipped whatever it is, and only blanks after it: the value keeps a leading VT
        assert_eq!(s.map.as_deref(), Some("\x0b A"));
        // the words of `frames` are split at blanks only
        assert_eq!(parse_bytes("t", b"frames 1 2\t3\n").frames, [1, 2, 3]);
        assert_eq!(parse_bytes("t", b"frames 1\x0b2\n").frames, [1]);
    }

    #[test]
    fn lines_are_counted_as_the_module_counts_them() {
        let lines = |t: &[u8]| file_lines(t).into_iter().map(<[u8]>::len).collect::<Vec<_>>();
        assert_eq!(lines(b""), Vec::<usize>::new());
        assert_eq!(lines(b" \t \x0b\r"), [5]);
        // a line of 511 bytes with its LF is followed by a blank line, one of 512 bytes is two lines, 1022 is two and a blank
        let l = |n: usize, lf: &str| [vec![b'x'; n], lf.as_bytes().to_vec()].concat();
        assert_eq!(lines(&l(511, "\n")), [511, 0]);
        assert_eq!(lines(&l(511, "")), [511]);
        assert_eq!(lines(&l(512, "\n")), [511, 1]);
        assert_eq!(lines(&l(1022, "\n")), [511, 511, 0]);
        // a NUL cuts the line but it counts, 0x1A ends the text, a CR before LF drops
        assert_eq!(lines(b"ab\0cd\nef\r\ngh\x1aij\nkl"), [2, 2, 2]);
        let s = parse_bytes("t", &[&l(511, "\n")[..], b"map M\n"].concat());
        assert_eq!(s.keys["map"], 3);
    }

    #[test]
    fn block_bytes_is_refused_and_the_screen_line_is_read() {
        let s = parse("t", "ticks 10\nblock_bytes 65536\n");
        assert!(crate::play::plan::refuse_scenario(&s).unwrap_err().ends_with("scenario line 2: block_bytes is out of range (status 2)"));
        assert_eq!(parse("t", "ticks 10\nscreen 1024 768\n").screen, (1024, 768));
        assert_eq!(parse("t", "ticks 10\n").screen, DEFAULT_SCREEN);
        assert!(crate::play::plan::refuse_scenario(&parse("t", "ticks 10\nscreen 640 480\n")).is_ok());
        assert!(crate::play::plan::refuse_scenario(&parse("t", "ticks 10\n")).is_ok());
    }

    #[test]
    fn a_player_name_keeps_its_quotes() {
        let s = parse("t", "ticks 10\nplayer0.name \"Ace\"\n");
        assert_eq!(s.slots[0].name.as_deref(), Some("\"Ace\""));
    }

    #[test]
    fn an_unquoted_value_keeps_its_inner_quotes() {
        let s = parse("t", "ticks 10\ncampaign Arm Campaign\nmap a \"b\" c\nplayer0.name \"\n");
        assert_eq!(s.campaign.as_deref(), Some("Arm Campaign"));
        assert_eq!(s.map.as_deref(), Some("a \"b\" c"));
        assert_eq!(s.slots[0].name.as_deref(), Some("\""));
    }
}
