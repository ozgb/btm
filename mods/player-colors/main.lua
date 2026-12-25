-- Red, green and blue, by the choices of mod.json after "game".
local COLORS = {
  {212, 255, 30}, {255, 128, 0}, {255, 105, 180}, {0, 200, 180}, {170, 255, 0}, {220, 0, 200}, {0, 220, 255},
  {139, 69, 19}, {128, 128, 0}, {200, 170, 255}, {255, 190, 150}, {150, 0, 40}, {0, 90, 70},
}
-- The players' settings come first, by slot, then the custom colour's.
local PLAYERS = 10
local CUSTOM = {Client.setting(PLAYERS + 1), Client.setting(PLAYERS + 2), Client.setting(PLAYERS + 3)}

for player = 0, PLAYERS - 1 do
  local choice = Client.setting(player + 1)
  -- The game's own colour is the first choice, and the custom one the last.
  if choice > 0 then
    Draw.playerColor(player, table.unpack(COLORS[choice] or CUSTOM))
  end
end
