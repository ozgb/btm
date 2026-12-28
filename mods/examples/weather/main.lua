-- A clock and weather report in a corner of the screen: the match's time, the wind and the tides.
--   View.wind()      speed, strength (0 to 1), and the x and z that smoke drifts by
--   Map.windRange()  the map's least and greatest wind, in the speed's units
--   Map.tidal()      the map's tidal strength
-- A wind generator makes strength times its windgenerator in energy, and a tidal generator Map.tidal() times its tidalgenerator.

-- As the choices of mod.json.
local CORNER = Client.setting(1)
local RIGHT, BOTTOM = CORNER % 2 == 1, CORNER >= 2
local WIDTH, HEIGHT = 250, 26
local WHITE, BLACK = 255, 0

local COMPASS = {"N", "NE", "E", "SE", "S", "SW", "W", "NW"}

local function compass(x, z)
  if x == 0 and z == 0 then return "-" end
  -- clockwise from the top of the map, where z is 0
  local turn = math.atan(x, -z) / (2 * math.pi)
  return COMPASS[math.floor(turn * 8 + 0.5) % 8 + 1]
end

local function clock(tick)
  local s = tick // 30
  return string.format("%d:%02d:%02d", s // 3600, s // 60 % 60, s % 60)
end

if not View.wind then
  Client.log("this btm has no View.wind")
  return
end

local least, greatest = Map.windRange()
local tidal = Map.tidal()

Client.on("drawscreen", function()
  local s = UI.state()
  local speed, strength, x, z = View.wind()
  -- the battle view starts 128 pixels in and 32 down, and ends 32 above the bottom
  local left = RIGHT and s.screenW - WIDTH - 4 or 132
  local top = BOTTOM and s.screenH - 32 - HEIGHT - 4 or 36
  Draw.fill(left, top, left + WIDTH, top + HEIGHT, BLACK)
  Draw.text(left + 4, top + 3, string.format("%s   Tidal %g", clock(Client.tick()), tidal), WHITE)
  Draw.text(left + 4, top + 14, string.format("Wind %d to %s, %d%% (%d-%d)", speed, compass(x, z),
    math.floor(strength * 100 + 0.5), least, greatest), WHITE)
end)
