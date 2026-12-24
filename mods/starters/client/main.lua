-- Ranges: circles for the weapon ranges of the selected units. A key shows and hides them.

-- The settings of mod.json, by their place in its list. A choice gives its place among the choices, from 0, and a bool 1 or 0.
local KEY = ({[0] = "Q", "J", "Y"})[Client.setting(1)]:byte()
local shown = Client.setting(2) ~= 0
local COLOR = Client.setting(3)

Client.on("input", function(e)
  if e.type ~= "keydown" or e.key ~= KEY or e.ctrl or e.alt then return end
  if not e.repeated then shown = not shown end
  return true -- the game and the mods after this one don't get the key
end)

Client.on("drawworld", function()
  if not shown then return end
  local selected = {}
  for _, id in ipairs(UI.selection()) do selected[id] = true end
  local units = View.units({"id", "type", "x", "y", "z"})
  for i = 1, units.n do
    if selected[units.id[i]] then
      local x, y = UI.toScreen(units.x[i], units.y[i], units.z[i])
      for _, weapon in ipairs(UnitDefs[units.type[i]].weapons) do
        Draw.circle(x, y, WeaponDefs[weapon].range, COLOR)
      end
    end
  end
end)
