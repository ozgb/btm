//! The option `build_over_own_units` of a mod (`specs/mods.md`, section 4.6): the click takes a building site that only mobile units of
//! the player's own stand on, and the builder's order sends them off it. In matches on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{lines, Dir, PEOPLE};

const RULE: &str = r#""options": {"build_over_own_units": 1},"#;
/// The middle of the site, in world units: the click is at the middle of the battle view, where the camera puts it.
const SITE: (i32, i32) = (336, 912);
/// The pointer goes to the site with the build mode on, and a click follows.
const CLICK: &str = "40 mouse move 384 240\n58 shot\n60 mouse left down 384 240\n61 mouse left up 384 240\n70 shot\n400 shot\n";

/// A builder told by a click to build on the site where `units` stand: whether the site was valid under the pointer, and what there is
/// of player 0 at tick 550.
fn click(name: &str, keys: &str, units: &str, rule: &str, shots: Option<&str>) -> (String, String) {
    click_from(name, (200, 900), keys, units, rule, shots)
}

/// As `click`, with the builder spawned at `at`.
fn click_from(name: &str, at: (i32, i32), keys: &str, units: &str, rule: &str, shots: Option<&str>) -> (String, String) {
    let orders = format!(
        r#"
  if t >= 10 and not ready then
    ready = true
    UI.select(units("REDHAND"))
    UI.camera({x}, {z} - Map.height({x}, {z}) // 2)
  end
  if t >= 20 and not placing then placing = true UI.mode(14, kind("REDPIT")) end
  if t >= 50 and not told then told = true Client.log("valid " .. tostring(UI.state().siteValid)) end
"#,
        x = SITE.0,
        z = SITE.1
    );
    let script = format!("at_end(tell)\n{rule}");
    let scenario = format!("{PEOPLE}spawn 5 0 REDHAND {} {}\n{units}", at.0, at.1);
    let out = Dir::new(name).input(&scenario, &orders, if rule.is_empty() { &[] } else { &["AllowSiteClearing"] }, &script, (keys, CLICK, shots));
    let valid = out.split_once("Orders: valid ").map_or("", |v| v.1.split_whitespace().next().unwrap_or(""));
    (valid.to_string(), lines(&out).last().cloned().unwrap_or_default())
}

const CARTS: &str = "spawn 5 0 REDCART 318 912\nspawn 5 0 REDCART 354 912\n";
const BUILT: &str = "REDBOSS 1, REDCART 2, REDHAND 1, REDPIT 1";
const NOT_BUILT: &str = "REDBOSS 1, REDCART 2, REDHAND 1";

#[test]
fn a_click_takes_a_site_under_ones_own_units_with_the_option_of_a_mod() {
    let shots = std::env::var("SHOTS").ok();
    let dir = |name: &str| shots.as_ref().map(|s| format!("{s}/{name}"));
    let on = click("click-on", RULE, CARTS, "", dir("on").as_deref());
    assert_eq!(on, ("true".to_string(), BUILT.to_string()));
    let off = click("click-off", "", CARTS, "", dir("off").as_deref());
    assert_eq!(off, ("false".to_string(), NOT_BUILT.to_string()));
}

#[test]
fn a_handler_can_still_hold_the_units_on_a_site() {
    let held = click("click-held", RULE, CARTS, "Mod.on('AllowSiteClearing', function() return false end)", None);
    assert_eq!(held, ("true".to_string(), NOT_BUILT.to_string()));
}

#[test]
fn another_players_unit_refuses_the_site_as_ever() {
    let theirs = click("click-theirs", RULE, "spawn 5 0 REDHAND 336 960\nspawn 5 1 BLUCART 336 912\n", "", None);
    assert_eq!(theirs.0, "false", "{theirs:?}");
}

#[test]
fn a_builder_on_its_own_site_makes_room() {
    // the one builder that is told to build stands in the middle of the site itself
    let at_site = click_from("click-self", (336, 912), RULE, "", "", None);
    assert_eq!(at_site, ("true".to_string(), "REDBOSS 1, REDHAND 1, REDPIT 1".to_string()));
}
