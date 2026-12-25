//! Match mods in a match between two copies of btm, on made game data. The two compare the hash of the match and of the mods' memory.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::Dir;

#[test]
fn two_machines_agree_on_what_the_mods_decide() {
    // allied from tick 20 on, which would end the match, and won by player 1 from tick 200 on
    let script = "each_tick(function(t) if t == 20 then for p = 0, 1 do Mod.send(string.pack('<I4I4I4I4I4', 65536, 0, p, 1 - p, 1)) end end end)
Mod.on('MatchResult', function(player, result) if Game.tick() < 200 then return 0 end return player == 1 and 1 or 2 end)
Mod.on('MatchEnded', function(player, result) error('say: ' .. player .. ' ' .. result .. ' at ' .. Game.tick(), 0) end)";
    let ends = Dir::new("pair-end").pair("", "", &["MatchResult", "MatchEnded"], script, [5000, 5000]);
    for (said, end) in &ends {
        assert_eq!(said, &["0 2 at 360", "1 1 at 360"], "{ends:?}");
        assert!(end.contains("over after tick 360; still in: slot 1;"), "{ends:?}");
    }

    // the guest leaves, and its unit is still there when the host's mod is told
    let script = "Mod.on('PlayerLeft', function(player) say('left', player, #Unit.all(player)) end) Mod.on('MatchResult', function() return 0 end)";
    let left = Dir::new("pair-left").pair("", "", &["MatchResult", "PlayerLeft"], script, [1500, 300]);
    assert_eq!(left[0].0, ["left 1 1"], "{left:?}");
    assert!(!left[0].1.contains("desync"), "{left:?}");
}

/// A mod that hears every hook, and keeps a number made of all that it was told in its memory: a hook that tells it something else on one
/// machine than on the other, such as that machine's own player, ends the match.
#[test]
fn every_hook_tells_two_machines_the_same() {
    let hooks: Vec<&str> = engine_core::mods::HOOKS.iter().map(|h| h.0).filter(|h| *h != "GameFrame").collect();
    let script = format!(
        r#"
local sums, counts = {{}}, {{}}
local function mix(sum, v)
  if type(v) == "table" then
    for _, x in ipairs(v) do sum = mix(sum, x) end
    return mix(sum, #v)
  end
  return (sum * 31 + (tonumber(v) or 0)) % 1000003
end
for _, hook in ipairs({{"{}"}}) do
  sums[hook], counts[hook] = 0, 0
  Mod.on(hook, function(...)
    counts[hook] = counts[hook] + 1
    for _, v in ipairs({{...}}) do sums[hook] = mix(sums[hook], v) end
  end)
end
each_tick(function(t)
  if t == 500 then Mod.send(string.pack("<I4I4I4", 193, 0, 1)) end
  if t == 550 then for hook, n in pairs(counts) do say(hook, n, sums[hook]) end end
end)
"#,
        hooks.join("\", \"")
    );
    // each player builds and fights, with units of its own side, on dry land
    let scenario = "spawn 5 0 REDPOST 1000 300\nspawn 5 0 REDCART 1000 360\nspawn 5 1 BLUHAND 1160 300\nspawn 5 1 BLUPOST 1200 360\nspawn 5 1 BLUCART 1240 300\n";
    let orders = r#"
  -- a frame may come after more than one tick
  if t < 40 or given then return end
  given = true
  local side = units("REDBOSS")[1] and "RED" or "BLU"
  local x = side == "RED" and 1160 or 1000
  Order.give(units(side .. "POST"), 3, x, 0, 300, nil, false)
  Order.give(units(side .. "CART"), 3, x, 0, 300, nil, false)
  Order.build(units(side .. "BOSS"), kind(side .. "PIT"), side == "RED" and 30 or 80, 60, false)
"#;
    let [(host, a), (guest, b)] = Dir::new("pair-all").pair(scenario, orders, &hooks, &script, [6000, 6000]);
    assert_eq!(host, guest);
    assert_eq!(a, b);
    assert!(a.contains("over after tick 660; still in: slot 0;"), "{a}");
    for hook in ["AllowCommand", "AllowBuild", "UnitFinished", "WeaponFired", "ProjectileHit", "DamageAmount", "WorkAmount", "MatchResult", "PlayerDefeated"] {
        assert!(host.iter().any(|l| l.starts_with(&format!("{hook} ")) && !l.ends_with(" 0")), "{hook}: {host:?}");
    }
}
