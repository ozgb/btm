-- Payday: every few seconds each player is paid metal, and more for the units of others they destroyed since the last payday.

-- The settings of mod.json, by their place in its list.
local PAY, BONUS, SECONDS = Mod.setting(1), Mod.setting(2), Mod.setting(3)

local TICKS = 30        -- ticks in a second at normal speed
local DAMAGE = 1        -- the kill type of a unit that was shot or blown up

-- The units each player destroyed are kept in the mod's store.
local function load() return Store.load() or {} end

Mod.on("UnitDestroyed", function(unit, unitType, owner, attacker, killType)
  if killType ~= DAMAGE or attacker < 0 then return end
  local by = Unit.player(attacker)
  if not by or by == owner then return end
  local kills = load()
  kills[by] = (kills[by] or 0) + 1
  Store.save(kills)
end)

-- The filter asks for a call once a second and not every tick.
Mod.on("GameFrame", function(tick)
  if tick == 0 or tick % (SECONDS * TICKS) ~= 0 then return end
  local kills = load()
  for player = 0, 9 do
    if Player.metal(player) then
      Mod.change("ECONOMY_INCOME", {player = player, metal = PAY + BONUS * (kills[player] or 0)})
    end
  end
  Store.save({})
end, {subjects = {0}})
