-- Trees lean with the wind and sway in its gusts, which come to each tree a little later than to the one upwind of it.
--   Look.features(cxs, czs, {bendX = {...}, bendY = {...}})   how the next picture shows features: here, how far their tops are moved
-- Their shadows follow by themselves. The stronger the wind of the map is, the further and the faster they go.

if not Look then
  Client.log("this btm has no Look: the trees stand still")
  return
end

local STRENGTH = Client.setting(1) / 100

-- How far off the view's edge a tree is still looked after: a tall one shows above the edge that its foot is under.
local MARGIN = 128

-- By type of feature: how far its top goes in a full wind, in pixels. 0 for what doesn't grow: rocks, wrecks and vents.
local reaches = {}

local function reach(type)
  local r = reaches[type]
  if not r then
    local d = FeatureDefs[type]
    local grows = d and d.energy > 0 and d.metal == 0 and not d.geothermal
    r = grows and math.min(d.height, 80) * 0.2 * STRENGTH or 0
    reaches[type] = r
  end
  return r
end

-- The wind as the trees feel it, which follows the map's over a few seconds; how far it has carried the gusts, in pixels; and how far each
-- tree's own sway has come. All go with the match's ticks, so the trees stand still in a pause, and all are added up: the gusts turn with
-- the wind, and no change of it makes a tree jump.
local windX, windZ, goneX, goneZ, sway, last = 0, 0, 0, 0, 0, Client.tick()

local function blow()
  local _, strength, x, z = View.wind()
  local length = math.sqrt(x * x + z * z)
  -- a breeze moves a tree already, and a storm not ten times as far
  local force = length > 0 and math.sqrt(strength) / length or 0
  local tick = Client.tick()
  for _ = last + 1, math.min(tick, last + 300) do
    windX, windZ = windX + (x * force - windX) * 0.02, windZ + (z * force - windZ) * 0.02
    goneX, goneZ = goneX + windX * 6, goneZ + windZ * 6
    sway = sway + 0.05 + 0.2 * strength
  end
  last = tick
end

Client.on("frame", function()
  blow()
  local ui = UI.state()
  local force = math.sqrt(windX * windX + windZ * windZ)
  -- the software renderer draws no looks
  if ui.covered or force < 0.01 or Look.state() == "unavailable" then return end

  local left, right = ui.scrollX - MARGIN, ui.scrollX + ui.viewW + MARGIN
  -- a place is drawn up to 128 pixels above where it is on the map
  local top, bottom = ui.scrollZ - MARGIN, ui.scrollZ + ui.viewH + 2 * MARGIN
  local f = View.features({"type", "cx", "cz", "x", "z"})
  local cxs, czs, bendX, bendY, n = {}, {}, {}, {}, 0
  for i = 1, f.n do
    local x, z = f.x[i], f.z[i]
    if x > left and x < right and z > top and z < bottom then
      local r = reach(f.type[i])
      if r > 0 then
        -- the gusts that go over the map with the wind, and a smaller sway of the tree's own
        local gust = math.sin((x - goneX) / 90) + math.sin((z - goneZ) / 110)
        local by = r * (0.45 + 0.2 * gust + 0.2 * math.sin(sway + x * 0.7 + z * 0.3))
        n = n + 1
        cxs[n], czs[n], bendX[n], bendY[n] = f.cx[i], f.cz[i], by * windX, by * windZ * 0.5
      end
    end
  end
  Look.features(cxs, czs, {bendX = bendX, bendY = bendY})
end)
