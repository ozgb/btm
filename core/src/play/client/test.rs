//! The group's calls as the presentation makes them, over a view written by hand.
use super::*;
use crate::mods::machine_test::ONE_AT_A_TIME;
use crate::mods::manifest::SettingKind;
use crate::mods::session::{activate, Change, Script, Session, Setting};
use crate::mods::store::TestStore;
use crate::play::machine::Machine;
use crate::play::present::display::LiveOp;
use crate::play::present::Request;
use crate::play::view::layout::{ViewFeature, ViewPlayer, ViewUnit};

const STATE: u32 = super::super::host::SCRATCH_BASE as u32;
const EVENTS: u32 = STATE + 4096;
const BUFFER: u32 = STATE + 8192;
const BUFFER_SIZE: i32 = 32768;

struct Game {
    m: Machine,
}

impl Game {
    /// A match of the scripts, a mod each, on a map of 64 by 64 cells with the player's units 1 to 3 in sight.
    fn new(scripts: &[&str]) -> Game {
        let int = |word| setting("n", SettingKind::Int { default: 0, min: 0, max: 9 }, word);
        Game::of(scripts.iter().enumerate().map(|(i, s)| ScriptMod { name: format!("M{i}"), on: true, scripts: vec![script(s, None)], settings: vec![int(1), int(7)], ..Default::default() }).collect())
    }
    fn of(script_mods: Vec<ScriptMod>) -> Game {
        Game::in_session(Session { script_mods, ..Default::default() })
    }
    fn in_session(s: Session) -> Game {
        activate(Some(s));
        let m = Machine::new_live();
        activate(None);
        let mut g = Game { m: m.expect("the machine") };
        g.m.init_state();
        crate::play::load::begin_mods(g.m.store.data_mut(), 7);
        crate::mods::hooks::load_point(&mut g.m.store).unwrap();
        let h = g.m.store.data_mut();
        h.present = Some(Default::default());
        let put = |at: usize, v: u32| h.mem.w32(VIEW_BASE + at as u32, v);
        put(PV::tick, 1);
        put(PV::mapWidth, 64);
        put(PV::mapHeight, 64);
        put(PV::unitCount, 3);
        h.mem.w16(VIEW_BASE + (PV::players + ViewPlayer::firstUnit) as u32, 1);
        for i in 0..3u32 {
            let u = VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 * i;
            h.mem.w16(u + ViewUnit::id as u32, i as u16 + 1);
            h.mem.w8(u + ViewUnit::relation as u32, 1 | 4 | 8);
            h.mem.w32(u + ViewUnit::x as u32, (100 + i) << 16);
        }
        for (i, w) in [640, 480, 128, 32, 512, 416].into_iter().enumerate() {
            h.mem.w32(STATE + 4 * (word::SCREEN + i) as u32, w);
        }
        h.mem.w32(STATE + 4 * word::BUFFER as u32, BUFFER);
        h.mem.w32(STATE + 4 * word::BUFFER as u32 + 4, BUFFER_SIZE as u32);
        begin_match(h, "Nowhere", false);
        g
    }
    /// A frame's `Input`: the events the presentation is left with.
    fn input(&mut self, events: &[[i32; 3]]) -> Vec<[i32; 3]> {
        let mem = self.m.store.data().mem;
        for (i, w) in events.iter().flatten().enumerate() {
            mem.w32(EVENTS + 4 * i as u32, *w as u32);
        }
        let n = input(&mut self.m.store, STATE, EVENTS, events.len() as i32).unwrap();
        (0..n as u32).map(|i| [0, 4, 8].map(|w| mem.r32(EVENTS + 12 * i + w) as i32)).collect()
    }
    fn client(&mut self) -> &mut Client {
        self.m.store.data_mut().client.as_deref_mut().unwrap()
    }
    fn runs(&mut self, i: usize) -> bool {
        self.client().mods[i].inst.is_some()
    }
    /// The errors of a mod, each once, in the order of their text.
    fn said(&mut self, i: usize) -> Vec<String> {
        let mut said: Vec<String> = self.client().mods[i].said.iter().cloned().collect();
        said.sort();
        said
    }
    /// Those since the last call.
    fn says(&mut self, i: usize) -> Vec<String> {
        let said = self.said(i);
        self.client().mods[i].said.clear();
        said
    }
    fn action(&mut self) -> Vec<i32> {
        let h = self.m.store.data_mut();
        let n = action(h, BUFFER, BUFFER_SIZE);
        (0..n as u32 / 4).map(|i| h.mem.r32(BUFFER + 4 * i) as i32).collect()
    }
    fn sent(&mut self) -> usize {
        let p = self.m.store.data_mut().present.as_deref_mut().unwrap();
        std::mem::take(&mut p.requests).iter().filter(|r| matches!(r, Request::Send { .. })).count()
    }
}

fn script(text: &str, when: Option<usize>) -> Script {
    Script { name: "main.lua".into(), text: Arc::new(text.as_bytes().to_vec()), when, part: Default::default(), shown: Default::default() }
}

fn setting(name: &str, kind: SettingKind, word: u32) -> Setting {
    Setting { name: name.into(), kind, word, change: Change::Any }
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn input_is_offered_in_order_and_consumed() {
    let _one = lock();
    // the first mod takes the key T, the left button and the wheel; the second notes what it is offered
    let mut g = Game::new(&[
        "Client.on('input', function(e) return e.key == 84 or e.char == 116 or e.button == 1 or e.type == 'wheel' or e.type == 'move' end)",
        "local seen = {} Client.on('input', function(e) seen[#seen + 1] = e.type .. (e.key or e.button or e.char or '') .. (e.shift and 's' or '') .. (e.repeated and 'r' or '') .. '@' .. e.x end)
         Client.on('frame', function() local s = table.concat(seen, ' ') seen = {} if s ~= '' then error(s, 0) end end)",
    ]);
    let left = g.input(&[[4, 50, 60], [1, 16, 0], [1, 84, 0], [3, 116, 0], [1, 84, 0], [3, 116, 0], [2, 84, 0], [1, 65, 0], [3, 97, 0], [2, 65, 0], [2, 16, 0], [5, 51, 60], [6, 52, 60], [7, 52, 60], [8, 52, 60], [64, 1, 0], [65, 0, 0], [66, 0, 0], [11, 0, 0]]);
    assert_eq!(left, [[4, 50, 60], [1, 16, 0], [2, 84, 0], [1, 65, 0], [3, 97, 0], [2, 65, 0], [2, 16, 0], [7, 52, 60], [8, 52, 60], [11, 0, 0]]);
    assert_eq!(g.said(1), ["move@50 keydown16s@50 keyup84s@50 keydown65s@50 char97s@50 keyup65s@50 keyup16@50 up1@52 down2@52 up2@52 down3@52 up3@52"]);
    // the console's music commands are the presentation's
    assert_eq!(g.input(&[[13, 1, 0], [14, 2, 0], [15, 0, 0]]), [[13, 1, 0], [14, 2, 0], [15, 0, 0]]);
    // a press taken in one frame takes its release in a later one; one that was let through doesn't
    assert_eq!(g.input(&[[5, 1, 1], [7, 1, 1]]), [[7, 1, 1]]);
    assert_eq!(g.input(&[[6, 1, 1], [8, 1, 1]]), [[8, 1, 1]]);
    // a text field has the keyboard, then a dialog is open
    let state = |g: &mut Game, flags: i32| g.m.store.data().mem.w32(STATE + 4 * word::FLAGS as u32, flags as u32);
    state(&mut g, TYPING);
    assert_eq!(g.input(&[[1, 84, 0], [3, 116, 0], [2, 84, 0]]), [[1, 84, 0], [3, 116, 0], [2, 84, 0]]);
    state(&mut g, DIALOG);
    assert_eq!(g.input(&[[1, 84, 0], [5, 1, 1], [6, 1, 1], [64, 1, 0]]), [[1, 84, 0], [5, 1, 1], [6, 1, 1]]);
}

#[test]
fn actions_come_in_the_order_they_were_queued() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() UI.select({3, 1}) UI.camera(5, 6) UI.mode(2) UI.pointAt(1, 2, 3) UI.pointAt() UI.select({}) end)", "Client.on('frame', function() UI.camera(7, 8) end)"]);
    g.input(&[]);
    let all: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect();
    assert_eq!(all, [vec![1, 2, 3, 1], vec![2, 2, 5, 6], vec![3, 2, 2, 0], vec![4, 4, 1 << 16, 2 << 16, 3 << 16, -1], vec![5, 0], vec![1, 0], vec![2, 2, 7, 8]]);
}

#[test]
fn the_presentation_is_told_of_the_kept_panel_only_when_that_changes() {
    let _one = lock();
    // no script asks: no action
    let mut g = Game::new(&["Client.on('frame', function() end)"]);
    g.input(&[]);
    assert!(g.action().is_empty());
    let mut g = Game::new(&["UI.keepPanel(true)", "UI.keepPanel(true) Client.on('frame', function() UI.camera(1, 1) end)"]);
    let actions = |g: &mut Game| -> Vec<Vec<i32>> { std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect() };
    g.input(&[]);
    assert_eq!(actions(&mut g), [vec![8, 1, 1], vec![2, 2, 1, 1]]);
    // one of the two is switched off, and then the other
    g.client().defs[0].on = false;
    g.client().mods[0].stale = true;
    g.input(&[]);
    assert_eq!(actions(&mut g), [[2, 2, 1, 1]]);
    g.client().defs[1].on = false;
    g.client().mods[1].stale = true;
    g.input(&[]);
    assert_eq!(actions(&mut g), [[8, 1, 0]]);
}

#[test]
fn the_scales_are_queued_in_thousandths() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        UI.scale(1.5) UI.scale(2) UI.zoom(0.25) UI.zoom(1e9, 300, 200)
        for _, bad in ipairs({{0}, {-1}, {0 / 0}, {'x'}, {}}) do assert(not pcall(UI.scale, bad[1])) end
        assert(not pcall(UI.zoom, 1, 5))
        UI.camera(1, 1)
      end)"]);
    g.input(&[]);
    let all: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect();
    assert_eq!(all, [vec![6, 1, 1500], vec![6, 1, 2000], vec![7, 1, 250], vec![7, 3, 1_000_000, 300, 200], vec![2, 2, 1, 1]]);
}

#[test]
fn the_scales_end_with_the_mod_that_gave_them() {
    let _one = lock();
    let mut g = Game::new(&["UI.scale(2) UI.zoom(3)", "UI.zoom(4) Client.on('frame', function() error('no', 0) end)"]);
    let actions = |g: &mut Game| -> Vec<Vec<i32>> { std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect() };
    g.input(&[]);
    assert_eq!(actions(&mut g), [vec![6, 1, 2000], vec![7, 1, 3000], vec![7, 1, 4000]]);
    // the first mod is switched off, whose zoom was not the last
    g.client().defs[0].on = false;
    g.client().mods[0].stale = true;
    g.input(&[]);
    assert_eq!(actions(&mut g), [[6, 1, 1000]]);
    (0..MAX_ERRORS).for_each(|_| drop(g.input(&[])));
    assert_eq!(actions(&mut g), [[7, 1, 1000]]);
}

#[test]
fn the_pointer_follows_the_screen_to_another_size() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('input', function(e) UI.camera(e.screenX, e.screenY) end)"]);
    let mem = g.m.store.data().mem;
    g.input(&[[4, 600, 400]]);
    for (at, v) in [(word::SCREEN, 1280), (word::SCREEN + 1, 960), (word::SCREEN_POINTER, 1200), (word::SCREEN_POINTER + 1, 800)] {
        mem.w32(STATE + 4 * at as u32, v);
    }
    g.input(&[[64, 1, 0]]);
    assert_eq!([g.action(), g.action()], [[2, 2, 600, 400], [2, 2, 1200, 800]]);
}

/// A screen of 640 by 480 whose battle rect shows a view of 1024 by 832, twice as many pixels each way.
#[test]
fn a_scaled_view_has_coordinates_and_a_surface_of_its_own() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('input', function(e) UI.camera(e.x, e.y) UI.camera(e.screenX, e.screenY) end)
         Client.on('frame', function() local s = UI.state() UI.camera(s.scale * 100 // 1, s.zoom * 100 // 1) UI.camera(s.screenX, s.screenY) end)
         for i, name in ipairs({'draw', 'drawscreen'}) do Client.on(name, function() Draw.fill(-9, -9, 9999, 9999, i) end) end"]);
    let mem = g.m.store.data().mem;
    for (at, v) in [(word::RECT + 2, 1024), (word::RECT + 3, 832), (word::SCALE, 1500), (word::ZOOM, 500), (word::SCREEN_POINTER, 9), (word::SCREEN_POINTER + 1, 8)] {
        mem.w32(STATE + 4 * at as u32, v);
    }
    // in the view, the minimap's column, the bar over the view and the one under it
    g.input(&[[4, 128, 32, 0], [4, 639, 447, 0], [4, 100, 460, 0], [4, 300, 10, 0], [4, 300, 450, 0]].map(|[k, x, y, _]| [k, x, y]));
    let at: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).map(|a| a[2..].to_vec()).collect();
    let want = [[129, 33], [128, 32], [1151, 863], [639, 447], [100, 460], [100, 460], [300, 10], [300, 10], [300, 866], [300, 450], [150, 50], [9, 8]];
    assert_eq!(at, want);

    let h = g.m.store.data_mut();
    let d = &mut h.present.as_deref_mut().unwrap().disp;
    d.ensure();
    d.live = Some(Vec::new());
    view(h, 1152, 896);
    draw_layer(&mut g.m.store, STATE, 1).unwrap();
    view(g.m.store.data_mut(), 0, 0);
    g.m.store.data_mut().present.as_deref_mut().unwrap().disp.ensure();
    draw_layer(&mut g.m.store, STATE, 2).unwrap();
    let ops = g.m.store.data_mut().present.as_deref_mut().unwrap().disp.live.take().unwrap();
    let ops: Vec<String> = ops.into_iter().map(|o| match o {
        LiveOp::Line(l) => l,
        LiveOp::View(name, w, h) => format!("view {name} {w} {h}"),
        LiveOp::ShowView { view, from, to } => format!("show {view} {from:?} {to:?}"),
        _ => "other".into(),
    }).collect();
    assert_eq!(ops, ["view BATTLEVIEW 1152 896", "fill BATTLEVIEW 128 32 1152 864 1", "show BATTLEVIEW [128, 32, 1152, 864] [128, 32, 640, 448]", "fill screen 0 0 640 480 2"]);
}

#[test]
fn a_failing_mod_is_dropped_and_the_others_run_on() {
    let _one = lock();
    let mut g = Game::new(&[
        "this is no Lua",
        "local n = 0 Client.on('frame', function() n = n + 1 error('no ' .. n % 2, 0) end)",
        "Client.on('frame', function() string.find(('a'):rep(5000), ('a*'):rep(20) .. 'b') end)",
        "Client.on('frame', function() while true do end end)",
        "Client.on('frame', function() UI.camera(1, 1) end)",
    ]);
    g.input(&[]);
    assert_eq!([0, 1, 2, 3, 4].map(|i| g.runs(i)), [false, true, false, true, true]);
    assert!(g.said(3)[0].contains("instruction limit reached"), "{:?}", g.said(3));
    for _ in 0..18 {
        g.input(&[]);
    }
    assert!(g.runs(1));
    assert_eq!(g.said(1).len(), 2);
    g.input(&[]);
    assert_eq!([1, 3, 4].map(|i| g.runs(i)), [false, false, true]);
    assert_eq!(g.client().actions.len(), 20);
}

#[test]
fn the_prelude_packs_columns_out_of_a_mods_reach() {
    let _one = lock();
    let mut g = Game::new(&[
        // what a mod changes of the libraries doesn't reach it
        "assert(Prelude == nil and host == nil and column == nil and MANY == nil)
         string.pack, table.concat, table.unpack, string.rep, type = nil
         local t = PreludeTest
         local list = {}
         for i = 1, 600 do list[i] = i + 0.5 end
         Client.on('frame', function()
           local one, all, long = t.column(2.25, 600), t.column(list, 600), t.column(list, 2)
           assert(#one == 4 and #all == 2400 and long == all:sub(1, 8) and #t.column(list, 256) == 1024 and t.column({}, 0) == '')
           local why = {}
           for _, v in ipairs({{1, 2}, {1, 'x', 3}, 'x', true}) do why[#why + 1] = select(2, t.column(v, 3)) end
           why[#why + 1] = select(2, t.column(nil, 3))
           list[599] = {}
           why[#why + 1] = select(2, t.column(list, 600))
           list[599] = 599.5
           -- an error of the host and one of the module
           table.insert(why, 1, t.ask(t.host.rows, 3, {1.5}))
           table.insert(why, 1, t.ask(t.host.rows, 2, {t.column(list, 3)}))
           local said = t.ask(t.host.rows, 3, {t.column(-1.5, 3), t.column(list, 3)})
           for _, w in ipairs(why) do said = said .. '|' .. w end
           error(said, 0)
         end)",
        // the text has a load to itself
        "local n = 0 while n < 1950000 do n = n + 1 end Client.on('frame', function() UI.camera(n // 1000, 1) end)",
    ]);
    g.input(&[]);
    let list = "is neither a list of numbers nor a number";
    let want = ["[[-1.5, 1.5], [-1.5, 2.5], [-1.5, 3.5]]", "a column is not of the rows' number", "bad argument #2 (a list of integers is expected)", "has fewer than 3 numbers", "is not a list of numbers", list, list, list, "is not a list of numbers"];
    assert_eq!(g.said(0), [want.join("|")]);
    assert_eq!(g.action(), [2, 2, 1950, 1]);
}

/// The firings of the count hook, 1000 instructions each, and the time that packing columns takes a mod.
#[test]
#[ignore = "a measurement"]
fn the_cost_of_packing_columns() {
    let _one = lock();
    for (rows, columns, times) in [(1000, 4, 200), (1000, 8, 200), (8192, 8, 40), (65536, 4, 5)] {
        let mut g = Game::new(&[&format!(
            "local columns = {{}}
             for k = 1, {columns} do columns[k] = {{}} for i = 1, {rows} do columns[k][i] = i + k / 8 end end
             Client.on('frame', function()
               for _ = 1, {times} do local out = {{}} for k = 1, {columns} do out[k] = PreludeTest.column(columns[k], {rows}) end end
             end)"
        )]);
        g.input(&[]);
        let from = Instant::now();
        (0..5).for_each(|_| drop(g.input(&[])));
        let took = from.elapsed() / (5 * times);
        println!("{rows} rows of {columns}: {} instructions, {took:?}", g.client().mods[0].tally as f64 * 1000.0 / times as f64);
        assert!(g.said(0).is_empty(), "{:?}", g.said(0));
    }
}

#[test]
fn commands_stop_at_the_cap_and_at_locksteps_room() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() local n = 0 for i = 1, 600 do if Order.give({1, 2, 3, 9}, 1, 40, 0, 40) then n = n + 1 end end error(n .. ' ' .. tostring(Order.give({9}, 1, 40, 0, 40)), 0) end)"]);
    g.input(&[]);
    assert_eq!((g.sent(), g.said(0)), (512, vec!["512 false".to_string()]));
    g.client().room = Some(10);
    g.input(&[]);
    assert_eq!(g.sent(), 10);
}

#[test]
fn hooks_change_the_site_and_the_point_in_turn() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('site', function(t) return t.cx + 1, t.cz end) Client.on('count', function(t) return t.count * 2 end)", "Client.on('site', function(t) return t.cx + 1, 99 end) Client.on('count', function(t) return t.count + 1 end)", "Client.on('site', function(t) return t.cx, t.cz + 5 end)"]);
    g.input(&[]);
    let mem = g.m.store.data().mem;
    mem.w32(BUFFER, 10);
    mem.w32(BUFFER + 4, 20);
    assert_eq!(build_site(&mut g.m.store, STATE, 1, BUFFER).unwrap(), 1);
    assert_eq!([mem.r32(BUFFER), mem.r32(BUFFER + 4)], [11, 25]);
    assert_eq!(g.client().mods[1].errors, 1);
    assert_eq!(build_count(&mut g.m.store, STATE, 1, 5).unwrap(), 11);
}

#[test]
fn a_match_after_the_first_starts_the_mods_anew() {
    let _one = lock();
    let mut g = Game::new(&["count = (count or 0) + 1 Client.on('frame', function() UI.camera(count, Client.setting(2)) end)"]);
    for _ in 0..2 {
        g.input(&[]);
        assert_eq!(g.action(), [2, 2, 1, 7]);
        let h = g.m.store.data_mut();
        begin_match(h, "Nowhere", false);
    }
}

#[test]
fn the_covering_mod_draws_first() {
    let _one = lock();
    let mark = |n: i32, more: &str| format!("Client.on('draw', function() UI.camera({n}, 1) end) Client.on('drawscreen', function() UI.camera({n}, 2) end) {more}");
    let mods = [mark(1, ""), mark(2, ""), mark(3, "Client.on('frame', function() n = (n or 0) + 1 UI.cover(n == 1) end)"), mark(4, "")];
    let mut g = Game::new(&mods.each_ref().map(String::as_str));
    let drawn = |g: &mut Game, layer: i32| -> Vec<i32> {
        g.m.store.data_mut().present.as_deref_mut().unwrap().disp.ensure();
        draw_layer(&mut g.m.store, STATE, layer).unwrap();
        std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).map(|a| a[2]).collect()
    };
    g.input(&[]);
    assert_eq!((drawn(&mut g, 1), drawn(&mut g, 2)), (vec![3, 1, 2, 4], vec![1, 2, 3, 4]));
    g.input(&[]);
    assert_eq!(drawn(&mut g, 1), [1, 2, 3, 4]);
}

#[test]
fn the_layers_under_the_fog_have_callbacks_of_their_own() {
    let _one = lock();
    let mut g = Game::new(&["for i, name in ipairs({'draw', 'drawscreen', 'drawground', 'drawworld'}) do
           Client.on(name, function() Draw.fill(-9, -9, 9999, 9999, i) end)
         end"]);
    let mem = g.m.store.data().mem;
    for (i, v) in [640, 480, 128, 32, 512, 416].into_iter().enumerate() {
        mem.w32(STATE + 4 * (word::SCREEN + i) as u32, v);
    }
    g.input(&[]);
    let mut drawn = |layer: i32| {
        let d = &mut g.m.store.data_mut().present.as_deref_mut().unwrap().disp;
        d.ensure();
        d.live = Some(Vec::new());
        draw_layer(&mut g.m.store, STATE, layer).unwrap();
        lines(&mut g)
    };
    assert_eq!(drawn(1), ["fill screen 128 32 640 448 1"]);
    assert_eq!(drawn(2), ["fill screen 0 0 640 480 2"]);
    assert_eq!(drawn(3), ["fill screen 128 32 640 448 3"]);
    assert_eq!(drawn(4), ["fill screen 128 32 640 448 4"]);
    assert!(drawn(5).is_empty());
}

fn lines(g: &mut Game) -> Vec<String> {
    let d = &mut g.m.store.data_mut().present.as_deref_mut().unwrap().disp;
    let all = d.live.replace(Vec::new()).unwrap_or_default();
    all.into_iter().filter_map(|o| if let LiveOp::Line(l) = o { Some(l) } else { None }).collect()
}

#[test]
fn a_mod_can_stand_for_a_selection_box() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.on('selection', function(b) Draw.circle(b.x, b.y, b.radius, 7) return b.unit == 2 end)",
        "Client.on('selection', function(b) if b.unit == 3 then error('three', 0) end Draw.line(b.corners[1], b.corners[2], b.corners[3], b.corners[4], 8) end)",
        "Client.on('frame', function() end)",
    ]);
    let mem = g.m.store.data().mem;
    for (i, v) in [640, 480, 128, 32, 512, 416].into_iter().enumerate() {
        mem.w32(STATE + 4 * (word::SCREEN + i) as u32, v);
    }
    let record = BUFFER;
    let offer = |g: &mut Game, unit: u32| {
        for (i, v) in [unit, 280, 200, 300, 180, 320, 200, 300, 220].into_iter().enumerate() {
            mem.w32(record + 4 * i as u32, v);
        }
        let d = &mut g.m.store.data_mut().present.as_deref_mut().unwrap().disp;
        d.ensure();
        d.live = Some(Vec::new());
        let stands = selection(&mut g.m.store, record).unwrap();
        (stands, lines(g))
    };
    // before the mods run, the game's own box is drawn
    assert_eq!(offer(&mut g, 1), (false, vec![]));
    g.input(&[]);
    let circle = "circle screen 280 180 321 221 300 200 20 7".to_string();
    let line = "line screen 280 180 301 201 280 200 300 180 8".to_string();
    assert_eq!(offer(&mut g, 1), (false, vec![circle.clone(), line.clone()]));
    assert_eq!(offer(&mut g, 2), (true, vec![circle.clone(), line]));
    assert_eq!(offer(&mut g, 3), (false, vec![circle]));
    assert_eq!(g.said(1), ["three"]);
}

#[test]
fn a_failing_selection_callback_counts_one_error_a_frame() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.on('selection', function() error('always', 0) end)",
        "Client.on('selection', function() local n = 0 for i = 1, 400000 do n = n + i end return true end)",
        "Client.on('selection', function() return true end)",
    ]);
    g.m.store.data_mut().present.as_deref_mut().unwrap().disp.ensure();
    for frame in 1..=2 {
        g.input(&[]);
        for _ in 0..30 {
            assert!(selection(&mut g.m.store, BUFFER).unwrap());
        }
        assert_eq!([0, 1, 2].map(|i| g.client().mods[i].errors), [frame, frame, 0]);
    }
    assert!((0..3).all(|i| g.runs(i)));
    assert_eq!(g.said(0), ["always"]);
    assert!(g.said(1)[0].contains("instruction limit reached"));
}

#[test]
fn nano_particles_take_the_colours_given_last() {
    let _one = lock();
    let mut g = Game::new(&[
        "Draw.nano({5}) local n = 0 Client.on('frame', function() n = n + 1 if n == 4 then Draw.nano({}) end end)",
        "Draw.nano({1, 2, 3}) local n = 0 Client.on('frame', function() n = n + 1 if n == 2 then Draw.nano() elseif n == 3 then Draw.nano({9}) end end)",
        "Client.on('frame', function() if not pcall(Draw.nano, {256}) and not pcall(Draw.nano, {1, 2, 3, 4, 5, 6, 7, 8}) then error('no', 0) end end)",
    ]);
    let colours = |g: &mut Game| -> Vec<i32> { (161..165).map(|c| nano(g.m.store.data(), c)).collect() };
    assert_eq!(colours(&mut g), [161, 162, 163, 164]);
    g.input(&[]);
    assert_eq!(colours(&mut g), [1, 2, 3, 1]);
    assert_eq!(g.said(2), ["no"]);
    // the second gives its own up, and the first's are back
    g.input(&[]);
    assert_eq!(colours(&mut g), [5, 5, 5, 5]);
    g.input(&[]);
    assert_eq!(colours(&mut g), [9, 9, 9, 9]);
    drop_mod(g.m.store.data_mut(), 1, "a test", false);
    assert_eq!(colours(&mut g), [5, 5, 5, 5]);
    g.input(&[]);
    assert_eq!(colours(&mut g), [161, 162, 163, 164]);
}

#[test]
fn a_player_is_shown_in_the_colour_given_last() {
    let _one = lock();
    let mut g = Game::new(&[
        "Draw.playerColor(1, 212, 255, 30) Draw.playerColor(2, 9, 9, 9) Draw.playerColor(3, 7, 7, 7)",
        "local n = 0 Client.on('frame', function() n = n + 1 if n == 1 then Draw.playerColor(1, 1, 2, 3) else Draw.playerColor(1) end end)",
        "Client.on('frame', function()
            for _, a in ipairs({{10, 0, 0, 0}, {-1, 0, 0, 0}, {1, 256, 0, 0}, {1, 0, -1, 0}, {1, 0, 0}, {1, 0.5, 0, 0}}) do
              if pcall(Draw.playerColor, table.unpack(a)) then error('no', 0) end
            end
            error('refused', 0)
          end)",
    ]);
    // player 1 has colour 4, nobody is in slot 2, and slot 3 is open and has the colour of its number
    let player = VIEW_BASE + (PV::players + ViewPlayer::SIZE) as u32;
    let h = g.m.store.data_mut();
    h.mem.w8(player + ViewPlayer::active as u32, 1);
    h.mem.w8(player + ViewPlayer::type_ as u32, 1);
    h.mem.w8(player + ViewPlayer::color as u32, 4);
    let open = VIEW_BASE + (PV::players + ViewPlayer::SIZE * 3) as u32;
    h.mem.w8(open + ViewPlayer::active as u32, 1);
    h.mem.w8(open + ViewPlayer::color as u32, 3);
    let only = |rgb| std::array::from_fn(|c| if c == 4 { rgb } else { None });
    assert_eq!(player_colors(g.m.store.data()), only(None));
    g.input(&[]);
    assert_eq!(player_colors(g.m.store.data()), only(Some([1, 2, 3])));
    assert_eq!(g.said(2), ["refused"]);
    g.input(&[]);
    assert_eq!(player_colors(g.m.store.data()), only(Some([212, 255, 30])));
    // the player leaves: a mod that starts anew can still give what is left of it a colour
    g.m.store.data_mut().mem.w8(player + ViewPlayer::active as u32, 0);
    start_mod(&mut g.m.store, 0).unwrap();
    assert_eq!(player_colors(g.m.store.data()), only(Some([212, 255, 30])));
    drop_mod(g.m.store.data_mut(), 0, "a test", false);
    assert_eq!(player_colors(g.m.store.data()), only(None));
}

#[test]
fn a_mods_player_colour_wins_over_the_hosts() {
    let _one = lock();
    let mut g = Game::new(&["local n = 0 Client.on('frame', function() n = n + 1 if n == 1 then Draw.playerColor(1, 1, 2, 3) else Draw.playerColor(1) end end)"]);
    let player = VIEW_BASE + (PV::players + ViewPlayer::SIZE) as u32;
    let h = g.m.store.data_mut();
    h.mem.w8(player + ViewPlayer::active as u32, 1);
    h.mem.w8(player + ViewPlayer::type_ as u32, 1);
    h.mem.w8(player + ViewPlayer::color as u32, 4);
    let given = &mut h.present.get_or_insert_with(Default::default).player_colors;
    (given[4], given[6]) = (Some([212, 255, 30]), Some([9, 9, 9]));
    let shown = |g: &Game| {
        let c = player_colors(g.m.store.data());
        (c[4], c[6], c.iter().flatten().count())
    };
    assert_eq!(shown(&g), (Some([212, 255, 30]), Some([9, 9, 9]), 2));
    g.input(&[]);
    assert_eq!(shown(&g), (Some([1, 2, 3]), Some([9, 9, 9]), 2));
    g.input(&[]);
    assert_eq!(shown(&g), (Some([212, 255, 30]), Some([9, 9, 9]), 2));
}

/// The statistics screen is the presentation module's, after the match and its client mods are over.
#[test]
fn the_end_screens_keep_the_colours_of_the_match() {
    use crate::play::present::{end_match_colors, shown_player_colors};
    const END_STATE: u32 = 0x17e9_0000;
    let _one = lock();
    let mut g = Game::new(&["Draw.playerColor(1, 1, 2, 3)"]);
    let player = VIEW_BASE + (PV::players + ViewPlayer::SIZE) as u32;
    let h = g.m.store.data_mut();
    h.mem.w8(player + ViewPlayer::active as u32, 1);
    h.mem.w8(player + ViewPlayer::type_ as u32, 1);
    h.mem.w8(player + ViewPlayer::color as u32, 4);
    h.present.get_or_insert_with(Default::default).player_colors[6] = Some([9, 9, 9]);
    g.input(&[]);
    let shown = |h: &Host| {
        let c = shown_player_colors(h);
        (c[4], c[6])
    };
    let h = g.m.store.data_mut();
    h.mem.w32(END_STATE, 0);
    end_match_colors(h, true);
    let kept = (Some([1, 2, 3]), Some([9, 9, 9]));
    assert_eq!(shown(h), kept);
    // the screen is left for the menus, which show the game's colours, and opens again from a campaign's briefing
    h.mem.w32(END_STATE, -1i32 as u32);
    assert_eq!(shown(h), (None, None));
    h.mem.w32(END_STATE, 5);
    assert_eq!(shown(h), kept);
    // the next match doesn't have them
    h.present.as_mut().unwrap().match_started();
    assert_eq!(shown(h), (None, None));
    // nor do the menus after a match that was left, where the module still has an end state from before
    h.present.as_mut().unwrap().player_colors[6] = Some([9, 9, 9]);
    end_match_colors(h, false);
    assert_eq!(shown(h), (None, None));
}

#[test]
fn the_hosts_player_colour_holds_when_the_mods_are_read_anew() {
    let _one = lock();
    let mods = |digest: u8, text: &str| vec![ScriptMod { digest: [digest; 32], name: "A".into(), on: true, scripts: vec![script(text, None)], ..Default::default() }];
    let mut g = Game::of(mods(1, "Draw.playerColor(1, 1, 2, 3)"));
    let player = VIEW_BASE + (PV::players + ViewPlayer::SIZE) as u32;
    let h = g.m.store.data_mut();
    h.mem.w8(player + ViewPlayer::active as u32, 1);
    h.mem.w8(player + ViewPlayer::type_ as u32, 1);
    h.mem.w8(player + ViewPlayer::color as u32, 4);
    h.present.get_or_insert_with(Default::default).player_colors[4] = Some([212, 255, 30]);
    let shown = |g: &Game| player_colors(g.m.store.data())[4];
    g.input(&[]);
    assert_eq!(shown(&g), Some([1, 2, 3]));
    // the mod is another one, which gives no colour
    renew(g.m.store.data_mut(), mods(2, ""));
    g.input(&[]);
    assert_eq!(shown(&g), Some([212, 255, 30]));
    renew(g.m.store.data_mut(), mods(3, "Draw.playerColor(1, 4, 5, 6)"));
    g.input(&[]);
    assert_eq!(shown(&g), Some([4, 5, 6]));
    // another list of mods: none of their colours stays, also before the next frame
    renew(g.m.store.data_mut(), Vec::new());
    assert_eq!(shown(&g), Some([212, 255, 30]));
}

/// Calls the presentation's own fuel export.
fn fuel(g: &mut Game, set: Option<i64>) -> i64 {
    let i = g.m.store.data().mods[Module::Presentation as usize].instance.unwrap();
    let mut f = |name: &str| i.get_export(&mut g.m.store, name).and_then(Extern::into_func).unwrap();
    let (put, left) = (f("__fuel_set"), f("__fuel_get"));
    if let Some(n) = set {
        put.call(&mut g.m.store, &[Val::I64(n)], &mut []).unwrap();
    }
    let mut r = [Val::I64(0)];
    left.call(&mut g.m.store, &[], &mut r).unwrap();
    match r[0] {
        Val::I64(n) => n,
        _ => unreachable!(),
    }
}

#[test]
fn what_a_mod_asks_the_presentation_is_not_the_frames_cost() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() Site.test(1, {5, 5}) error('tested', 0) end)"]);
    g.m.store.data_mut().gw32(L::Game::unitDefCount, 2);
    fuel(&mut g, Some(0));
    g.input(&[]);
    assert_eq!((g.said(0), fuel(&mut g, None)), (vec!["tested".to_string()], 0));
    // a failure of the presentation in such a call ends no match
    assert!(ask(&mut g.m.store, "NoSlot", &[]).is_err());
    assert!(g.m.store.data().fatal.is_none());
}

#[test]
fn files_read_have_a_cap_though_none_is_found() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
           local n = 0
           local function more(f, ...) while n < 2000 and pcall(f, ...) do n = n + 1 end end
           more(Image.gaf, 'none.gaf', 'x', 0)
           local once = n
           n = 0
           local function each() return Image.gaf('none' .. n .. '.gaf', 'x', 0) end
           more(each)
           local gaf = pcall(each)
           local pcx, file = pcall(Image.pcx, 'none.pcx'), pcall(Client.file, 'none')
           error(once .. ' ' .. n .. ' ' .. tostring(gaf or pcx or file), 0)
         end)"]);
    g.input(&[]);
    assert_eq!(g.said(0), ["2000 1023 false"]);
}

/// A match of a set, each mod with a store of that size (0 for none), a script of its match part and a client script; and of the
/// player's own client mods.
fn with_stores(set: &[(u32, &str, &str)], own: &[&str]) -> Game {
    let ts = TestStore::new("client-store");
    let hex = |b: &[u8]| crate::mods::hex(&ts.put(b));
    let client = |s: &str| format!(r#"{{"kind": "lua", "name": "client.lua", "digest": "{}", "synced": false}}"#, hex(s.as_bytes()));
    let mut args = crate::mods::input::LaunchArgs::default();
    args.store = Some(ts.dir.to_string_lossy().into_owned());
    let list = set.iter().enumerate().map(|(i, (size, script, view))| {
        let (part, store) = (hex(script.as_bytes()), if *size > 0 { format!(r#", "store": {size}"#) } else { String::new() });
        let m = format!(r#"{{"format": 1, "name": "S{i}", "version": "1", "parts": [{{"kind": "lua", "name": "match.lua", "digest": "{part}"}}, {}], "lua_memory": 16777216{store}}}"#, client(view));
        ts.put(m.as_bytes())
    });
    args.mod_set = Some(list.collect());
    args.client_mods = own.iter().enumerate().map(|(i, s)| ts.put(format!(r#"{{"format": 1, "name": "C{i}", "version": "1", "parts": [{}]}}"#, client(s)).as_bytes())).collect();
    let s = session::start(&args, None, None).unwrap();
    Game::in_session(s)
}

/// Puts bytes at the start of the store of the set's mod `i`.
fn put_store(g: &Game, i: i32, bytes: &[u8]) {
    let h = g.m.store.data();
    h.mem.write(crate::mods::hooks::store_of(h, i).unwrap().0, bytes);
}

/// Gives what `f` returns as the text of an error, a frame's.
const SAY: &str = "local function say(f) Client.on('frame', function() local t = table.pack(f()) for i = 1, t.n do t[i] = tostring(t[i]) end error(table.concat(t, ' '), 0) end) end ";

#[test]
fn a_script_reads_the_store_of_its_own_mod() {
    let _one = lock();
    let reads = format!("{SAY} loaded = Store.load() say(function()
        local v = Store.load()
        return loaded.who, v.who, v[1], v[2][1.5], v[true], v[2].deep.x, math.type(v.f), Store.size(), string.unpack('<I4', Store.read(0, 4)), #Store.read(0, Store.size()),
          Store.read(Store.size(), 0) == '', Store.read(1, Store.size()), Store.read(-1, 1), Store.read(0, -1), Store.write, Store.save
      end)");
    let none = format!("{SAY} say(function() return Store.size(), Store.read(0, 0), Store.load() end)");
    let asks = format!("{SAY} say(function()
        local function why(f, ...) local ok, e = pcall(f, ...) return tostring(ok) .. ' ' .. e .. ';' end
        return why(Store.load, nil, 0), why(Store.size, nil, 1), why(Store.read, 0, 4, nil, 0), why(Store.load, 0), why(Store.size, 0), why(Store.read, 0, 0, 4), why(Store.read, 'x', 4), why(Store.read, 1.5, 4), Store.load(nil), Store.read(0.0, 4.0) == ('\\0'):rep(4)
      end)");
    let write = |who: &str| format!("Store.save({{'one', {{[1.5] = 'half', deep = {{x = 'y'}}}}, [true] = false, f = 2.0, who = '{who}'}})");
    let mut g = with_stores(&[(200, &write("A"), &reads), (300, &write("BB"), &reads), (0, "", &none), (8, "", &asks)], &[&none]);
    g.input(&[]);
    let nils = "true nil nil nil nil nil";
    assert_eq!(g.said(0), [format!("A A one half false y float 200 111 200 {nils}")]);
    assert_eq!(g.said(1), [format!("BB BB one half false y float 300 112 300 {nils}")]);
    assert_eq!(g.said(2), ["nil nil nil"]);
    let past = "too many arguments: a client script reads the store of its own mod only, and names none;";
    let int = "is not a 32-bit integer;";
    assert_eq!(g.said(3), [format!("false Store.load: {past} false Store.size: {past} false Store.read: {past} false Store.load: {past} false Store.size: {past} false Store.read: {past} false Store.read: argument 1 {int} false Store.read: argument 1 {int} nil true")]);
    assert_eq!(g.said(4), ["nil nil nil"]);
}

#[test]
fn a_frame_reads_the_store_as_the_match_left_it() {
    let _one = lock();
    let mut g = with_stores(&[(64, "Store.save('one')", &format!("{SAY} say(function() local v = Store.load() if v ~= last then last = v return v end end)"))], &[]);
    g.input(&[]);
    put_store(&g, 0, b"\x08\0\0\0\x05\x03\0\0\0two");
    g.input(&[]);
    // the scripts read it while they load too, when they start late
    put_store(&g, 0, b"\x0a\0\0\0\x05\x05\0\0\0three");
    let said = g.said(0);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.contains(&"one".to_string()) && said.contains(&"two".to_string()), "{said:?}");
    g.client().defs[0].scripts[0].text = Arc::new(b"local v = Store.load() Client.on('frame', function() error(v, 0) end)".to_vec());
    g.client().mods[0].stale = true;
    g.input(&[]);
    assert_eq!(g.said(0), ["three"]);
}

/// The match's own runtime and a client script's read the same bytes alike, those that hold no value too.
#[test]
fn a_store_is_read_as_in_the_match() {
    const SIZE: u32 = 1024;
    let _one = lock();
    let holds = |len: u32, bytes: &[u8]| [&len.to_le_bytes()[..], bytes].concat();
    let broken = "false bad store encoding";
    let cases = [
        (holds(0, b""), "true nil"),
        (holds(1, b"\0"), "true nil"),
        (holds(1, b"\x02"), "true true"),
        (holds(9, b"\x04\0\0\0\0\0\0\0\x80"), "true -0.0"),
        (holds(7, b"\x06\x01\0\0\0\x01\x02"), "true table"),
        (holds(1, b"\x07"), broken),                                 // no such tag
        (holds(2, b"\x02\x02"), broken),                             // bytes left over
        (holds(SIZE - 4, b"\x02"), broken),                          // as many as the store has
        (holds(SIZE - 3, b"\x02"), broken),                          // more than the store has
        (holds(u32::MAX, b"\x02"), broken),
        (holds(5, b"\x05\x01\0\0\0"), broken),                       // a string that is cut off
        (holds(9, b"\x06\x02\0\0\0\x02\x02\x02\x02"), broken),       // a key twice
        (holds(9, b"\x06\x02\0\0\0\x02\x02\x01\x02"), broken),       // keys out of order
        (holds(7, b"\x06\x01\0\0\0\0\x02"), broken),                 // nil as a key
        (holds(7, b"\x06\x01\0\0\0\x02\0"), broken),                 // nil as a value
        (holds(14, b"\x06\x01\0\0\0\x04\0\0\0\0\0\0\xf0\x3f"), broken), // 1.0 as a key
    ];
    let texts: Vec<String> = cases.iter().map(|(b, _)| format!("'{}'", b.iter().map(|x| format!("\\{x:03}")).collect::<String>())).collect();
    const LOAD: &str = "local function load() local ok, v = pcall(Store.load) return tostring(ok) .. ' ' .. (type(v) == 'table' and 'table' or tostring(v)) end ";
    let in_match = format!("{LOAD} local all = {{}} for i, b in ipairs({{{}}}) do Store.write(0, b) all[i] = load() end Store.write(256, table.concat(all, ';'))", texts.join(", "));
    let mut g = with_stores(&[(SIZE, &in_match, &format!("{SAY} {LOAD} say(load)"))], &[]);
    let at = crate::mods::hooks::store_of(g.m.store.data(), 0).unwrap().0;
    let want: Vec<&str> = cases.iter().map(|c| c.1).collect();
    let answers = g.m.store.data().mem.read(at + 256, SIZE as usize - 256);
    assert_eq!(String::from_utf8_lossy(&answers).trim_end_matches('\0'), want.join(";"));
    for (i, (bytes, want)) in cases.iter().enumerate() {
        put_store(&g, 0, bytes);
        g.input(&[]);
        assert_eq!(g.said(0), [*want], "case {i}");
        g.client().mods[0].said.clear();
    }
}

/// The largest store that a manifest can give, full of tables, entries or strings, which cost much to read, is read in one call of a callback.
#[test]
fn a_full_store_is_read_within_a_callbacks_fuel() {
    const SIZE: usize = 1_048_576;
    let _one = lock();
    let table = |n: usize, pair: &dyn Fn(usize) -> Vec<u8>| {
        let mut b = [&b"\0\0\0\0\x06"[..], &(n as u32).to_le_bytes()].concat();
        (0..n).for_each(|i| b.extend(pair(i)));
        let len = b.len() as u32 - 4;
        b[..4].copy_from_slice(&len.to_le_bytes());
        b
    };
    let key = |i: usize| [&b"\x03"[..], &(i as u64 + 1).to_le_bytes()].concat();
    let name = |i: usize| [&b"\x05\x03\0\0\0"[..], &[1 + (i >> 14) as u8, 1 + (i >> 7 & 127) as u8, 1 + (i & 127) as u8]].concat();
    let stores = [
        (table(104_800, &|i| [&key(i)[..], b"\x02"].concat()), "104800"),
        (table(116_500, &|i| [&name(i)[..], b"\x02"].concat()), "116500"),
        (table(74_890, &|i| [&key(i)[..], b"\x06\0\0\0\0"].concat()), "74890"),
    ];
    // more than one goes past what a frame's callbacks may take, so a mod each
    let count = format!("{SAY} say(function() local n, v = 0, Store.load() for _ in next, v do n = n + 1 end v = nil return n end)");
    let set = vec![(SIZE as u32, "", count.as_str()); stores.len()];
    let mut g = with_stores(&set, &[]);
    for (i, (b, _)) in stores.iter().enumerate() {
        assert!(b.len() <= SIZE && b.len() > SIZE - 1024, "{}", b.len());
        put_store(&g, i as i32, b);
    }
    g.input(&[]);
    for (i, (_, want)) in stores.iter().enumerate() {
        assert_eq!(g.said(i), [*want]);
    }
}

#[test]
fn the_bytes_read_of_a_store_have_a_cap() {
    let _one = lock();
    let script = format!("{SAY} say(function()
        local n = 0
        while pcall(Store.read, 0, Store.size()) do n = n + 1 end
        return n, Store.read(0, 0) == '', select(2, pcall(Store.load))
      end)");
    let mut g = with_stores(&[(1_048_576, "Store.save('x')", &script)], &[]);
    for _ in 0..2 {
        g.input(&[]);
        assert_eq!(g.said(0), ["64 true Store.load: more than 67108864 bytes of the store are read in a frame"]);
    }
}

#[test]
fn the_costs_of_a_frame_have_caps() {
    let _one = lock();
    let mut g = Game::new(&[
        "local s = {} for i = 1, 512 do s[i] = 5 end
         Client.on('frame', function() local n = 0 while pcall(Site.test, 1, s) do n = n + 1 end error(n .. ' ' .. select(2, pcall(Site.test, 1, s)), 0) end)",
        "local u = {} for i = 1, 6553 do u[i] = i end
         Client.on('frame', function() local n = 0 while pcall(UI.select, u) do n = n + 1 end error(n .. ' ' .. select(2, pcall(UI.select, u)), 0) end)",
    ]);
    g.m.store.data_mut().gw32(L::Game::unitDefCount, 2);
    for _ in 0..2 {
        g.input(&[]);
        while !g.action().is_empty() {}
    }
    assert_eq!(g.said(0), ["64 Site.test: more than 16384 sites are tested in a frame"]);
    assert_eq!(g.said(1), ["9 UI.select: more than 65536 numbers are queued in actions"]);
}

#[test]
fn another_players_units_show_what_the_panel_does() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local u, p = View.units({'health', 'kills', 'order'}), View.players({'metal', 'energy'})
        local t = {}
        for i = 1, u.n do t[i] = u.health[i] .. ',' .. u.kills[i] .. ',' .. u.order[i] end
        for i = 1, p.n do t[#t + 1] = p.metal[i] .. ',' .. p.energy[i] end
        error(table.concat(t, ' '), 0)
    end)"]);
    const DEFS: u32 = 0x40_0000;
    let h = g.m.store.data_mut();
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    for ty in 0..3u32 {
        h.mem.w32(h.blk(DEFS) + L::UnitDef::SIZE * ty + L::UnitDef::flags1, if ty == 2 { 1 << 14 } else { 0 });
    }
    // the player's own, one it controls, and two others', of which the second's type hides its health
    h.mem.w32(VIEW_BASE + PV::unitCount as u32, 4);
    for (i, (relation, ty)) in (0u32..).zip([(1u8, 2u16), (4, 2), (2, 1), (8, 2)]) {
        let u = VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 * i;
        h.mem.w8(u + ViewUnit::relation as u32, relation);
        h.mem.w16(u + ViewUnit::unitDefIndex as u32, ty);
        h.mem.w16(u + ViewUnit::health as u32, 90);
        h.mem.w16(u + ViewUnit::killCount as u32, 5);
        h.mem.w8(u + ViewUnit::orderKind as u32, 26);
    }
    for i in 0..3u32 {
        let p = VIEW_BASE + PV::players as u32 + ViewPlayer::SIZE as u32 * i;
        h.mem.w8(p + ViewPlayer::active as u32, 1);
        h.mem.w8(p + ViewPlayer::allied as u32, (i < 2) as u8);
        h.gw32(L::Game::players + L::Player::SIZE * i + L::Player::metal, 70f32.to_bits());
    }
    h.mem.wf32(VIEW_BASE + (PV::players + ViewPlayer::metal) as u32, 70.0);
    g.input(&[]);
    assert_eq!(g.said(0), ["90,5,26 90,5,26 90,0,0 -1,0,0 70,0 0,0 0,0"]);
}

#[test]
fn damage_is_told_where_the_minimap_shows_it() {
    use crate::play::view::layout::ViewBlip;
    let _one = lock();
    // a script tells from the numbers alone which units were damaged since its last frame
    let mut g = Game::new(&["local was, tick = {}, 0
      Client.on('frame', function()
        local u, hit, passed = View.units({'id', 'damaged', 'health'}), {}, Client.tick() - tick
        for i = 1, u.n do
          local id, d = u.id[i], u.damaged[i]
          if (was[id] or -1) >= 0 and d > math.max(was[id] - passed, 0) then hit[#hit + 1] = id end
          was[id] = d
        end
        tick = tick + passed
        error(table.concat(u.damaged, ',') .. ' ' .. table.concat(u.health, ',') .. ' hit ' .. table.concat(hit, ','), 0)
    end)"]);
    const DEFS: u32 = 0x40_0000;
    let h = g.m.store.data_mut();
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    h.mem.w32(h.blk(DEFS) + L::UnitDef::SIZE * 2 + L::UnitDef::flags1, 1 << 14);
    h.mem.w32(VIEW_BASE + PV::unitCount as u32, 5);
    let mem = h.mem;
    let unit = |i: u32, f: usize| VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 * i + f as u32;
    // the player's own, one it controls, and three others'; the second type hides its health. The minimap has the fourth, but neither the
    // third, whose health is told, nor the last
    for (i, (relation, ty)) in (0u32..).zip([(1u8, 2u16), (4, 2), (0, 1), (0, 2), (0, 2)]) {
        mem.w16(unit(i, ViewUnit::id), i as u16 + 1);
        mem.w8(unit(i, ViewUnit::relation), relation);
        mem.w16(unit(i, ViewUnit::unitDefIndex), ty);
        mem.w16(unit(i, ViewUnit::health), 90);
    }
    mem.w32(VIEW_BASE + PV::blipCount as u32, 1);
    mem.w16(VIEW_BASE + (PV::blips + ViewBlip::id) as u32, 4);
    let mut told = |tick: u32, damaged: [u8; 5]| -> String {
        mem.w32(VIEW_BASE + PV::tick as u32, tick);
        for (i, d) in (0u32..).zip(damaged) {
            mem.w8(unit(i, ViewUnit::recentlyDamaged), d);
        }
        if let Some(m) = g.client().mods.first_mut() {
            m.said.clear();
            m.errors = 0;
        }
        g.input(&[]);
        g.said(0).remove(0)
    };
    assert_eq!(told(1, [240, 0, 7, 200, 9]), "240,0,7,200,-1 90,90,90,-1,-1 hit ");
    // three ticks later the first was damaged once more, one runs on, one ran out, and the fourth was damaged a tick ago
    assert_eq!(told(4, [240, 0, 4, 239, 240]), "240,0,4,239,-1 90,90,90,-1,-1 hit 1,4");
    assert_eq!(told(9, [235, 238, 0, 234, 235]), "235,238,0,234,-1 90,90,90,-1,-1 hit 2");
}

#[test]
fn a_view_above_the_stock_limit_is_read_where_its_tables_are() {
    use crate::play::view::layout::{ViewBlip, ViewOrder};
    use crate::play::view::tables::{Tables, RECORD};
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local u, o, c = View.units({'id'}), View.orders(9001, {'kind'}), View.contacts({'id'})
        Order.give({3, 700, 701, 1200}, 1, 40, 0, 40)
        error(u.n .. ',' .. u.id[u.n] .. ' ' .. o.n .. ',' .. o.kind[1] .. ' ' .. c.n .. ',' .. c.id[1], 0)
    end)"]);
    let t = Tables::of_limit(1500);
    let h = g.m.store.data_mut();
    for (i, w) in t.record().iter().enumerate() {
        h.mem.w32(VIEW_BASE + (RECORD + 4 * i) as u32, *w);
    }
    h.mem.w32(VIEW_BASE + PV::unitCount as u32, 9001);
    for i in 0..9001 {
        let u = VIEW_BASE + (t.units + ViewUnit::SIZE * i) as u32;
        h.mem.w16(u + ViewUnit::id as u32, i as u16 + 1);
        h.mem.w8(u + ViewUnit::relation as u32, 1 | 4 | 8);
    }
    let last = VIEW_BASE + (t.units + ViewUnit::SIZE * 9000) as u32;
    let order = PV::orders_N + 5;
    h.mem.w32(last + ViewUnit::firstOrder as u32, order as u32);
    h.mem.w32(last + ViewUnit::orderCount as u32, 1);
    h.mem.w8(VIEW_BASE + (t.orders + ViewOrder::SIZE * order + ViewOrder::kind) as u32, 13);
    h.mem.w32(VIEW_BASE + PV::blipCount as u32, 1);
    let blip = VIEW_BASE + t.blips as u32;
    h.mem.w16(blip + ViewBlip::id as u32, 12000);
    h.mem.w8(blip + ViewBlip::flags as u32, 1);
    g.input(&[]);
    assert_eq!(g.said(0), ["9001,9001 1,13 1,12000"]);
    assert_eq!(g.sent(), 3);
}

const F10: [i32; 3] = [1, 121, 0];

/// A click on line `line` of the open menu of `rows` rows, all shown, `x` pixels from its left edge.
fn click(rows: i32, line: i32, x: i32) -> [[i32; 3]; 2] {
    let top = (32 + 448 - (24 + 20 + 16 * rows)) / 2;
    let (x, y) = (128 + (512 - 360) / 2 + x, top + 24 + 16 * line + 8);
    [[5, x, y], [6, x, y]]
}

/// A mod that says its settings each frame and when it started, with a switch for a second script.
fn told(digest: u8) -> ScriptMod {
    let settings = vec![
        setting("extra", SettingKind::Bool { default: false }, 0),
        setting("size", SettingKind::Int { default: 8, min: 0, max: 9 }, 8),
        setting("key", SettingKind::Choice { default: 0, choices: vec!["x".into(), "c".into()] }, 0),
        Setting { change: Change::BeforeMatch, ..setting("snow", SettingKind::Bool { default: true }, 1) },
        Setting { change: Change::Never, ..setting("rules", SettingKind::Bool { default: true }, 1) },
    ];
    let main = "local size = Client.setting(2) Client.on('frame', function() n = (n or 0) + 1 UI.camera(size * 10 + Client.setting(3), extra or 0) UI.mode(n % 10 + 1) end)";
    ScriptMod { digest: [digest; 32], name: "Told".into(), on: true, scripts: vec![script(main, None), script("extra = 5", Some(0))], settings, ..Default::default() }
}

#[test]
fn the_menu_changes_a_setting_and_starts_its_mod_anew() {
    let _one = lock();
    let mut g = Game::of(vec![told(1), ScriptMod { digest: [2; 32], ..told(2) }]);
    let frame = |g: &mut Game, events: &[[i32; 3]]| -> (usize, Vec<i32>) {
        let left = g.input(events).len();
        let mut all: Vec<Vec<i32>> = std::iter::from_fn(|| Some(g.action()).filter(|a| !a.is_empty())).collect();
        all.truncate(2);
        (left, all.iter().flat_map(|a| a[2..4].to_vec()).collect())
    };
    // closed, the presses are the game's
    assert_eq!(frame(&mut g, &click(10, 1, 30)), (2, vec![80, 0, 2, 0]));
    assert_eq!(frame(&mut g, &[F10, [2, 121, 0]]), (1, vec![80, 0, 3, 0]));
    // the first mod's rows are its switch and four settings
    assert_eq!(frame(&mut g, &click(10, 1, 30)), (0, vec![80, 5, 2, 0]));
    assert_eq!(g.client().mods[1].start_tick, 1);
    assert_eq!(g.client().defs[1].settings[0].word, 0);
    // up to the limit, and not past it
    assert_eq!(frame(&mut g, &click(10, 2, 350)).1, [90, 5, 2, 0]);
    assert_eq!(frame(&mut g, &click(10, 2, 350)).1, [90, 5, 3, 0]);
    assert_eq!(frame(&mut g, &[&[[1, 16, 0]][..], &click(10, 2, 215), &[[2, 16, 0]]].concat()).1, [0, 5, 2, 0]);
    // a click beside the buttons changes no number
    assert_eq!(frame(&mut g, &click(10, 2, 100)).1, [0, 5, 3, 0]);
    assert_eq!(frame(&mut g, &click(10, 3, 215)).1, [1, 5, 2, 0]);
    // one that is for the next match
    assert_eq!(frame(&mut g, &click(10, 4, 30)).1, [1, 5, 3, 0]);
    // outside the panel, and with a dialog open, the presses are the game's
    assert_eq!(frame(&mut g, &[[5, 130, 40], [6, 130, 40]]).0, 2);
    let state = |g: &mut Game, flags: i32| g.m.store.data().mem.w32(STATE + 4 * word::FLAGS as u32, flags as u32);
    state(&mut g, DIALOG);
    assert_eq!(frame(&mut g, &click(10, 1, 30)).0, 2);
    state(&mut g, 0);
    // Escape closes it once, and the characters and repeats of that press go too
    assert_eq!(frame(&mut g, &[[1, 27, 0], [3, 27, 0], [1, 27, 0], [3, 27, 0]]).0, 0);
    assert_eq!(frame(&mut g, &[[1, 27, 0], [3, 27, 0], [2, 27, 0], [1, 27, 0], [3, 27, 0]]).0, 3);
    assert_eq!(frame(&mut g, &click(10, 1, 30)).0, 2);
    // the next match has what was set
    begin_match(g.m.store.data_mut(), "Nowhere", false);
    assert_eq!(frame(&mut g, &[]).1, [1, 5, 2, 0]);
}

#[test]
fn the_menu_switches_a_mod_off_and_starts_a_dropped_one() {
    let _one = lock();
    let broken = ScriptMod { digest: [3; 32], name: "Broken".into(), on: true, scripts: vec![script("error('no')", Some(0))], settings: vec![setting("run", SettingKind::Bool { default: true }, 1)], ..Default::default() };
    let cover = ScriptMod { digest: [4; 32], name: "Cover".into(), on: true, scripts: vec![script("Client.on('frame', function() UI.cover(true) end)", None)], ..Default::default() };
    let mut g = Game::of(vec![broken, cover]);
    g.input(&[F10]);
    assert_eq!((g.runs(0), g.runs(1), covers(g.m.store.data_mut(), STATE)), (false, true, 1));
    g.input(&click(3, 2, 100));
    assert_eq!((g.runs(1), covers(g.m.store.data_mut(), STATE)), (false, 0));
    g.input(&click(3, 2, 100));
    assert_eq!((g.runs(1), covers(g.m.store.data_mut(), STATE)), (true, 1));
    // off and on again, it is tried again; with its script off, it has nothing to run
    let said = |g: &mut Game| (g.client().mods[0].def.used().count(), g.runs(0));
    g.input(&click(3, 1, 100));
    assert_eq!(said(&mut g), (0, false));
    g.client().defs[0].scripts[0] = script("", Some(0));
    g.input(&click(3, 1, 100));
    assert_eq!(said(&mut g), (1, true));
}

#[test]
fn a_client_script_requires_a_library_and_a_new_start_runs_it_again() {
    let _one = lock();
    let library = Script { name: "size".into(), ..script("local n = Client.setting(1) return {twice = function() n = n * 2 return n end}", None) };
    let main = "local size = require('size') Client.on('frame', function() UI.camera(size.twice(), require('size').twice()) end)";
    let of = |digest: u8, libraries: Vec<Script>| ScriptMod { digest: [digest; 32], name: "Sized".into(), on: true, scripts: vec![script(main, None)], libraries, settings: vec![setting("n", SettingKind::Int { default: 3, min: 0, max: 9 }, 3)], ..Default::default() };
    let mut g = Game::of(vec![of(9, vec![library]), of(10, Vec::new())]);
    g.input(&[]);
    assert_eq!(g.action()[2..4], [6, 12]);
    assert!(g.runs(0) && !g.runs(1), "the second mod has no such library");
    begin_match(g.m.store.data_mut(), "Nowhere", false);
    g.input(&[]);
    assert_eq!(g.action()[2..4], [6, 12]);
}

#[test]
fn a_mod_switched_off_gives_up_its_nano_colours() {
    let _one = lock();
    let mut g = Game::of(vec![ScriptMod { digest: [8; 32], name: "Nano".into(), on: true, scripts: vec![script("Draw.nano({5})", None)], ..Default::default() }]);
    g.input(&[F10]);
    assert_eq!(nano(g.m.store.data(), 161), 5);
    g.input(&click(1, 0, 100));
    assert_eq!(nano(g.m.store.data(), 161), 161);
    g.input(&click(1, 0, 100));
    assert_eq!(nano(g.m.store.data(), 161), 5);
}

#[test]
fn a_menu_longer_than_the_view_scrolls() {
    let _one = lock();
    let int = |i: usize| setting(&format!("s{i}"), SettingKind::Bool { default: false }, 0);
    let mut g = Game::of(vec![ScriptMod { digest: [5; 32], name: "Long".into(), on: true, scripts: vec![script("", None)], settings: (0..40).map(int).collect(), ..Default::default() }]);
    let on = |g: &mut Game| -> Vec<usize> { g.client().defs[0].settings.iter().enumerate().filter(|(_, s)| s.word != 0).map(|(i, _)| i).collect() };
    // 416 - 16 - 44 pixels show 22 rows of 41
    let at = |line: i32| click(22, line, 100);
    g.input(&[F10]);
    g.input(&at(1));
    g.input(&[[4, 400, 240], [64, -1000, 0]]);
    g.input(&at(21));
    g.input(&[[4, 400, 240], [64, 1, 0]]);
    g.input(&at(21));
    assert_eq!(on(&mut g), [0, 38, 39]);
}

#[test]
fn starting_failing_mods_again_uses_bounded_memory() {
    let _one = lock();
    let one = |digest: u8, text: &str| ScriptMod { digest: [digest; 32], name: "Fails".into(), on: true, scripts: vec![script(text, None)], ..Default::default() };
    let trap = "Client.on('frame', function() string.find(('a'):rep(5000), ('a*'):rep(20) .. 'b') end)";
    let mut g = Game::of(vec![one(6, "error('no')"), one(7, trap)]);
    g.input(&[F10]);
    // an instance that ended with an error is used again
    for _ in 0..12 {
        g.input(&click(2, 0, 100));
        assert!(g.client().spare.len() <= 1);
    }
    // each off and on is one more trap, up to the limit
    for _ in 0..12 {
        g.input(&click(2, 1, 100));
        g.input(&click(2, 1, 100));
    }
    assert_eq!((g.client().traps[1], g.runs(1)), (MAX_TRAPS, false));
}

/// Nothing of a mod's state is left when its folder changed, and the other mods run on.
#[test]
fn a_mod_that_is_another_than_it_was_starts_anew() {
    let _one = lock();
    let one = |digest: u8, name: &str, text: &str| ScriptMod { digest: [digest; 32], name: name.into(), on: true, scripts: vec![script(text, None)], ..Default::default() };
    let counts = "n = 0 Client.on('frame', function() n = n + 1 UI.cover(n > 1) end)";
    let covered = |g: &mut Game| {
        g.input(&[]);
        (g.runs(0), covers(g.m.store.data_mut(), STATE))
    };
    let mut g = Game::of(vec![one(1, "A", "error('no')"), one(2, "B", counts)]);
    assert_eq!((covered(&mut g), covered(&mut g)), ((false, 0), (false, 1)));
    assert!(author::failed());
    assert_eq!(renew(g.m.store.data_mut(), vec![one(9, "A", ""), one(2, "B", counts)]), ["A"]);
    assert_eq!(covered(&mut g), (true, 1));
    assert_eq!(renew(g.m.store.data_mut(), vec![one(9, "A", ""), one(8, "B", counts)]), ["B"]);
    assert_eq!((covered(&mut g), covered(&mut g)), ((true, 0), (true, 1)));
    assert!(renew(g.m.store.data_mut(), vec![one(9, "A", ""), one(8, "B", counts)]).is_empty());
    // another list of mods: all of them
    assert_eq!(renew(g.m.store.data_mut(), vec![one(8, "B", counts)]), ["B"]);
    assert_eq!((covered(&mut g), covered(&mut g)), ((true, 0), (true, 1)));
    assert_eq!(g.client().mods.len(), 1);
}

#[test]
fn errors_and_costs_are_drawn_over_the_battle() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() end)"]);
    author::forget(None);
    let drawn = |g: &mut Game| {
        g.input(&[]);
        let h = g.m.store.data_mut();
        h.present.as_deref_mut().unwrap().disp.live = Some(Vec::new());
        author::draw(h);
        h.present.as_deref_mut().unwrap().disp.live.take().unwrap().len()
    };
    assert_eq!(drawn(&mut g), 0);
    author::error("", "M0", "main.lua:1: no");
    let line = drawn(&mut g);
    assert!(line > 0);
    // the lines that are shown at once are four
    (0..9).for_each(|_| author::error("", "M0", "again"));
    assert!((line + 1..=4 * line).contains(&drawn(&mut g)));
    author::forget(Some("M1"));
    assert!(drawn(&mut g) > line);
    author::forget(Some("M0"));
    assert_eq!(drawn(&mut g), 0);
    author::error("", "M0", "for a while");
    assert_eq!((0..500).filter(|_| drawn(&mut g) > 0).count(), 450);
    author::set_costs(true);
    assert_eq!(drawn(&mut g), 0, "no table in a match without mods");
    activate(Some(Session { client_mods: vec![([1; 32], Default::default())], ..Default::default() }));
    let table = drawn(&mut g);
    activate(None);
    let measured = g.client().costs().map(|(n, t)| (n.to_string(), t.periods)).collect::<Vec<_>>();
    author::set_costs(false);
    assert!(table > 0);
    assert_eq!(measured, [("M0".to_string(), 2)]);
    assert_eq!(drawn(&mut g), 0);
}

#[test]
fn a_mod_keeps_no_text_in_a_run_without_a_player() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() error(tostring(Client.save('x')) .. tostring(Client.saved()), 0) end)"]);
    g.input(&[]);
    assert_eq!(g.said(0), ["falsenil"]);
}

#[test]
fn a_units_state_is_told() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local u, t = View.units{'built', 'flying', 'speed', 'moving', 'pitch', 'bank', 'health'}, {}
        for i = 1, u.n do t[i] = table.concat({u.built[i], tostring(u.flying[i]), u.speed[i], tostring(u.moving[i]), u.pitch[i], u.bank[i], u.health[i]}, ',') end
        error(table.concat(t, ' '), 0)
    end)"]);
    let mem = g.m.store.data().mem;
    let unit = |i: usize, f: usize| VIEW_BASE + (PV::units + ViewUnit::SIZE * i + f) as u32;
    mem.w32(unit(1, ViewUnit::buildLeft), 0.25f32.to_bits());
    mem.w32(unit(2, ViewUnit::flags), 2);
    mem.w8(unit(2, ViewUnit::moved), 1);
    mem.w16(unit(2, ViewUnit::pitch), -5i16 as u16);
    mem.w16(unit(2, ViewUnit::bank), 7);
    mem.w16(unit(0, ViewUnit::health), 40);
    // one that is dying
    mem.w16(unit(1, ViewUnit::health), -3i16 as u16);
    g.input(&[]);
    // the first is another unit two ticks later, and the third went 3 by 4 pixels
    mem.w32(VIEW_BASE + PV::tick as u32, 3);
    mem.w16(unit(0, ViewUnit::id), 9);
    mem.w32(unit(2, ViewUnit::x), 105 << 16);
    mem.w32(unit(2, ViewUnit::z), 4 << 16);
    g.input(&[]);
    let first = "1000,false,0,false,0,0,40 750,false,0,false,0,0,0 1000,true,0,true,-5,7,0";
    let mut said = g.said(0);
    said.sort();
    assert_eq!(said, [first, "1000,false,0,false,0,0,40 750,false,0,false,0,0,0 1000,true,75,true,-5,7,0"]);
}

/// A sight grid of 32 by 32 squares, with line of sight on and only the west half in sight.
fn half_in_sight(h: &Host) {
    h.mem.w32(VIEW_BASE + PV::gridWidth as u32, 32);
    h.mem.w32(VIEW_BASE + PV::gridHeight as u32, 32);
    h.mem.w16(VIEW_BASE + PV::sightOptions as u32, 2);
    for i in 0..1024 {
        h.mem.w8(VIEW_BASE + PV::sight as u32 + i, if i % 32 < 16 { 2 } else { 1 });
    }
}

#[test]
fn a_shots_start_out_of_sight_is_not_told() {
    use crate::play::view::layout::ViewProjectile as P;
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local p, t = View.projectiles({'kind', 'x', 'startX', 'startY', 'startZ', 'startSeen', 'tick', 'color'}), {}
        for i = 1, p.n do t[i] = table.concat({p.kind[i], p.x[i], p.startX[i], p.startY[i], p.startZ[i], tostring(p.startSeen[i]), p.tick[i], p.color[i]}, ',') end
        error(table.concat(t, ' ') .. ' ' .. tostring(Map.lava()), 0)
    end)"]);
    let h = g.m.store.data_mut();
    half_in_sight(h);
    for (k, kind, colour) in [(3u32, 0u8, 9u8), (4, 4, 1), (5, 1, 1)] {
        let w = h.game + L::Game::weapons + L::WeaponDef::SIZE * k;
        h.mem.w8(w + L::WeaponDef::shotKind, kind);
        h.mem.w8(w + L::WeaponDef::colour, colour);
        // the last is a cruise weapon, whose shots have their aim point there
        h.mem.w32(w + L::WeaponDef::flags, if k == 5 { 1 << 25 } else { 0 });
    }
    h.mem.w32(VIEW_BASE + PV::projectileCount as u32, 4);
    for (i, (weapon, start)) in (0u32..).zip([(3u16, 200), (3, 700), (4, 210), (5, 220)]) {
        let r = VIEW_BASE + PV::projectiles as u32 + P::SIZE as u32 * i;
        h.mem.w16(r + P::weaponIndex as u32, weapon);
        for (f, v) in [(P::x, 100), (P::y, 10), (P::z, 90), (P::startX, start), (P::startY, 20), (P::startZ, 80)] {
            h.mem.w32(r + f as u32, v << 16);
        }
        h.mem.w32(r + P::spawnTick as u32, 77);
    }
    g.input(&[]);
    assert_eq!(g.said(0), ["0,100,200,20,80,true,77,9 0,100,100,10,90,false,77,9 4,100,210,20,80,true,77,-1 1,100,100,10,90,false,77,-1 false"]);
}

#[test]
fn explosions_keep_their_numbers_and_unseen_ones_are_left_out() {
    use crate::play::view::layout::ViewDebris as D;
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local e, t = View.explosions({'id', 'x', 'frame', 'size', 'splash'}), {}
        for i = 1, e.n do t[i] = table.concat({e.id[i], e.x[i], e.frame[i], e.size[i], tostring(e.splash[i])}, ',') end
        error(table.concat(t, ' '), 0)
    end)"]);
    const SEQUENCE: u32 = 0x40_0000;
    let h = g.m.store.data_mut();
    half_in_sight(h);
    let (sequence, picture) = (h.blk(SEQUENCE), h.blk(SEQUENCE + 256));
    h.mem.w16(sequence, 20);
    for f in 0..20 {
        h.mem.w32(sequence + 40 + 8 * f, picture);
    }
    h.mem.w16(picture + L::GafFrame::width, 30);
    h.mem.w16(picture + L::GafFrame::height, 44);
    h.gw32(L::Game::src1 + 4 * 3, sequence);
    let w = h.game + L::Game::weapons + L::WeaponDef::SIZE * 2;
    h.mem.w32(w + L::WeaponDef::splash, sequence);
    h.gw32(L::Game::net, 0x45_0000);
    let (mem, lava) = (h.mem, h.blk(0x45_0000) + L::Mission::lavaWorld);
    let mut told = |tick: u32, rows: &[(u16, u16, u32)]| -> String {
        let h = g.m.store.data_mut();
        h.mem.w32(VIEW_BASE + PV::tick as u32, tick);
        h.mem.w32(VIEW_BASE + PV::debrisCount as u32, rows.len() as u32);
        for (i, (sprite, frame, x)) in (0u32..).zip(rows) {
            let r = VIEW_BASE + PV::debris as u32 + D::SIZE as u32 * i;
            h.mem.w16(r + D::sprite as u32, *sprite);
            h.mem.w16(r + D::frame as u32, *frame);
            h.mem.w32(r + D::x as u32, x << 16);
            h.mem.w32(r + D::z as u32, 100 << 16);
        }
        // the mod starts in the first of these frames
        if let Some(m) = g.client().mods.first_mut() {
            m.said.clear();
            m.errors = 0;
        }
        g.input(&[]);
        g.said(0).remove(0)
    };
    // the second has no picture, and the third is out of sight
    assert_eq!(told(1, &[(3, 15, 100), (0xffff, 0, 90), (3, 0, 700), (13, 2, 50)]), "1,100,15,44,false 2,50,2,44,true");
    assert_eq!(told(1, &[(3, 15, 100), (0xffff, 0, 90), (3, 0, 700), (13, 2, 50)]), "1,100,15,44,false 2,50,2,44,true");
    // one more on the place of the first, which goes on
    assert_eq!(told(2, &[(3, 16, 100), (13, 3, 50), (3, 0, 100)]), "1,100,16,44,false 2,50,3,44,true 3,100,0,44,false");
    // the first ended, and a new one started where it was
    assert_eq!(told(3, &[(3, 1, 100), (3, 0, 100)]), "3,100,1,44,false 4,100,0,44,false");
    // a picture goes on by a frame a tick at the most
    assert_eq!(told(5, &[(3, 4, 100)]), "5,100,4,44,false");
    // the weapon's splash has the same picture, so over water it is taken for one, but not over lava
    mem.w32(VIEW_BASE + PV::seaLevel as u32, 20);
    assert_eq!(told(6, &[(3, 5, 100)]), "5,100,5,44,true");
    mem.w32(lava, 1);
    assert_eq!(told(7, &[(3, 6, 100)]), "5,100,6,44,false");
}

/// The view's own fill numbers the pictures, and `WeaponDefs` has the same numbers.
#[test]
fn an_explosions_picture_is_that_of_a_weapon() {
    use L::{Debris as D, UnitDef as U, WeaponDef as W};
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local e, t = View.explosions({'picture', 'x'}), {}
        for i = 1, e.n do t[i] = e.picture[i] .. '@' .. e.x[i] end
        for _, i in ipairs({2, 5, 6, 7}) do t[#t + 1] = WeaponDefs[i].explosionPicture .. ',' .. WeaponDefs[i].waterPicture end
        for k = 1, 2 do t[#t + 1] = UnitDefs[k].explodeAs .. ',' .. UnitDefs[k].selfDestructAs end
        error(table.concat(t, ' '), 0)
    end)"]);
    const DEFS: u32 = 0x40_0000;
    let h = g.m.store.data_mut();
    let sequences: Vec<u32> = (0..3).map(|i| h.blk(0x41_0000 + 1024 * i)).collect();
    let weapon = |k: u32| h.game + L::Game::weapons + W::SIZE * k;
    // the first is one of the game's own too, the second that of two weapons, and the third a splash before it is an explosion
    h.gw32(L::Game::src1 + 4 * 3, sequences[0]);
    for (k, explosion, splash) in [(2, 1, Some(0)), (5, 1, Some(2)), (7, 2, None)] {
        h.mem.w32(weapon(k) + W::explosionSeq, sequences[explosion]);
        h.mem.w32(weapon(k) + W::splash, splash.map_or(0, |s: usize| sequences[s]));
    }
    // the last has no picture
    h.gw32(L::Game::count_1491b, 4);
    for (i, sequence) in (0u32..).zip([sequences[2], sequences[0], sequences[1], 0]) {
        let d = h.game + L::Game::debris + D::SIZE * i;
        h.mem.w32(d + D::ref1 + 8, sequence);
        h.mem.w32(d + D::pos, (100 + i) << 16);
        h.mem.w32(d + D::pos + 8, 100 << 16);
    }
    crate::play::view::ViewCtl::new().fill_view(&mut g.m.store).unwrap();
    let h = g.m.store.data_mut();
    half_in_sight(h);
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    let offset = |k: u32| weapon_offset(h, k);
    // the second type names no weapon: the load gives it the first one
    for (ty, dies, destroyed) in [(1, offset(2), offset(7)), (2, offset(0), 0)] {
        let d = h.blk(DEFS) + U::SIZE * ty;
        h.mem.w32(d + U::explodeas, dies);
        h.mem.w32(d + U::selfdestructas, destroyed);
    }
    g.input(&[]);
    assert_eq!(g.said(0), ["19@100 3@101 14@102 14,3 14,19 -1,-1 19,-1 2,7 0,0"]);
}

/// A weapon's place in the match's block, as a unit type keeps it.
fn weapon_offset(h: &Host, k: u32) -> u32 {
    h.game + L::Game::weapons + L::WeaponDef::SIZE * k - (h.blk(4) - 4)
}

#[test]
fn an_explosion_after_a_pause_in_the_reads_has_a_new_number() {
    use crate::play::view::layout::ViewDebris as D;
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() if Client.tick() % 30 == 1 then error(tostring(View.explosions({'id'}).id[1]), 0) end end)"]);
    half_in_sight(g.m.store.data_mut());
    let row = VIEW_BASE + PV::debris as u32;
    for tick in 1..=31u32 {
        let mem = g.m.store.data().mem;
        mem.w32(VIEW_BASE + PV::tick as u32, tick);
        // one for three ticks, and another in its place later
        mem.w32(VIEW_BASE + PV::debrisCount as u32, (tick < 4 || tick > 28) as u32);
        mem.w16(row + D::sprite as u32, 3);
        mem.w32(row + D::x as u32, 100 << 16);
        mem.w32(row + D::z as u32, 100 << 16);
        mem.w16(row + D::frame as u32, if tick < 4 { tick } else { tick.saturating_sub(29) } as u16);
        g.input(&[]);
    }
    let mut said = g.said(0);
    said.sort();
    assert_eq!(said, ["1", "2"]);
}

#[test]
fn a_type_tells_how_it_floats_and_its_models_size() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local t = {}
        for k = 1, 2 do
          local d = UnitDefs[k]
          t[k] = table.concat({tostring(d.floater), tostring(d.canHover), tostring(d.amphibious), d.movementClass, d.waterline, d.minWaterDepth, d.modelHeight, d.modelWidth, d.modelLength}, ',')
        end
        error(table.concat(t, ' '), 0)
    end)"]);
    const DEFS: u32 = 0x40_0000;
    const TYPES: u32 = 0x41_0000;
    const MODEL: u32 = 0x42_0000;
    let h = g.m.store.data_mut();
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    h.gw32(L::Game::types, TYPES);
    use L::UnitDef as U;
    for (ty, flags) in [(1, 1u32 << 19), (2, 1 << 12 | 1 << 21)] {
        let d = h.blk(DEFS) + U::SIZE * ty;
        h.mem.w32(d + U::flags1, flags);
        h.mem.w8(d + U::draft, 6);
        h.mem.w16(d + U::minwaterdepth, 12);
        h.mem.w16(d + U::modelMaxYHigh, 31);
        h.mem.w16(d + U::footprintx, 3);
        h.mem.w16(d + U::footprintz, 5);
    }
    h.mem.w32(h.blk(DEFS) + U::SIZE * 2 + U::movementclass, MODEL + 4096);
    let class = h.blk(MODEL + 4096);
    h.mem.w32(class + L::MovementClass::name, class + 64);
    h.mem.write(class + 64, b"TANKSH2\0");
    // the first type's model: a piece with a selection face, which doesn't count, and a child 10 to the east
    use L::{Object3do as O, PieceFrame as F};
    let at = h.blk(MODEL);
    h.mem.w32(h.blk(TYPES) + 4, at);
    for (i, (x, z)) in (0u32..).zip([(-90i32, -90i32), (90, -90), (0, 90), (-8, -20), (8, -20), (0, 20)]) {
        h.mem.w32(at + 512 + 12 * i, (x << 16) as u32);
        h.mem.w32(at + 512 + 12 * i + 8, (z << 16) as u32);
        h.mem.w16(at + 800 + 2 * i, i as u16);
    }
    for (node, first, east, faces, n, child) in [(at, 0u32, 0u32, 1024, 2, at + 64), (at + 64, u32::MAX, 10, 1056, 1, 0)] {
        for (f, v) in [(O::firstFace, first), (O::box_x, east << 16), (O::vertices, at + 512), (O::faces, at + faces), (O::faceCount, n), (O::child, child)] {
            h.mem.w32(node + f, v);
        }
    }
    for (face, corners) in [(at + 1024, at + 800), (at + 1056, at + 806)] {
        h.mem.w32(face + F::count, 3);
        h.mem.w32(face + F::indices, corners);
    }
    g.input(&[]);
    assert_eq!(g.said(0), ["true,false,false,,6,12,31,26,40 false,true,true,TANKSH2,6,12,31,48,80"]);
}

#[test]
fn a_mods_sound_is_placed_in_the_view_and_logged() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function()
        local t = {}
        local r = {Client.sound('a.wav', 0.5), Client.sound('a.wav', 3, 700, 300), Client.sound('b.wav', 1)}
        for i = 1, 3 do t[i] = tostring(r[i]) end
        for i = 1, 7 do t[#t + 1] = tostring(Client.sound('a.wav', 1)) end
        t[#t + 1] = select(2, pcall(Client.sound, 'a.wav', 1, 5))
        error(table.concat(t, ' '), 0)
    end)"]);
    let pcm = Arc::new(crate::play::client_sound::Pcm { rate: 22050, channels: 1, data: vec![1] });
    for (at, v) in [(word::RECT + 2, 512), (word::RECT + 3, 416), (word::SCROLL, 100), (word::SCROLL + 1, 50)] {
        g.m.store.data().mem.w32(STATE + 4 * at as u32, v);
    }
    g.m.store.data().mem.w32(VIEW_BASE + PV::seaLevel as u32, 20);
    g.client().sounds.give(b"a.wav", Some(pcm.clone()));
    g.client().sounds.give(b"b.wav", None);
    g.input(&[]);
    assert_eq!(g.said(0), ["1 2 nil 3 4 5 6 7 8 nil Client.sound: a place is both x and z"]);
    let h = g.m.store.data_mut();
    let (all, lines) = (started(h), sound_lines(h));
    assert_eq!((all.len(), all[0].volume, all[0].place), (8, 0.5, None));
    assert_eq!((all[1].volume, all[1].place, Arc::ptr_eq(&all[1].sound, &pcm)), (1.0, Some((344, -32)), true));
    assert_eq!(lines[..2], ["1 client_sound M0/a.wav 500 - - -", "1 client_sound M0/a.wav 1000 344 - -32"]);
    assert_eq!((sounds(h).len(), sound_lines(h).len()), (0, 0));
}

fn started(h: &mut Host) -> Vec<crate::play::client_sound::ClientSound> {
    use crate::play::client_sound::SoundOrder;
    sounds(h).into_iter().map(|s| if let SoundOrder::Play(s) = s { s } else { panic!("{s:?}") }).collect()
}

/// The frame's orders to the mixer: a number of a sound, one less than 0 for the end of it, and `end M` for all of a mod's.
fn sound_orders(g: &mut Game) -> String {
    use crate::play::client_sound::SoundOrder;
    g.input(&[]);
    let of = |s| match s {
        SoundOrder::Play(s) => format!("{}:{}", s.by, s.id),
        SoundOrder::Stop { by, id: Some(id) } => format!("{by}:-{id}"),
        SoundOrder::Stop { by, id: None } => format!("end {by}"),
        SoundOrder::StopAll => "end".into(),
    };
    sounds(g.m.store.data_mut()).into_iter().map(of).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_mod_stops_its_own_sounds_and_they_end_with_it() {
    let _one = lock();
    let mut g = Game::new(&[
        "local n, first = 0, Client.sound('a.wav', 1) Client.on('frame', function()
           n = n + 1
           if n == 2 then for i = 1, 3 do Client.soundStop(first) end Client.soundStop(0) Client.soundStop(-1) Client.soundStop(4) end
         end)",
        "local n = 0 Client.on('frame', function()
           n = n + 1
           if n == 1 then Client.sound('a.wav', 1) Client.sound('a.wav', 1) end
           if n == 3 then error(string.rep('x', 10) .. n) end
         end)",
    ]);
    g.client().sounds.give(b"a.wav", Some(Arc::new(crate::play::client_sound::Pcm { rate: 22050, channels: 1, data: vec![1] })));
    // the first is started while its script loads
    assert_eq!([sound_orders(&mut g), sound_orders(&mut g), sound_orders(&mut g)], ["0:1 end 1 1:2 1:3", "0:-1", ""]);
    // the second mod is switched off
    g.client().defs[1].on = false;
    g.client().mods[1].stale = true;
    assert_eq!(sound_orders(&mut g), "end 1");
    // the numbers go on in the next match
    begin_match(g.m.store.data_mut(), "", false);
    g.client().sounds.give(b"a.wav", Some(Arc::new(crate::play::client_sound::Pcm { rate: 22050, channels: 1, data: vec![1] })));
    assert_eq!(sound_orders(&mut g), "end 0 0:4 end 1");
    // the list of mods changes between two frames: all of them end
    renew(g.m.store.data_mut(), Vec::new());
    assert_eq!(sound_orders(&mut g), "end 0 end 1");
}

#[test]
fn a_long_text_is_kept() {
    let _one = lock();
    let store = crate::mods::store::TestStore::new("saves");
    let mut g = Game::new(&["local n = 0 Client.on('frame', function()
        n = n + 1
        local t = ('x'):rep(1048575)
        if n == 1 then error(tostring(Client.saved()) .. ' ' .. tostring(Client.save(t .. 'yz')) .. ' ' .. tostring(Client.save(t .. 'y')), 0) end
        local calls = 0
        while pcall(Client.saved) do calls = calls + 1 end
        error(tostring(select(2, pcall(Client.saved))) .. ' ' .. calls, 0)
      end)"]);
    g.client().saves = saves::Saves::at(&store.dir);
    g.input(&[]);
    assert_eq!(g.said(0), ["nil false true"]);
    g.input(&[]);
    let mut said = g.said(0);
    said.sort();
    assert_eq!(said[0], "Client.saved: more than 67108864 bytes of files are read in a frame 60");
    end_match(g.m.store.data_mut());
    let mut again = saves::Saves::at(&store.dir);
    let kept = again.get("M0").unwrap();
    assert_eq!((kept.len(), &kept[1048570..]), (1 << 20, &b"xxxxxy"[..]));
}

/// The client module counts instructions in place (lua/src/config.h): the count, the errors' places and coroutines are Lua's own.
#[test]
fn instructions_are_counted_as_luas_hook_counts_them() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.on('frame', function() for i = 1, 500000 do end end)
         Client.on('input', function()
           local co = coroutine.wrap(function() for i = 1, 300000 do if i % 1000 == 0 then coroutine.yield(i) end end return 0 end)
           while co() ~= 0 do end
         end)",
        "local function inner(t)
           local a = 1
           return a + t.x.y
         end
         local function sorted() table.sort({3, 1, 2}, function(a, b)
           return a < b.z end) end
         Client.on('frame', function()
           local t = {select(2, pcall(inner, {})), select(2, pcall(sorted)), select(2, pcall(function() return 1 < {} end)),
             select(2, coroutine.resume(coroutine.create(function()
               local s = 'a' .. {}
             end))), select(2, pcall(function() local n = 0 for i = 1, 'x' do n = n + i end end)), select(2, pcall(function() error('own') end)),
             select(2, pcall(string.rep))}
           error(table.concat(t, '; '), 0)
         end)",
    ]);
    g.input(&[[4, 200, 200]]);
    // as with the hook called for every instruction
    assert_eq!(g.client().mods[0].tally, 1402);
    assert_eq!(g.said(1), ["main.lua:3: attempt to index a nil value (field 'x'); main.lua:6: attempt to index a number value (local 'b'); main.lua:8: attempt to compare number with table; \
        main.lua:10: attempt to concatenate a table value; main.lua:11: bad 'for' limit (number expected, got string); main.lua:11: own; bad argument #1 to 'string.rep' (string expected, got no value)"]);
}

/// Errors unwind the module's own calls (tools/wasm_unwind.py) from any depth, and leave Lua fit to go on.
#[test]
fn errors_unwind_from_any_depth() {
    let _one = lock();
    let mut g = Game::new(&[
        "local function deep(n) return (string.gsub('a', 'a', function() if n == 0 then error({n = 7}) end return deep(n - 1) end)) end
         local function endless() return (string.gsub('a', 'a', endless)) end
         local function stack() return 1 + stack() end
         local keep = {}
         local function memory() for i = 1, 1e6 do keep[i] = string.rep('x', 1000000) .. i end end
         local function closed(log)
           local a <close> = setmetatable({}, {__close = function(_, e) log[#log + 1] = 'a' .. e error('second', 0) end})
           local b <close> = setmetatable({}, {__close = function(_, e) log[#log + 1] = 'b' .. e end})
           error('first', 0)
         end
         Client.on('frame', function()
           local t = {}
           for i = 1, 300 do local ok, e = pcall(deep, i % 40) assert(not ok and e.n == 7) end
           local function add(...) local ok, e = pcall(...) t[#t + 1] = tostring(ok) .. ' ' .. tostring(e):gsub('^main.lua:%d+: ', ''):sub(1, 40) end
           for i = 1, 3 do add(endless) end
           add(stack)
           add(memory) keep = {} collectgarbage()
           local log = {} add(closed, log) t[#t + 1] = table.concat(log, ',')
           add(coroutine.wrap(function() pcall(coroutine.yield) coroutine.yield() end))
           local co = coroutine.create(function() local ok, e = pcall(function() coroutine.yield(1) deep(20) end) error(e.n, 0) end)
           coroutine.resume(co) t[#t + 1] = tostring(select(2, coroutine.resume(co)))
           add(function() xpcall(deep, function(e) error('in the handler', 0) end, 3) return 'after' end)
           add(pcall, pcall, error, 'x')
           add(load, 'x = = 1') t[#t + 1] = select(2, load('x = = 1'))
           add(function() return #string.rep('ab', 1000) + select('#', table.unpack({}, 1, 200)) end)
           t[#t + 1] = tostring(select('#', string.byte(string.rep('a', 100), 1, -1)))
           error(table.concat(t, '; '), 0)
         end)",
        // the limit is reached in the depth, and again after it is caught
        "Client.on('frame', function() for i = 1, 3 do pcall(function() string.gsub('a', 'a', function() while true do end end) end) end while true do end end)
         Client.on('input', function() error('still here', 0) end)",
    ]);
    g.input(&[[4, 200, 200]]);
    assert_eq!(g.said(0), ["false C stack overflow; false C stack overflow; false C stack overflow; false not enough memory; false not enough memory; false second; bfirst,afirst; true nil; 7; \
        true after; true true; true nil; [string \"x = = 1\"]:1: unexpected symbol near '='; true 2200; 100"]);
    let mut said = g.said(1);
    said.sort();
    assert_eq!(said, ["instruction limit reached", "still here"]);
}

/// Draws `n` operations.
fn draw_ops(h: &mut Host, n: usize) {
    h.present.as_deref_mut().unwrap().disp.live.as_mut().unwrap().extend((0..n).map(|_| LiveOp::Line("x".into())));
}

#[test]
fn the_scene_tells_no_start_of_a_cruise_missile() {
    use crate::play::layout_gen as L;
    use crate::play::view::layout::ViewProjectile as VP;
    let _one = lock();
    let mut g = Game::new(&[""]);
    let h = g.m.store.data_mut();
    h.present.as_deref_mut().unwrap().disp.ensure();
    let row = VIEW_BASE + PV::projectiles as u32;
    h.mem.w32(VIEW_BASE + PV::projectileCount as u32, 1);
    h.mem.w16(row + VP::weaponIndex as u32, 5);
    h.mem.w32(row + VP::startX as u32, 7 << 16);
    let flags = h.game + L::Game::weapons + 5 * L::WeaponDef::SIZE + L::WeaponDef::flags;
    let mut from = |bits: u32| {
        h.mem.w32(flags, bits);
        h.present.as_deref_mut().unwrap().disp.live = Some(Vec::new());
        scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
        scene::call(h, "Layer", &[2]);
        scene::call(h, "Thing", &[3, 0, 2, 0, 0, 0]);
        draw_ops(h, 1);
        scene::take(h).unwrap().things[0].from
    };
    assert_eq!(from(0), Some([7 << 16, 0, 0]));
    assert_eq!(from(1 << 25), None);
}

#[test]
fn the_scene_covers_the_operations_and_tells_new_units_from_old() {
    use crate::play::scene::{Kind, Layer};
    let _one = lock();
    let mut g = Game::new(&[""]);
    let h = g.m.store.data_mut();
    h.present.as_deref_mut().unwrap().disp.ensure();
    let call = |h: &mut Host, name: &str, args: &[i32]| scene::call(h, name, args);
    let frame = |h: &mut Host| {
        h.present.as_deref_mut().unwrap().disp.live = Some(Vec::new());
        draw_ops(h, 1);
        call(h, "View", &[128, 32, 640, 448, 5, 6]);
        call(h, "Layer", &[0]);
        draw_ops(h, 1);
        call(h, "Layer", &[2]);
        // unit 9 is not in the view, and nothing is drawn of unit 1
        for (unit, ops) in [(1, 0), (2, 2), (9, 1), (3, 1)] {
            call(h, "Thing", &[0, unit, 2, unit, 0, 0]);
            draw_ops(h, ops);
        }
        call(h, "Layer", &[5]);
        call(h, "Layer", &[6]);
        draw_ops(h, 3);
        scene::take(h).unwrap()
    };
    let s = frame(h);
    assert_eq!((s.view.target.as_str(), s.view.rect, s.view.camera), ("screen", [128, 32, 640, 448], (5, 6)));
    assert_eq!(s.layers, [(Layer::Terrain, 1..2), (Layer::World, 2..6), (Layer::Interface, 6..9)]);
    let things: Vec<_> = s.things.iter().map(|t| (t.kind, t.ops.clone(), t.unit, t.seen, t.shadow)).collect();
    assert_eq!(things, [(Kind::Unit, 2..4, Some(2), true, false), (Kind::Unit, 5..6, Some(3), true, false)]);
    let ids = |s: &crate::play::scene::Scene| s.things.iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids(&frame(h)), ids(&s));
    // unit 2 is under construction again: another unit has its number
    h.mem.w32(VIEW_BASE + PV::units as u32 + ViewUnit::SIZE as u32 + ViewUnit::buildLeft as u32, 1f32.to_bits());
    let next = ids(&frame(h));
    assert!(next[0] != ids(&s)[0] && next[1] == ids(&s)[1]);
    assert!(scene::take(h).is_none());
    // the next match starts with the same units
    end_match(h);
    let other = ids(&frame(h));
    assert!(other.iter().all(|id| !ids(&s).contains(id) && !next.contains(id)));
    // one that the view marks unseen, as a carrier's cargo may be, is no thing: a shader is told of no unit that `View.units` leaves out
    h.mem.w8(VIEW_BASE + PV::units as u32 + 2 * ViewUnit::SIZE as u32 + ViewUnit::relation as u32, 16);
    assert_eq!(frame(h).things.iter().map(|t| t.unit).collect::<Vec<_>>(), [Some(2)]);
}

#[test]
fn the_scene_has_a_mods_shaders_as_the_menu_sets_them() {
    use crate::play::scene::{Picture, PictureSize};
    let _one = lock();
    let settings = vec![setting("haze", SettingKind::Bool { default: true }, 1), setting("strength", SettingKind::Int { default: 3, min: -9, max: 9 }, -3i32 as u32)];
    let shaders = vec![script("a", None), script("b", Some(0))];
    let pictures = vec![Picture { name: "half".into(), size: PictureSize::View(2), wide: true, keep: false, repeat: true, levels: 3, made: Default::default() }];
    let dusk = ScriptMod { digest: [6; 32], name: "Dusk".into(), on: true, shaders, pictures: pictures.clone(), settings, ..Default::default() };
    let mut g = Game::of(vec![told(7), dusk]);
    let seen = |g: &mut Game| {
        let h = g.m.store.data_mut();
        h.present.as_deref_mut().unwrap().disp.ensure();
        h.present.as_deref_mut().unwrap().disp.live = Some(Vec::new());
        scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
        let s = scene::take(h).unwrap().shaders;
        assert_eq!((s.len(), s[0].name.as_str(), &s[0].pictures), (1, "Dusk", &pictures));
        (s[0].shaders.iter().map(|s| s.on).collect::<Vec<_>>(), s[0].settings.clone())
    };
    g.input(&[F10]);
    // a mod with no script runs none, and is no failed one
    assert_eq!((g.runs(1), g.client().mods[1].errors, seen(&mut g)), (false, 0, (vec![true, true], vec![1, -3])));
    // the rows: Told and four settings, then Dusk, haze and strength
    let rows = 8;
    g.input(&click(rows, rows - 2, 100));
    assert_eq!(seen(&mut g), (vec![true, false], vec![0, -3]));
    g.input(&click(rows, rows - 1, 350));
    assert_eq!(seen(&mut g), (vec![true, false], vec![0, -2]));
    g.input(&click(rows, rows - 3, 100));
    assert_eq!(seen(&mut g).0, [false, false]);
}

/// The scene of a frame that draws units 1 to 3, and features of type 7 at (3, 4), (5, 6) and (40, 6), each after its shadow. The
/// player has not explored the last one's cell.
fn frame_of_looks(g: &mut Game) -> Box<crate::play::scene::Scene> {
    g.input(&[]);
    let h = g.m.store.data_mut();
    half_in_sight(h);
    (0..1024).filter(|i| i % 32 >= 16).for_each(|i| h.mem.w8(VIEW_BASE + PV::sight as u32 + i, 0));
    set_features(h, &[(3, 4, 7, 1), (5, 6, 7, 1), (40, 6, 7, 1)]);
    let disp = &mut h.present.as_deref_mut().unwrap().disp;
    disp.ensure();
    disp.live = Some(Vec::new());
    scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
    scene::call(h, "Layer", &[2]);
    for [kind, key, flags] in [[0, 1, 2], [0, 2, 2], [0, 3, 2], [1, 3, 2], [2, 0, 3], [2, 0, 2], [2, 1, 3], [2, 1, 2], [2, 2, 1], [2, 2, 0]] {
        scene::call(h, "Thing", &[kind, key, flags, 0, 0, 0]);
        draw_ops(h, 1);
    }
    scene::take(h).unwrap()
}

#[test]
fn looks_reach_the_things_of_the_next_frame_alone() {
    use crate::play::scene::{Look, Split};
    let _one = lock();
    let mut g = Game::new(&[
        "local n = 0
         Client.on('frame', function()
           n = n + 1
           if n == 2 then return end
           Look.unit(1, {x = 1, y = -2, up = 30, lean = 0.5, toward = -1, bendX = 3, bendY = 4, red = 0.25, green = 0.5, blue = 0.75, tint = 0.5, shade = 0.25, alpha = 0.125, shadow = 0.5, solid = 1})
           Look.unit(2, {tint = 1, red = 0, shade = 0.5, split = 0.5, aboveAlpha = 0.5, solid = 0})
           Look.units({}, {up = {}})
           Look.features({3, 5, 40, 9, -1, 70000}, {4, 6, 6, 9, 0, 0}, {bendX = {1, 2, 3, 4, 5, 6}, shadow = 0})
           -- an earlier call's fields stay unless a later one gives them
           Look.units({3, 3, 999, -5, 1 << 20}, {up = {7, 8, 9, 1, 1}, tint = 0.5})
           Look.unit(3, {alpha = 0.5, tint = 0.25})
           Look.shadows(false)
           -- held to its range, and whole turns left out
           if n == 3 then Look.unit(1, {up = 1e6, alpha = -5, lean = 20 * math.pi + 1, toward = -5 * math.pi / 2, split = 7}) end
         end)",
        // the later mod's fields stand
        "local n = 0
         Client.on('frame', function()
           n = n + 1
           if n == 1 then Look.unit(3, {up = 5}) Look.feature(5, 6, {bendX = -1}) end
           if n == 3 then Look.shadows(true) end
         end)",
    ]);
    let plain = Look::default();
    let s = frame_of_looks(&mut g);
    let first = Look { shift: [1.0, -2.0], up: 30.0, bend: [3.0, 4.0], colour: [0.25, 0.5, 0.75], tint: 0.5, shade: 0.25, alpha: 0.125, shadow: 0.5, solid: true, ..s.looks[0].1 };
    assert!((first.lean - 0.5).abs() < 1e-5 && (first.toward + 1.0).abs() < 1e-5);
    let colour = [0.0, 1.0, 1.0];
    let tree = |x: f32| Look { bend: [x, 0.0], shadow: 0.0, ..plain };
    assert_eq!(s.looks, [
        (0, first),
        (1, Look { colour, tint: 1.0, shade: 0.5, split: Some(Split { at: 0.5, colour, tint: 1.0, shade: 0.5, alpha: 0.5 }), ..plain }),
        (2, Look { up: 5.0, tint: 0.25, alpha: 0.5, ..plain }),
        // not the selection box, and not what the black covers
        (4, tree(1.0)), (5, tree(1.0)), (6, tree(-1.0)), (7, tree(-1.0)),
    ]);
    assert!(!s.shadows);
    let s = frame_of_looks(&mut g);
    assert_eq!((s.looks.len(), s.shadows), (0, true));
    let s = frame_of_looks(&mut g);
    let l = s.looks[0].1;
    assert_eq!((l.up, l.alpha, l.split.map(|s| s.at), s.shadows), (4096.0, 0.0, Some(1.0), true));
    assert!((l.lean - 1.0).abs() < 1e-4 && (l.toward + std::f32::consts::FRAC_PI_2).abs() < 1e-5, "{l:?}");
    assert_eq!((g.said(0), g.said(1)), (vec![], vec![]));
    // a mod that is dropped has none
    g.input(&[]);
    drop_mod(g.m.store.data_mut(), 0, "a test", false);
    let h = g.m.store.data_mut();
    assert!(h.client.as_deref_mut().unwrap().mods[0].looks == Default::default());
}

#[test]
fn breeze_bends_what_grows_with_the_wind() {
    let _one = lock();
    // three seconds to each frame, with an east wind from the second on, and two trees and a rock
    let stub = "local t, wind = 0, 0
        Client.setting = function() return 100 end
        Client.tick = function() t = t + 90 return t end
        View.wind = function() wind = wind + 1 if wind > 1 then return 3000, 0.25, 800, 0 end return 0, 0, 0, 0 end
        View.features = function() return {n = 3, type = {1, 2, 1}, cx = {3, 5, 40}, cz = {4, 6, 6}, x = {56, 88, 9000}, z = {72, 104, 104}} end
        FeatureDefs = {{energy = 250, metal = 0, height = 50}, {energy = 0, metal = 100, height = 20}}
        UI.state = function() return {covered = false, scrollX = 0, scrollZ = 0, viewW = 512, viewH = 416} end\n";
    let script = format!("{stub}{}", include_str!("../../../../mods/breeze/main.lua"));
    let digest = crate::mods::hex(&crate::mods::sha256(include_bytes!("../../../../mods/breeze/main.lua")));
    assert!(include_str!("../../../../mods/breeze/mod.json").contains(&digest), "mods/breeze/mod.json names main.lua by its digest, {digest}");
    let mut g = Game::new(&[&script]);
    // it stands still in a calm
    assert!(frame_of_looks(&mut g).looks.is_empty());
    let mut sways = Vec::new();
    for _ in 0..4 {
        let s = frame_of_looks(&mut g);
        // the one tree in view, and its shadow
        let [(4, a), (5, b)] = s.looks[..] else { panic!("{:?}", s.looks) };
        assert!(a == b && a == crate::play::scene::Look { bend: a.bend, ..Default::default() });
        assert!(a.bend[0].abs() < 6.0 && a.bend[1] == 0.0, "{a:?}");
        sways.push(a.bend[0]);
    }
    assert!(sways.windows(2).all(|w| w[0] != w[1]) && sways.iter().sum::<f32>() > 0.0, "{sways:?}");
    assert_eq!(g.said(0), Vec::<String>::new());
    // the software renderer draws none
    g.m.store.data_mut().client.as_deref_mut().unwrap().looked.set(crate::play::scene::ShaderState::Unavailable);
    assert!(frame_of_looks(&mut g).looks.is_empty());
}

#[test]
fn a_look_that_is_none_is_an_error_of_the_line_that_gives_it() {
    let _one = lock();
    let mut g = Game::new(&["local all, bad = {}, {
           function() Look.unit(1, {high = 1}) end,
           function() Look.unit(1, {[1] = 1}) end,
           function() Look.unit(1) end,
           function() Look.unit('a', {}) end,
           function() Look.unit(1, {up = 'a'}) end,
           function() Look.unit(1, {up = 0 / 0}) end,
           function() Look.units({1, 2}, {up = 1e300}) end,
           function() Look.units({1, 2}, {up = {1}}) end,
           function() Look.units({1, 2.5}, {}) end,
           function() Look.units(1, {}) end,
           function() Look.features({1, 2}, {1}, {}) end,
           function() Look.features({1}, nil, {}) end,
           function() Look.feature(1, nil, {}) end,
         }
         Client.on('frame', function()
           for i, f in ipairs(bad) do all[i] = select(2, pcall(f)) end
           error(table.concat(all, '\\n'), 0)
         end)"]);
    let s = frame_of_looks(&mut g);
    assert!(s.looks.is_empty());
    let want = [
        "unit: a look has no field high",
        "unit: a field has no name",
        "unit: the fields are not a table",
        "unit: a unit is a whole number",
        "unit: the field up is neither a list of numbers nor a number",
        "unit: the field up has a number that is infinite, not a number or too large",
        "units: the field up has a number that is infinite, not a number or too large",
        "units: the field up has fewer than 2 numbers",
        "units: bad argument #1 (a list of integers is expected)",
        "units: a list is missing",
        "features: the lists are not of one length",
        "features: a list is missing",
        "feature: a cell is two whole numbers",
    ];
    let want: Vec<String> = want.iter().enumerate().map(|(i, w)| format!("main.lua:{}: Look.{w}", i + 2)).collect();
    assert_eq!(g.said(0)[0].lines().collect::<Vec<_>>(), want);
}

#[test]
fn looks_count_towards_the_things_drawn_and_say_what_became_of_them() {
    let _one = lock();
    let mut g = Game::new(&["local ids = {} for i = 1, 65536 do ids[i] = i end
         Client.on('frame', function()
           -- each call counts one more than its things
           for i = 1, 3 do Look.units(ids, {up = 1}) end
           Look.units(ids, {}) error('no', 0)
         end)", "Client.on('frame', function() error(Look.state(), 0) end)"]);
    let shown = frame_of_looks(&mut g).looked;
    assert_eq!(g.said(0), ["main.lua:5: Look.units: more than 262144 things are drawn in a frame"]);
    for state in [ShaderState::Unavailable, ShaderState::On] {
        shown.set(state);
        frame_of_looks(&mut g);
    }
    let mut said = g.said(1);
    said.sort();
    assert_eq!(said, ["on", "unavailable", "waiting"]);
}

/// The renderer tells a shader from another by its text's place, so a changed folder gives it a new one.
#[test]
fn a_shader_of_a_changed_folder_takes_the_place_of_the_old_one() {
    let _one = lock();
    let mist = |digest: u8, text: &str| ScriptMod { digest: [digest; 32], name: "Mist".into(), on: true, shaders: vec![script(text, None)], ..Default::default() };
    let mut g = Game::of(vec![mist(1, "old")]);
    let drawn = |g: &mut Game| {
        g.input(&[]);
        let h = g.m.store.data_mut();
        h.present.as_deref_mut().unwrap().disp.ensure();
        h.present.as_deref_mut().unwrap().disp.live = Some(Vec::new());
        scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
        scene::take(h).unwrap().shaders.remove(0).shaders.remove(0)
    };
    let old = drawn(&mut g);
    old.shown.set(ShaderState::Failed);
    assert_eq!(*old.text, b"old");
    assert_eq!(renew(g.m.store.data_mut(), vec![mist(2, "new")]), ["Mist"]);
    let new = drawn(&mut g);
    assert_eq!((&new.text[..], new.shown.get()), (&b"new"[..], ShaderState::Waiting));
}

#[test]
fn a_script_gives_its_shader_numbers_and_asks_what_became_of_it() {
    let _one = lock();
    let named = |name: &str, when| Script { name: name.into(), ..script("fn effect", when) };
    let main = "local n = 0
        Client.on('frame', function()
          n = n + 1
          assert(Shader.version() == 3)
          if n == 1 then Shader.send('b.wgsl', string.pack('<ffffffff', 1, 2, 3, 4, 0/0, 1/0, -1/0, -0.5)) end
          if n == 2 then
            Shader.send('a.wgsl', ('x'):rep(4096)) Shader.send('a.wgsl', '')
            for _, bad in ipairs({{'c.wgsl', ''}, {'a.wgsl', ('x'):rep(4112)}, {'a.wgsl', ('x'):rep(12)}, {'a.wgsl', 1}, {'a.wgsl'}, {}}) do
              assert(not pcall(Shader.send, bad[1], bad[2]))
            end
          end
          assert(not pcall(Shader.made, 'a.wgsl') and not pcall(Shader.made))
          error(Shader.state('a.wgsl') .. ' ' .. Shader.state('b.wgsl') .. ' ' .. Shader.made('held') .. ' ' .. tostring(Shader.time()) .. ' ' .. tostring(Shader.limit()), 0)
        end)";
    let pictures = ["other", "held"].map(|n| crate::play::scene::Picture { name: n.into(), size: crate::play::scene::PictureSize::World(1), wide: false, keep: true, repeat: false, levels: 1, made: Default::default() });
    let m = ScriptMod { digest: [6; 32], name: "Wave".into(), on: true, scripts: vec![script(main, None)], shaders: vec![named("a.wgsl", None), named("b.wgsl", Some(0))], pictures: pictures.to_vec(), settings: vec![setting("b", SettingKind::Bool { default: true }, 1)], ..Default::default() };
    let mut g = Game::of(vec![m]);
    let frame = |g: &mut Game, scene: bool| {
        g.input(&[]);
        let h = g.m.store.data_mut();
        let disp = &mut h.present.as_deref_mut().unwrap().disp;
        disp.ensure();
        disp.live = Some(Vec::new());
        if scene {
            scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
        }
        scene::take(h).map(|mut s| s.shaders.remove(0))
    };
    let first = frame(&mut g, true).unwrap();
    first.took.set(Some(2.5));
    first.may_take.set(Some(20.0));
    first.pictures[1].made.add(2);
    let first = first.shaders;
    let floats: Vec<f32> = first[1].sent.data.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    assert_eq!((first[0].sent.data.len(), floats), (0, vec![1.0, 2.0, 3.0, 4.0, 0.0, f32::MAX, f32::MIN, -0.5]));
    first[0].shown.set(ShaderState::On);
    first[1].shown.set(ShaderState::Slow);
    // the numbers were for one frame, and an empty text is none
    assert!(frame(&mut g, true).unwrap().shaders.iter().all(|s| s.sent.data.is_empty()));
    g.client().defs[0].settings[0].word = 0;
    g.input(&[]);
    let mut said = g.said(0);
    said.sort();
    assert_eq!(said, ["on off 2 2.5 20.0", "on slow 2 2.5 20.0", "waiting waiting 0 nil nil"]);
}

/// A mod with a shader of shapes and an effect.
fn shapes_mod(main: &str) -> ScriptMod {
    use crate::play::scene::{ShaderBlend, ShaderPart};
    let shader = |name: &str, shapes| Script { name: name.into(), part: ShaderPart { shapes, ..Default::default() }, ..script("", None) };
    ScriptMod { digest: [6; 32], name: "Sparks".into(), on: true, scripts: vec![script(main, None)], shaders: vec![shader("s.wgsl", Some((6, ShaderBlend::Over))), shader("e.wgsl", None)], ..Default::default() }
}

/// What the mod's shaders were sent in the next frame.
fn sent(g: &mut Game) -> Vec<crate::play::scene::Sent> {
    g.input(&[]);
    let h = g.m.store.data_mut();
    let disp = &mut h.present.as_deref_mut().unwrap().disp;
    disp.ensure();
    disp.live = Some(Vec::new());
    scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
    scene::take(h).unwrap().shaders.remove(0).shaders.into_iter().map(|s| s.sent).collect()
}

#[test]
fn a_script_says_how_many_shapes_are_drawn() {
    let _one = lock();
    let main = "local n, said, some = 0, {}, string.pack('<ffffffff', 1, 2, 3, 4, 5, 6, 7, 8)
        local calls = {
          function() Shader.send('s.wgsl', some) Shader.send('e.wgsl', some, 1) end,
          function() Shader.send('s.wgsl', some, 65536) end,
          function() Shader.send('s.wgsl', '', 7) end,
          function() Shader.send('s.wgsl', some) Shader.send('s.wgsl', some, 0) end,
          function() Shader.send('s.wgsl', ('x'):rep(1048576), 1) end,
          function()
            for _, bad in ipairs({{some, -1}, {some, 65537}, {some, 1.5}, {some, 'x'}, {('x'):rep(1048592), 1}, {('x'):rep(15), 1}}) do
              local ok, why = pcall(Shader.send, 's.wgsl', bad[1], bad[2])
              assert(not ok)
              said[#said + 1] = why:match('send: (.*)')
            end
            assert(not pcall(Shader.send, 'e.wgsl', ('x'):rep(4112)))
          end,
          -- the things drawn of a frame bound what its shaders are sent
          function()
            for i = 1, 4 do Shader.send('s.wgsl', '', 65535) end
            said[#said + 1] = select(2, pcall(Shader.send, 's.wgsl', some, 1)):match('send: (.*)')
            error(table.concat(said, '|'), 0)
          end,
        }
        Client.on('frame', function() n = n + 1 if calls[n] then calls[n]() end end)";
    let mut g = Game::of(vec![shapes_mod(main)]);
    let mut of = || sent(&mut g).iter().map(|s| (s.data.len(), s.shapes)).collect::<Vec<_>>();
    assert_eq!(of(), [(32, 2), (32, 0)]);
    assert_eq!(of(), [(32, 65536), (0, 0)]);
    assert_eq!(of(), [(0, 7), (0, 0)]);
    assert_eq!(of(), [(32, 0), (0, 0)]);
    assert_eq!(of(), [(1048576, 1), (0, 0)]);
    assert_eq!(of(), [(0, 0); 2]);
    assert_eq!(of(), [(0, 65535), (0, 0)]);
    let count = "a shader draws from 0 to 65536 shapes";
    let (many, odd) = ("a shader of shapes takes up to 65536 values of 16 bytes, four 32-bit floats each", "argument 2 is not a multiple of 16 bytes: four 32-bit floats for each value");
    assert_eq!(g.said(0), [[count, count, count, count, many, odd, "more than 262144 things are drawn in a frame"].join("|")]);
}

#[test]
fn a_script_gives_a_shader_columns_of_numbers() {
    let _one = lock();
    let main = "local n, said, long = 0, {}, {}
        for i = 1, 65536 do long[i] = i end
        local calls = {
          -- by row, 4 columns a value, the missing ones 0; one number for all rows; and what is no number of a shader's
          function() Shader.rows('s.wgsl', 2, {1, 2, 3}, 0.5, {5, 6}, {0/0, 1/0}, {7, 8}) end,
          function() Shader.rows('e.wgsl', 3, long, 1) end,
          function() Shader.rows('s.wgsl', 0, {}, 1) Shader.rows('e.wgsl', 0) end,
          -- shapes without numbers, and the largest there are
          function() Shader.rows('s.wgsl', 5) end,
          function() Shader.rows('s.wgsl', 65536, long, long) end,
          function()
            local two = {1, 2}
            for _, bad in ipairs({
              {'x.wgsl', 1}, {'s.wgsl'}, {'s.wgsl', -1}, {'s.wgsl', 1.5}, {'s.wgsl', '2', two}, {'s.wgsl', 65537, 1}, {'s.wgsl', 3, 1, two}, {n = 4, 's.wgsl', 2, nil, two},
              {'s.wgsl', 2, {1, 'x'}}, {'s.wgsl', 1, table.unpack(long, 1, 17)}, {'s.wgsl', 65536, long, 1, 1, 1, 1}, {'e.wgsl', 257, 1}, {n = 3, nil, 1, 1}, {two, 1},
            }) do
              local ok, why = pcall(Shader.rows, table.unpack(bad, 1, bad.n or #bad))
              assert(not ok)
              said[#said + 1] = why:match('rows: (.*)')
            end
            Shader.rows('s.wgsl', 1, two)
            error(table.concat(said, '|'), 0)
          end,
          function() local there = 1 Shader.rows('s.wgsl', 1, 'x') end,
        }
        Client.on('frame', function() n = n + 1 if calls[n] then calls[n]() end end)";
    let mut g = Game::of(vec![shapes_mod(main)]);
    let floats = |b: &[u8]| b.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect::<Vec<_>>();
    let mut of = || sent(&mut g).iter().map(|s| (floats(&s.data), s.shapes)).collect::<Vec<_>>();
    assert_eq!(of(), [(vec![1.0, 0.5, 5.0, 0.0, 7.0, 0.0, 0.0, 0.0, 2.0, 0.5, 6.0, f32::MAX, 8.0, 0.0, 0.0, 0.0], 2), (vec![], 0)]);
    assert_eq!(of(), [(vec![], 0), (vec![1.0, 1.0, 0.0, 0.0, 2.0, 1.0, 0.0, 0.0, 3.0, 1.0, 0.0, 0.0], 0)]);
    assert_eq!(of(), [(vec![], 0), (vec![], 0)]);
    assert_eq!(of(), [(vec![], 5), (vec![], 0)]);
    let most = of();
    assert_eq!((most[0].0.len(), most[0].1, &most[0].0[262140..]), (262144, 65536, &[65536.0, 65536.0, 0.0, 0.0][..]));
    assert_eq!(of(), [(vec![1.0, 0.0, 0.0, 0.0], 1), (vec![], 0)]);
    let (rows, none) = ("argument 2 is not a number of rows from 0 to 65536", "is neither a list of numbers nor a number");
    let want = [
        "the mod has no shader x.wgsl", rows, rows, rows, rows, rows, "argument 4 has fewer than 3 numbers", &format!("argument 3 {none}"), "argument 3 is not a list of numbers",
        "more than 16 columns", "a shader of shapes takes up to 65536 values of 16 bytes, four 32-bit floats each", "an effect takes up to 256 values of 16 bytes, four 32-bit floats each",
        "argument 1 is not a string", "argument 1 is not a string",
    ];
    assert_eq!(g.said(0), [want.join("|")]);
    // the line is the mod's own
    sent(&mut g);
    assert!(g.said(0).contains(&format!("main.lua:24: Shader.rows: argument 3 {none}")), "{:?}", g.said(0));
}

/// The instructions and the time that giving a shader its rows takes a mod.
#[test]
#[ignore = "a measurement"]
fn the_cost_of_a_shaders_rows() {
    let _one = lock();
    for (rows, columns, times) in [(1000, 8, 4), (8192, 8, 4), (8192, 16, 4), (65536, 4, 1)] {
        let mut g = Game::of(vec![shapes_mod(&format!(
            "local columns = {{}}
             for k = 1, {columns} do columns[k] = {{}} for i = 1, {rows} do columns[k][i] = i + k / 8 end end
             Client.on('frame', function() for _ = 1, {times} do Shader.rows('s.wgsl', {rows}, table.unpack(columns)) end end)"
        ))]);
        g.input(&[]);
        let from = Instant::now();
        (0..20).for_each(|_| drop(g.input(&[])));
        println!("{rows} rows of {columns}: {} instructions, {:?}", g.client().mods[0].tally as f64 * 1000.0 / times as f64, from.elapsed() / (20 * times));
        assert!(g.said(0).is_empty(), "{:?}", g.said(0));
    }
}

#[test]
fn numbers_for_a_frame_without_a_scene_are_gone() {
    let _one = lock();
    let main = "local n = 0 Client.on('frame', function() n = n + 1 if n == 1 then Shader.send('main.lua', ('x'):rep(16)) end end)";
    let m = ScriptMod { digest: [6; 32], name: "Wave".into(), on: true, scripts: vec![script(main, None)], shaders: vec![script("fn effect", None)], ..Default::default() };
    let mut g = Game::of(vec![m]);
    g.input(&[]);
    let h = g.m.store.data_mut();
    let disp = &mut h.present.as_deref_mut().unwrap().disp;
    disp.ensure();
    disp.live = Some(Vec::new());
    assert!(scene::take(h).is_none());
    scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
    assert!(scene::take(h).unwrap().shaders[0].shaders[0].sent.data.is_empty());
}

#[test]
fn a_script_reads_the_wind_and_the_tides() {
    let _one = lock();
    // the example mod itself, with its texts taken instead of drawn
    let taken = "local t = {}
        Draw = {fill = function() end, text = function(x, y, s)
            t[#t + 1] = x .. ',' .. y .. ' ' .. s
            if #t == 2 then
                local speed, strength, dx, dz = View.wind()
                local lo, hi = Map.windRange()
                error(table.concat({table.concat(t, ' | '), speed, strength, dx, dz, lo, hi, Map.tidal()}, '; '), 0)
            end
        end}\n";
    let script = format!("{taken}{}", include_str!("../../../../mods/examples/weather/main.lua"));
    let digest = crate::mods::hex(&crate::mods::sha256(include_bytes!("../../../../mods/examples/weather/main.lua")));
    assert!(include_str!("../../../../mods/examples/weather/mod.json").contains(&digest), "mods/examples/weather/mod.json names main.lua by its digest, {digest}");
    let mut g = Game::new(&[&script]);
    let h = g.m.store.data_mut();
    h.gw32(L::Game::windSpeed, 2500);
    h.gw32(L::Game::windStrength, 0.5f32.to_bits());
    h.gw32(L::Game::windSpeedMin, 100);
    h.gw32(L::Game::windSpeedMax, 3000);
    h.gw32(L::Game::tidal, 20f32.to_bits());
    h.mem.w32(VIEW_BASE + PV::windX as u32, -5000i32 as u32);
    h.mem.w32(VIEW_BASE + PV::windZ as u32, 0);
    h.mem.w32(VIEW_BASE + PV::tick as u32, 30 * 3725);
    g.input(&[]);
    g.m.store.data_mut().present.as_deref_mut().unwrap().disp.ensure();
    draw_layer(&mut g.m.store, STATE, 2).unwrap();
    // the settings of this game make the corner the top right one (1)
    assert_eq!(g.said(0), ["390,39 1:02:05   Tidal 20 | 390,50 Wind 2500 to W, 50% (100-3000); 2500; 0.5; -5000; 0; 100; 3000; 20.0"]);
}

#[test]
fn snap_puts_an_extractor_on_the_whole_of_a_deposit_or_leaves_it() {
    let _one = lock();
    // deposits (west, north, size, metal of a cell) on ground with a little metal; no site is valid on column 60 or beyond, where the
    // third has its last column, nor is the one at (6, 25)
    let stub = "local DEPOSITS = {{20, 10, 3, 200}, {40, 10, 2, 200}, {58, 10, 3, 200},
          {10, 25, 3, 50}, {15, 25, 3, 200},
          {30, 25, 3, 100}, {34, 25, 3, 255}, {45, 25, 3, 100}, {48, 25, 3, 255}, {4, 35, 3, 200},
          {44, 33, 2, 200}, {46, 33, 3, 50}}
        Map = {size = function() return 80, 40 end, metal = function(cx, cz, w, h)
          local cells = {}
          for z = cz, cz + h - 1 do
            for x = cx, cx + w - 1 do
              local m = (x < 0 or z < 0 or x >= 80 or z >= 40) and 0 or 3
              for _, d in ipairs(DEPOSITS) do
                if x >= d[1] and x < d[1] + d[3] and z >= d[2] and z < d[2] + d[3] then m = d[4] end
              end
              cells[#cells + 1] = string.char(m)
            end
          end
          return table.concat(cells)
        end}
        Site = {test = function(type, sites)
          local valid = {}
          for i = 1, #sites // 2 do
            local x, z = sites[2 * i - 1], sites[2 * i]
            valid[i] = x + UnitDefs[type].footprintX <= 60 and not (x == 6 and z == 25)
          end
          return valid
        end}\n";
    let script = format!("{stub}{}", include_str!("../../../../mods/snap/main.lua"));
    let settings = [3, 1, 3].map(|w| setting("n", SettingKind::Int { default: 0, min: 0, max: 10 }, w)).to_vec();
    let mut g = Game::of(vec![ScriptMod { name: "Snap".into(), on: true, scripts: vec![self::script(&script, None)], settings, ..Default::default() }]);
    const DEFS: u32 = 0x40_0000;
    let h = g.m.store.data_mut();
    use L::UnitDef as U;
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    // an extractor of 3 by 3 cells and one of 5 by 5
    for (ty, size) in [(1u32, 3), (2, 5)] {
        let d = h.blk(DEFS) + U::SIZE * ty;
        h.mem.w16(d + U::footprintx, size);
        h.mem.w16(d + U::footprintz, size);
        h.mem.w32(d + U::extractsMetal, 0.001f32.to_bits());
    }
    let mem = g.m.store.data().mem;
    let mut site = |ty: i32, cx: u32, cz: u32| {
        // a frame each, as in a match: the limit of instructions is a frame's
        g.input(&[]);
        mem.w32(BUFFER, cx);
        mem.w32(BUFFER + 4, cz);
        let moved = build_site(&mut g.m.store, STATE, ty, BUFFER).unwrap();
        (moved, mem.r32(BUFFER), mem.r32(BUFFER + 4))
    };
    // from every site near the deposit: onto the whole of it when that is within the radius, and else not at all, never onto its edge
    for cz in 3..=17u32 {
        for cx in 13..=27u32 {
            let near = cx.abs_diff(20) <= 3 && cz.abs_diff(10) <= 3;
            let want = if near && (cx, cz) != (20, 10) { (1, 20, 10) } else { (0, cx, cz) };
            assert_eq!(site(1, cx, cz), want, "from {cx}, {cz}");
            // the larger one covers it from up to a cell off its middle, and goes as near the middle as the radius lets it
            let near = cx.abs_diff(19) <= 4 && cz.abs_diff(9) <= 4;
            let want = if near && (cx, cz) != (19, 9) { (1, 19u32.clamp(cx - 3, cx + 3), 9u32.clamp(cz.saturating_sub(3), cz + 3)) } else { (0, cx, cz) };
            assert_eq!(site(2, cx, cz), want, "from {cx}, {cz}");
        }
    }
    // four sites have the smaller deposit equally near their middle: the nearest of them, from either side
    assert_eq!(site(1, 37, 8), (1, 39, 9));
    assert_eq!(site(1, 42, 8), (1, 40, 9));
    assert_eq!(site(1, 37, 12), (1, 39, 10));
    assert_eq!(site(1, 42, 12), (1, 40, 10));
    // where the whole deposit has no valid site, the best of those that are
    assert_eq!(site(1, 55, 10), (1, 57, 10));
    // a deposit within the radius, with a richer one that the radius ends in on its other side, with a richer one a cell from it, and
    // with a richer one that touches it
    assert_eq!(site(1, 11, 25), (1, 10, 25));
    assert_eq!(site(1, 27, 25), (1, 30, 25));
    assert_eq!(site(1, 42, 25), (1, 45, 25));
    // a small one with more metal than the larger one that touches it
    assert_eq!(site(1, 46, 32), (1, 44, 33));
    // the radius ends in the only deposit: not to bare ground either, from a site that isn't valid; and at the map's border
    assert_eq!(site(1, 6, 25), (0, 6, 25));
    assert_eq!(site(1, 0, 34), (0, 0, 34));
    // away from any deposit, on ground that is the same everywhere
    assert_eq!(site(1, 50, 30), (0, 50, 30));
}

#[test]
fn snap_moves_a_plant_that_needs_a_vent_onto_it() {
    let _one = lock();
    // a site is valid for the plant of 4 by 4 cells when the vent at (20, 10) is under it, as the yard map below would have it
    let stub = "Site = {test = function(type, sites)
          local valid = {}
          for i = 1, #sites // 2 do
            local x, z = sites[2 * i - 1], sites[2 * i]
            valid[i] = x <= 20 and x + 4 > 20 and z <= 10 and z + 4 > 10
          end
          return valid
        end}\n";
    let script = format!("{stub}{}", include_str!("../../../../mods/snap/main.lua"));
    let settings = [3, 1, 3].map(|w| setting("n", SettingKind::Int { default: 0, min: 0, max: 10 }, w)).to_vec();
    let mut g = Game::of(vec![ScriptMod { name: "Snap".into(), on: true, scripts: vec![self::script(&script, None)], settings, ..Default::default() }]);
    const DEFS: u32 = 0x40_0000;
    const YARD: u32 = 0x41_0000;
    const FEATURES: u32 = 0x42_0000;
    let h = g.m.store.data_mut();
    half_in_sight(h);
    use L::{Feature as F, UnitDef as U};
    h.gw32(L::Game::unitDefCount, 3);
    h.gw32(L::Game::defs, DEFS);
    // the first type has a yard map with vent cells, the second one without
    for (ty, cell) in [(1u32, 0x8f_u8), (2, 0x2f)] {
        let d = h.blk(DEFS) + U::SIZE * ty;
        h.mem.w16(d + U::footprintx, 4);
        h.mem.w16(d + U::footprintz, 4);
        h.mem.w32(d + U::yardmap, YARD + 64 * ty);
        for i in 0..16 {
            h.mem.w8(h.blk(YARD + 64 * ty) + i, cell);
        }
    }
    h.gw32(L::Game::featureCount, 1);
    h.gw32(L::Game::features, FEATURES);
    let vent = h.blk(FEATURES);
    h.mem.w16(vent + F::footprintX, 1);
    h.mem.w16(vent + F::footprintZ, 1);
    h.mem.w16(vent + F::flags16, 1 << 5);
    let row = VIEW_BASE + PV::features as u32;
    h.mem.w16(row + ViewFeature::cellX as u32, 20);
    h.mem.w16(row + ViewFeature::cellZ as u32, 10);
    g.input(&[]);
    let mem = g.m.store.data().mem;
    let mut site = |ty: i32, cx: u32, cz: u32| {
        mem.w32(BUFFER, cx);
        mem.w32(BUFFER + 4, cz);
        let moved = build_site(&mut g.m.store, STATE, ty, BUFFER).unwrap();
        (moved, mem.r32(BUFFER), mem.r32(BUFFER + 4))
    };
    // the vent is not explored yet, and then is while the pointer rests
    assert_eq!(site(1, 15, 10), (0, 15, 10));
    mem.w32(VIEW_BASE + PV::featureCount as u32, 1);
    mem.w32(VIEW_BASE + PV::tick as u32, 2);
    // onto the site that has the vent in its middle, from one that isn't valid and from one that is
    assert_eq!(site(1, 15, 10), (1, 18, 8));
    assert_eq!(site(1, 20, 10), (1, 18, 8));
    assert_eq!(site(1, 18, 8), (0, 18, 8));
    // too far from the vent, and a building that needs none: left where they are
    assert_eq!(site(1, 8, 10), (0, 8, 10));
    assert_eq!(site(2, 15, 10), (0, 15, 10));
}

fn pcm() -> Arc<crate::play::client_sound::Pcm> {
    Arc::new(crate::play::client_sound::Pcm { rate: 22050, channels: 1, data: vec![1] })
}

/// The sound requests that the mods' rules leave of `lines`.
fn ruled(g: &mut Game, lines: &[&str]) -> Vec<String> {
    let mut l: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    super::rules::sounds(g.m.store.data_mut(), &mut l, 0);
    l
}

#[test]
fn sounds_are_silenced_replaced_and_not_repeated_by_name() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.soundRule('Lasrfir1', false) Client.soundRule('nanlath1.wav', true, 45) Client.soundRule('button5', 'other.wav')
         Client.soundRule('both', false) assert(not pcall(Client.soundRule, 'a', 'x/y')) assert(not pcall(Client.soundRule, 'a', 1))
         Client.on('frame', function() end)",
        "Client.soundRule('both', 'second') Client.soundRule('count1', 'two.wav') Client.on('frame', function() if off then return end off = 1 end)",
    ]);
    g.input(&[]);
    let lines = ["9 play lasrfir1 -585 - - -", "9 play BUTTON5 -1585 10 0 -3", "9 play_file count1.WAV -585 - - -", "9 play Victory Condition -585 - - -", "9 play both -585 - - -", "9 stop_all - - - - -"];
    assert_eq!(ruled(&mut g, &lines), ["9 play other -1585 10 0 -3", "9 play_file two.WAV -585 - - -", "9 play Victory Condition -585 - - -", "9 play second -585 - - -", "9 stop_all - - - - -"]);
    // a sound asked for again and again is played once, until 45 ticks pass with no request
    let asked: Vec<usize> = [30, 60, 90, 135, 180].iter().map(|t| ruled(&mut g, &[&format!("{t} play_file nanlath1.WAV -585 - - -")]).len()).collect();
    assert_eq!(asked, [1, 0, 0, 1, 1]);
    // a mod that is switched off takes its rules along
    g.client().defs[1].on = false;
    g.client().mods[1].stale = true;
    g.input(&[]);
    assert_eq!(ruled(&mut g, &["200 play both -585 - - -", "200 play_file count1.WAV -585 - - -"]), ["200 play_file count1.WAV -585 - - -"]);
}

/// What the message log gets for `text`.
fn written(g: &mut Game, text: &str) -> String {
    let h = g.m.store.data_mut();
    h.mem.write(BUFFER, text.as_bytes());
    let n = super::rules::message(h, BUFFER, text.len() as i32);
    String::from_utf8(h.mem.read(BUFFER, n as usize)).unwrap()
}

#[test]
fn a_message_has_the_text_a_mod_gives_it() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.textRule('Ressurection failed', 'Resurrection failed') Client.textRule('Arrived', '') Client.textRule('Guarding', 'first')",
        "Client.textRule('Guarding', 'second') Client.textRule('Building', string.rep('x', 70)) Client.textRule('Landing', 'no') Client.textRule('Landing')",
    ]);
    g.input(&[]);
    assert_eq!(written(&mut g, "Necro: Ressurection failed"), "Necro: Resurrection failed");
    assert_eq!(written(&mut g, "Ressurection failed"), "Resurrection failed");
    assert_eq!(written(&mut g, "Necro: Arrived"), "");
    assert_eq!(written(&mut g, "Necro: Guarding"), "Necro: second");
    assert_eq!(written(&mut g, "Building").len(), 63);
    for same in ["Necro: Landing", "Arrived at last", "<Player> hello"] {
        assert_eq!(written(&mut g, same), same);
    }
}

/// The message of an action 9: its player and its text.
fn message_of(a: &[i32]) -> (i32, String) {
    assert_eq!((a[0], a[1] as usize), (9, a.len() - 2));
    let text: Vec<u8> = a[4..].iter().flat_map(|w| w.to_le_bytes()).collect();
    assert_eq!(text.len(), (a[3] as usize).next_multiple_of(4));
    (a[2], String::from_utf8(text[..a[3] as usize].to_vec()).unwrap())
}

#[test]
fn a_script_adds_lines_to_the_message_log() {
    let _one = lock();
    let mut g = Game::new(&[
        "Client.message('hello') Client.message('<Bot> hi', 9) Client.message('') Client.message('a\\nb\\0c\\127') Client.message(string.rep('x', 70), 0)
         for _, player in ipairs({-1, 10}) do assert(not pcall(Client.message, 'no', player)) end assert(not pcall(Client.message))",
    ]);
    g.input(&[]);
    let mut lines = Vec::new();
    loop {
        let a = g.action();
        if a.is_empty() {
            break;
        }
        lines.push(message_of(&a));
    }
    let want = [(10, "hello".to_string()), (9, "<Bot> hi".to_string()), (10, "a b c ".to_string()), (0, "x".repeat(63))];
    assert_eq!(lines, want);
}

#[test]
fn scripts_are_told_of_the_chat_before_the_frame() {
    let _one = lock();
    let hears = "local seen = {} Client.on('chat', function(c) seen[#seen + 1] = c.player .. '=' .. c.text return true end)
         Client.on('frame', function() local s = table.concat(seen, ' ') seen = {} if s ~= '' then error(s, 0) end end)";
    let mut g = Game::new(&[hears, "", hears]);
    let say = |g: &mut Game, player: i32, line: &[u8]| {
        let h = g.m.store.data_mut();
        h.mem.write(BUFFER, line);
        super::rules::chat(h, player, BUFFER, line.len() as i32);
    };
    // a line of the frame in which the scripts start is theirs too
    say(&mut g, 1, b"early");
    g.input(&[]);
    say(&mut g, 0, b"one");
    say(&mut g, 7, b"two");
    say(&mut g, 7, b"");
    g.input(&[]);
    // each line once
    g.input(&[]);
    for i in [0, 2] {
        assert_eq!(g.said(i), ["0=one 7=two", "1=early"]);
    }
    // the longest line, and the most lines
    (0..70).for_each(|_| say(&mut g, 2, &[b'y'; 300]));
    assert_eq!((g.client().chat.len(), g.client().chat[0].1.len()), (MAX_CHAT, MAX_CHAT_LINE));
    // a match's lines go with it
    end_match(g.m.store.data_mut());
    assert!(g.client().chat.is_empty());
    say(&mut g, 1, b"late");
    assert!(g.client().chat.is_empty());
}

/// A language model that notes what it is asked and gives what the test puts there.
#[derive(Clone, Default)]
struct Model(std::sync::Arc<std::sync::Mutex<(Vec<[String; 2]>, Option<Option<String>>)>>);

impl ask::Llm for Model {
    fn service(&self) -> &str {
        "Tester"
    }
    fn ask(&mut self, instructions: String, question: String) {
        self.0.lock().unwrap().0.push([instructions, question]);
    }
    fn answer(&mut self) -> Option<Option<String>> {
        self.0.lock().unwrap().1.take()
    }
}

#[test]
fn the_script_of_the_machine_that_runs_the_match_asks_the_language_model() {
    let _one = lock();
    let asks = "local n, last Client.on('frame', function()
           if not n then n = Client.ask('Be Dan.', 'hi') error('asked ' .. tostring(n), 0) end
           local a = Client.answer(n) local other = Client.answer(n + 1) if a ~= last then last = a error(tostring(a) .. ' ' .. tostring(other), 0) end end)";
    let waits = "Client.on('frame', function() error(tostring(Client.ask('', 'me too')) .. ' ' .. tostring(Client.answer(1)), 0) end)";
    let checks = "assert(not pcall(Client.ask, 'x')) assert(not pcall(Client.ask, string.rep('x', 4097), '')) assert(not pcall(Client.ask, '', string.rep('x', 513))) assert(not pcall(Client.answer))";
    let mut g = Game::new(&[asks, waits, checks]);
    // this machine doesn't run the match, and then it does
    let model = Model::default();
    ask::install(Box::new(model.clone()));
    g.input(&[]);
    assert_eq!((g.says(0), g.says(1)), (vec!["asked nil".to_string()], vec!["nil false".to_string()]));
    assert!(g.runs(2) && g.client().asks.take_said().is_empty());
    g.client().asks.hosts = true;
    g.input(&[]);
    // one question at a time, and an answer is for the mod that asked
    assert_eq!((g.says(0), g.says(1)), (vec!["asked 1".to_string()], vec!["nil false".to_string()]));
    assert_eq!(model.0.lock().unwrap().0, [["Be Dan.".to_string(), "hi".to_string()]]);
    // the others are told where the chat may go
    let said = g.client().asks.take_said();
    assert!(said.len() == 1 && said[0].0.is_none() && String::from_utf8_lossy(&said[0].1).contains("Tester"), "{said:?}");
    g.input(&[]);
    assert_eq!(g.says(0), Vec::<String>::new());
    // one line in the game's characters, and no longer than 255
    model.0.lock().unwrap().1 = Some(Some(format!(" \u{201c}Nice\u{201d}\n\tbase\u{2014}that\u{2019}s it\u{2026}\u{7} \u{1f3a9} {}", "x".repeat(300))));
    g.input(&[]);
    assert_eq!(g.says(0), [format!("\"Nice\" base-that's it... {} false", "x".repeat(230))]);
    // the next question waits for its time, here and in the match after
    g.says(1);
    g.input(&[]);
    assert_eq!(g.says(1), ["nil false"]);
    end_match(g.m.store.data_mut());
    assert!(!g.client().asks.hosts && g.client().asks.take_said().is_empty() && !g.client().asks.rested());
}

#[test]
fn accents_go_to_the_model_and_come_back_as_the_game_has_them() {
    let _one = lock();
    // a chat line has an accented letter as one byte, a script's file as UTF-8
    let mut g = Game::new(&["local n Client.on('frame', function() n = n or Client.ask('\\u{e9}', '\\xe9') local a = Client.answer(n) if a then error(tostring(a == 'Sch\\xf6n'), 0) end end)"]);
    let model = Model::default();
    ask::install(Box::new(model.clone()));
    g.client().asks.hosts = true;
    g.input(&[]);
    assert_eq!(model.0.lock().unwrap().0, [["\u{e9}".to_string(), "\u{e9}".to_string()]]);
    model.0.lock().unwrap().1 = Some(Some("Sch\u{f6}n".to_string()));
    g.input(&[]);
    assert_eq!(g.says(0), ["true"]);
}

#[test]
fn a_question_without_an_answer_gives_false() {
    let _one = lock();
    let mut g = Game::new(&["local n Client.on('frame', function() n = n or Client.ask('', 'hi') error(tostring(n) .. ' ' .. tostring(Client.answer(n)), 0) end)"]);
    let model = Model::default();
    ask::install(Box::new(model.clone()));
    g.client().asks.hosts = true;
    g.input(&[]);
    assert_eq!(g.says(0), ["1 nil"]);
    // no more of an answer than spaces is none
    model.0.lock().unwrap().1 = Some(Some(" \n ".to_string()));
    g.input(&[]);
    assert_eq!(g.says(0), ["1 false"]);
}

#[test]
fn a_script_speaks_for_a_computer_player() {
    let _one = lock();
    let says = "local lines = {'Nice\\nbase.', 'too soon'} Client.on('frame', function()
           local t = {} for _, p in ipairs({3, 4, 5}) do for _, l in ipairs(lines) do t[#t + 1] = tostring(Client.say(p, l)) end end error(table.concat(t, ' '), 0) end)
         assert(not pcall(Client.say, 10, 'x')) assert(not pcall(Client.say, 3))";
    let plain = "Client.on('frame', function() local t = {} for _, l in ipairs({'', ' ', '+kill', 'a:psst', '3,psst', 'E;psst', 'at last'}) do t[#t + 1] = tostring(Client.say(6, l)) end error(table.concat(t, ' '), 0) end)";
    let mut g = Game::new(&[says, plain]);
    let h = g.m.store.data_mut();
    // 3 and 6 are the computer's, 4 plays here and 5 isn't in the match
    for (slot, active, kind) in [(3, 1, 2), (6, 1, 2), (4, 1, 1), (5, 0, 2)] {
        let at = h.game + L::Game::players + L::Player::SIZE * slot;
        h.mem.w32(at + L::Player::active, active);
        h.mem.w8(at + L::Player::type_, kind);
    }
    g.input(&[]);
    assert_eq!(g.says(0), ["false false false false false false"]);
    assert!(g.client().asks.take_said().is_empty() && !g.says(1).is_empty());
    g.client().asks.hosts = true;
    g.input(&[]);
    assert_eq!((g.says(0), g.says(1)), (vec!["true false false false false false".to_string()], vec!["false false false false false false true".to_string()]));
    assert_eq!(g.client().asks.take_said(), [(Some(3), b"Nice base.".to_vec()), (Some(6), b"at last".to_vec())]);
}

/// The example of `docs/modding-reference.md`, as it is written there.
#[test]
fn the_examples_bot_answers_a_greeting_once_in_a_minute() {
    let _one = lock();
    let page = include_str!("../../../../docs/modding-reference.md").replace("\r\n", "\n");
    let script = page.split("## Lines in the chat").nth(1).unwrap().split("```lua\n").nth(1).unwrap().split("```").next().unwrap().to_string();
    let mut g = Game::new(&[&script]);
    let mut answer = |tick: u32, player: i32, line: &str| {
        let h = g.m.store.data_mut();
        h.mem.w32(VIEW_BASE + PV::tick as u32, tick);
        h.mem.write(BUFFER, line.as_bytes());
        super::rules::chat(h, player, BUFFER, line.len() as i32);
        g.input(&[]);
        assert_eq!(g.said(0).len(), 0);
        let a = g.action();
        (!a.is_empty()).then(|| message_of(&a))
    };
    let hello = Some((1, "<Bot> Hello. Nice base. Shame about it.".to_string()));
    let answers = [(5, 0, "gg"), (10, 1, "hello me"), (20, 0, "Hello bot"), (30, 0, "hello?"), (1819, 2, "hello"), (1820, 2, "hello")].map(|(t, p, l)| answer(t, p, l));
    assert_eq!(answers, [None, None, hello.clone(), None, None, hello]);
}

/// The example with a language model of `docs/modding-reference.md`, as it is written there: on the host's machine and on another's.
#[test]
fn the_examples_villain_answers_with_what_the_model_wrote() {
    let _one = lock();
    let page = include_str!("../../../../docs/modding-reference.md").replace("\r\n", "\n");
    let script = page.split("## Replies by a language model").nth(1).unwrap().split("```lua\n").nth(1).unwrap().split("```").next().unwrap().to_string();
    let run = |hosts: bool, came: Option<&str>| {
        let mut g = Game::new(&[&script]);
        let model = Model::default();
        ask::install(Box::new(model.clone()));
        let h = g.m.store.data_mut();
        let at = h.game + L::Game::players + L::Player::SIZE;
        h.mem.w32(at + L::Player::active, 1);
        h.mem.w8(at + L::Player::type_, 2);
        h.mem.write(BUFFER, b"Dan, you stink");
        super::rules::chat(h, 0, BUFFER, 14);
        g.client().asks.hosts = hosts;
        g.input(&[]);
        model.0.lock().unwrap().1 = Some(came.map(str::to_string));
        g.input(&[]);
        assert_eq!(g.said(0), Vec::<String>::new());
        let said = g.client().asks.take_said().into_iter().filter(|l| l.0 == Some(1)).map(|l| String::from_utf8(l.1).unwrap()).collect::<Vec<_>>();
        let asked = model.0.lock().unwrap().0.len();
        (asked, said)
    };
    assert_eq!(run(true, Some("Victory has a smell.")), (1, vec!["Victory has a smell.".to_string()]));
    assert_eq!(run(true, None), (1, vec!["Words fail me. The guns won't.".to_string()]));
    assert_eq!(run(false, None), (0, vec![]));
}

#[test]
fn a_script_is_told_the_result_and_its_sound_then_plays_on() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() local r = View.result() Client.sound('a.wav', 1) error(tostring(r), 0) end)"]);
    g.client().sounds.give(b"a.wav", Some(pcm()));
    let frame = |g: &mut Game, flags: u16| {
        g.m.store.data_mut().gw16(L::Game::endGameFlags, flags);
        g.input(&[]);
        started(g.m.store.data_mut())[0].keep
    };
    // not over; over with no result, as for a player who leaves; won
    assert_eq!([frame(&mut g, 0), frame(&mut g, 4), frame(&mut g, 0x24)], [false, false, true]);
    // in no order: a set keeps them
    let mut said = g.said(0);
    said.sort();
    assert_eq!(said, ["nil", "won"]);
    assert!(frame(&mut g, 0x44));
    assert!(g.said(0).contains(&"lost".to_string()));
}

/// The view's feature rows as cx, cz, type and whether drawn.
fn features(h: &Host) -> Vec<(u16, u16, u16, u8)> {
    (0..h.mem.r32(VIEW_BASE + PV::featureCount as u32)).map(|i| {
        let r = VIEW_BASE + PV::features as u32 + ViewFeature::SIZE as u32 * i;
        (h.mem.r16(r + ViewFeature::cellX as u32), h.mem.r16(r + ViewFeature::cellZ as u32), h.mem.r16(r + ViewFeature::featureIndex as u32), h.mem.r8(r + ViewFeature::drawn as u32))
    }).collect()
}

fn set_features(h: &Host, rows: &[(u16, u16, u16, u8)]) {
    h.mem.w32(VIEW_BASE + PV::featureCount as u32, rows.len() as u32);
    for (i, &(cx, cz, ty, drawn)) in rows.iter().enumerate() {
        let r = VIEW_BASE + PV::features as u32 + ViewFeature::SIZE as u32 * i as u32;
        h.mem.w16(r + ViewFeature::cellX as u32, cx);
        h.mem.w16(r + ViewFeature::cellZ as u32, cz);
        h.mem.w16(r + ViewFeature::featureIndex as u32, ty);
        h.mem.w8(r + ViewFeature::drawn as u32, drawn);
    }
}

#[test]
fn the_maps_walls_are_shown_until_they_are_seen_gone() {
    let _one = lock();
    let mut g = Game::new(&["Client.on('frame', function() UI.keepMapFeatures(on ~= false) on = not UI.selection()[1] end)"]);
    const DEFS: u32 = 0x40_0000;
    const CELLS: u32 = 0x50_0000;
    let h = g.m.store.data_mut();
    for (f, v) in [(L::Game::width, 64), (L::Game::height, 64), (L::Game::features, DEFS), (L::Game::featureCount, 4), (L::Game::cells, CELLS)] {
        h.gw32(f, v);
    }
    // 1 is a wall, 2 another kind of wall, 3 a tree
    for (i, flags) in [(1u32, 8u8), (2, 8), (3, 0)] {
        let d = h.blk(DEFS) + L::Feature::SIZE * i;
        // a picture; `flagsHigh` is the high byte of these flags
        h.mem.w16(d + L::Feature::flags16, 1 | (flags as u16) << 8);
    }
    let cells = h.blk(CELLS);
    for i in 0..64 * 64 {
        h.mem.w16(cells + L::Cell::SIZE * i + L::Cell::feature, 0xffff);
    }
    // on the map: walls of nobody at (40, 1), (50, 2) and (4, 3), one of player 0 at (41, 1), and a tree at (42, 1)
    for (cx, cz, ty, owner) in [(40u32, 1u32, 1u16, 10u8), (50, 2, 1, 10), (4, 3, 1, 10), (41, 1, 1, 0), (42, 1, 3, 10)] {
        let c = cells + L::Cell::SIZE * (cz * 64 + cx);
        h.mem.w16(c + L::Cell::feature, ty);
        h.mem.w8(c + 12, owner << 3);
    }
    half_in_sight(h);
    h.gw32(L::Game::ticks, 0);
    begin_match(h, "Nowhere", false);
    g.input(&[]);
    let frame = |g: &mut Game, rows: &[(u16, u16, u16, u8)]| {
        let h = g.m.store.data_mut();
        set_features(h, rows);
        super::walls::frame(h);
        features(h)
    };
    // out of sight: one that the game hides is drawn, one that the view no longer has comes back in its place, and a wall that
    // another stands on now is still shown as it was; the player's and the tree are as the view has them
    let got = frame(&mut g, &[(40, 1, 1, 0), (42, 1, 3, 1), (20, 5, 3, 1), (4, 60, 3, 1)]);
    assert_eq!(got, [(40, 1, 1, 1), (42, 1, 3, 1), (50, 2, 1, 1), (20, 5, 3, 1), (4, 60, 3, 1)]);
    assert_eq!(frame(&mut g, &[(40, 1, 2, 0)]), [(40, 1, 1, 1), (50, 2, 1, 1)]);
    // (4, 3) was in sight with no wall: it was seen to be gone, and stays so when the sight is lost
    let h = g.m.store.data_mut();
    for i in 0..1024 {
        h.mem.w8(VIEW_BASE + PV::sight as u32 + i, 1);
    }
    assert_eq!(frame(&mut g, &[]), [(40, 1, 1, 1), (50, 2, 1, 1)]);
    // switched off, nothing is added
    g.client().mods[0].map_features = false;
    assert_eq!(frame(&mut g, &[(40, 1, 1, 0)]), [(40, 1, 1, 0)]);
    // a saved game has none: its map is not the one the match started with
    g.m.store.data_mut().gw32(L::Game::ticks, 900);
    begin_match(g.m.store.data_mut(), "Nowhere", false);
    g.input(&[]);
    assert_eq!(frame(&mut g, &[]), []);
}

/// The example of `docs/modding-reference.md`, as it is written there.
#[test]
fn the_examples_rules_and_result_work() {
    let _one = lock();
    let page = include_str!("../../../../docs/modding-reference.md").replace("\r\n", "\n");
    let script = page.split("## Sounds, messages and walls of the game").nth(1).unwrap().split("```lua\n").nth(1).unwrap().split("```").next().unwrap().to_string();
    let mut g = Game::new(&[&script]);
    g.client().sounds.give(b"sounds/complete.wav", Some(pcm()));
    g.input(&[]);
    assert!(g.client().mods[0].map_features);
    assert_eq!(ruled(&mut g, &["9 play_file nanlath1.WAV -585 - - -", "39 play_file nanlath1.WAV -585 - - -"]).len(), 1);
    assert_eq!(written(&mut g, "Necro: Ressurection failed"), "Necro: Resurrection failed");
    g.m.store.data_mut().gw16(L::Game::endGameFlags, 0x24);
    let mut heard = Vec::new();
    for _ in 0..2 {
        g.input(&[]);
        heard.extend(started(g.m.store.data_mut()));
    }
    assert_eq!((heard.len(), heard[0].keep, g.said(0).len()), (1, true, 0));
}

/// The scene names operations by their places in the list: a `fill` is not widened into one of another layer or thing, though it
/// goes on from it.
#[test]
fn a_fill_is_not_widened_across_a_place_the_scene_keeps() {
    let _one = lock();
    let mut g = Game::new(&[""]);
    let h = g.m.store.data_mut();
    let disp = &mut h.present.as_deref_mut().unwrap().disp;
    disp.ensure();
    disp.live = Some(Vec::new());
    let mut x = 0;
    let mut fill = |h: &mut Host| {
        h.present.as_deref_mut().unwrap().disp.add("fill", [x, 40, x + 8, 48], "0", None);
        x += 8;
    };
    fill(h);
    scene::call(h, "View", &[128, 32, 640, 448, 0, 0]);
    fill(h);
    scene::call(h, "Layer", &[0]);
    fill(h);
    fill(h);
    scene::call(h, "Layer", &[2]);
    scene::call(h, "Thing", &[0, 1, 2, 0, 0, 0]);
    fill(h);
    scene::call(h, "Thing", &[0, 2, 2, 0, 0, 0]);
    fill(h);
    scene::call(h, "Layer", &[5]);
    fill(h);
    let s = scene::take(h).unwrap();
    assert_eq!(h.present.as_deref().unwrap().disp.live.as_ref().unwrap().len(), 6);
    assert_eq!(s.layers.iter().map(|(_, r)| r.clone()).collect::<Vec<_>>(), [2..3, 3..5, 5..6]);
    assert_eq!(s.things.iter().map(|t| t.ops.clone()).collect::<Vec<_>>(), [3..4, 4..5]);
}
