-- Pads: a unit that stands on one of two pads is moved to the other, and its owner pays energy for it.

-- The settings of mod.json, by their place in its list. A pad's place is in hundredths of the map's width and height.
local PLACES = {{Mod.setting(1), Mod.setting(2)}, {Mod.setting(3), Mod.setting(4)}}
local PRICE, REST = Mod.setting(5), Mod.setting(6)

local SECOND = 30       -- ticks in a second at normal speed
local RADIUS = 48       -- how far from the middle of a pad a unit is still on it, as in draw.lua

-- The middle of pad 1 or 2.
local function middle(pad)
  local width, height = Game.size()
  return width * PLACES[pad][1] // 100, height * PLACES[pad][2] // 100
end

-- The pad that a unit stands on, or nil.
local function pad_under(unit)
  if Unit.flying(unit) then return end
  local x, _, z = Unit.position(unit)
  for pad = 1, 2 do
    local px, pz = middle(pad)
    if (x - px) ^ 2 + (z - pz) ^ 2 <= RADIUS ^ 2 then return pad end
  end
end

-- Moves the unit when its owner can pay. Gives whether it went.
local function travel(unit, pad)
  local owner, _, height = Unit.player(unit), Unit.position(unit)
  if (Player.energy(owner) or 0) < PRICE then return false end
  local x, z = middle(pad)
  Mod.change("ECONOMY_REQUEST", {player = owner, energy = PRICE})
  Mod.change("ORDERS_STOP", {unit = unit, all = true})
  Mod.change("UNITS_SET_POSITION", {unit = unit, pos = {x, height, z}, mode = 1}) -- mode 1: on the ground
  return true
end

-- Looks at the pads once a second. The store keeps when they are ready again, and which units were on them at the last look: true
-- for one that came by itself, false for one that stays until it leaves, because it was built there or has just been moved there.
Mod.on("GameFrame", function(tick)
  local last = Store.load() or {ready = 0, units = {}}
  local units, first, taken = {}, {}, {}
  for _, unit in ipairs(Unit.all()) do
    local pad = pad_under(unit)
    if pad then
      taken[pad] = true
      units[unit] = last.units[unit]
      if units[unit] == nil then
        units[unit] = Unit.finished(unit)
      elseif units[unit] and not first[pad] then
        first[pad] = unit
      end
    end
  end
  local ready = last.ready
  for pad = 1, 2 do
    local other = 3 - pad
    if first[pad] and not taken[other] and tick >= ready and travel(first[pad], other) then
      units[first[pad]] = false
      ready = tick + REST * SECOND
    end
  end
  Store.save({ready = ready, units = units})
end, {subjects = {0}})
