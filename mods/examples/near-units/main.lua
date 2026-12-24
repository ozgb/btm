-- Near units: once a second each player is paid a metal for each of its units that is near one of its commanders.

local RADIUS = 300      -- world pixels
local INCOME = 4        -- the change ECONOMY_INCOME, which manifest.json lists in "sends"
local METAL = 2         -- its "resources": 1 energy, 2 metal, 3 both

-- The units whose middle is within *radius* pixels of a place, found with the game's own unit grid. A square of the grid
-- is 8 by 8 cells, 128 pixels wide, and links the units in it one to the next, so only the squares that the circle touches
-- are walked, however many units the match has. Units that a transport carries are in no square.
-- It is a global, so that another script of the mod can call it too.
function unitsNear(x, z, radius)
  local found, cellsX, cellsZ = {}, Read.game("cellsX", "cellsZ")
  local west, east = math.max((x - radius) // 128, 0), math.min((x + radius) // 128, (cellsX - 1) // 8)
  local north, south = math.max((z - radius) // 128, 0), math.min((z + radius) // 128, (cellsZ - 1) // 8)
  for row = north, south do
    for column = west, east do
      local unit = Read.cell(8 * column, 8 * row, "firstUnit")
      while unit do
        local unitX, unitZ, nextUnit = Read.unit(unit, "x", "z", "nextUnit")
        local dx, dz = unitX - x, unitZ - z
        if dx * dx + dz * dz <= radius * radius then found[#found + 1] = unit end
        unit = nextUnit
      end
    end
  end
  return found
end

Mod.on("GameFrame", function()
  local units, types, owners, xs, zs = Read.units({"type", "owner", "x", "z"})
  local near = {}
  for i = 1, #units do
    if Read.unitType(types[i], "commander") then
      for _, unit in ipairs(unitsNear(xs[i], zs[i], RADIUS)) do
        local owner, building = Read.unit(unit, "owner", "building")
        if owner == owners[i] and unit ~= units[i] and not building then near[owner] = (near[owner] or 0) + 1 end
      end
    end
  end
  for player = 0, 9 do
    if near[player] then
      -- kind, player, unit (0: the pay is the player's own), resources, energy, metal
      Mod.send(string.pack("<I4I4I4I4ff", INCOME, player, 0, METAL, 0, near[player]))
    end
  end
end, {subjects = {0}})
