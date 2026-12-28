-- Pads, on the players' screens: a circle at each pad.

-- The settings of mod.json, by their place in its list, as in main.lua.
local PLACES = {{Client.setting(1), Client.setting(2)}, {Client.setting(3), Client.setting(4)}}
local RADIUS = 48
local COLOR = 255       -- white, by its number in the game's palette

Client.on("drawworld", function()
  local width, height = Map.size() -- in cells of 16 pixels
  for _, place in ipairs(PLACES) do
    local x, z = 16 * width * place[1] // 100, 16 * height * place[2] // 100
    local sx, sy = UI.toScreen(x, Map.height(x, z), z)
    Draw.circle(sx, sy, RADIUS, COLOR)
  end
end)
