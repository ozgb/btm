-- A move order ends when its unit has stood still close to the goal for a while.
--
-- A move's goal is one cell, and a unit that has stopped gives way to nobody. When friends stand on the goal or all round it,
-- the game's order never ends: the unit looks for a way to the cell again every second or two, for the rest of the match.
-- This mod ends such an order (ORDERS_CANCEL), and nothing else: an order with another one queued behind it is left to the
-- game, which goes on to the next by itself, and so are orders of every other kind.

local MOVE = 26 -- Move_Ground (specs/orders.md); aircraft move with another kind, and are left alone
local EVERY = 10 -- ticks between two looks at the units
local REACH = Mod.setting(1) * 16 -- in world pixels, 16 to a cell
local PATIENCE = Mod.setting(2) -- in ticks
local STILL = 2 -- world pixels

-- By unit number: the place, the order's goal, the tick the order was given and the tick of the look, all as this stand began.
local stands = {}

Mod.on("GameFrame", function(tick)
  local units, xs, zs = Read.units({"x", "z"})
  local seen = {}
  for i, unit in ipairs(units) do
    local kind, gx, gz, given = Read.order(unit, 1, "kind", "x", "z", "created")
    local x, z = xs[i], zs[i]
    if kind == MOVE and (x - gx) ^ 2 + (z - gz) ^ 2 <= REACH * REACH then
      local s = stands[unit]
      -- an order given again, to the same place too, starts a stand of its own
      if not s or s.given ~= given or s.gx ~= gx or s.gz ~= gz or math.abs(x - s.x) > STILL or math.abs(z - s.z) > STILL then
        s = {x = x, z = z, gx = gx, gz = gz, given = given, since = tick}
      end
      local next = Read.order(unit, 2, "kind")
      if tick - s.since >= PATIENCE and not next then
        -- nil: the mod has asked for all the changes that a tick takes, so this one is for the next look
        if not Mod.change("ORDERS_CANCEL", {unit = unit, type = MOVE}) then
          seen[unit] = s
        end
      else
        seen[unit] = s
      end
    end
  end
  stands = seen
end, {subjects = {0, EVERY, 2 * EVERY}})
