local METAL_RADIUS, WRECK_RADIUS, GEO_RADIUS = Client.setting(1), Client.setting(2), Client.setting(3)
local RECLAIM = 12
local MAX_SITES = 256

local snapped = {}

-- What the site of a type snaps to: its footprint and whether that is a vent, or false for nothing. An older btm has no
-- needsGeothermal, and the site of a plant on a vent then stays where it is.
local function snapping(type)
  local e = snapped[type]
  if e == nil then
    local d = UnitDefs[type]
    e = false
    if d and d.extractsMetal > 0 then
      if METAL_RADIUS > 0 then e = {w = d.footprintX, h = d.footprintZ, radius = METAL_RADIUS} end
    elseif d and d.needsGeothermal and GEO_RADIUS > 0 then
      e = {w = d.footprintX, h = d.footprintZ, radius = GEO_RADIUS, vent = true}
    end
    snapped[type] = e
  end
  return e
end

-- The sum over a footprint w cells wide, from the sums at the corners of its north edge (a) and its south edge (b).
local function under(sums, a, b, w)
  return sums[b + w] - sums[a + w] - sums[b] + sums[a]
end

-- The sites with metal up to one cell past the radius around (cx, cz), best first: the most metal, then the metal most in the
-- middle, then the nearest. Each is packed as metal, distance of the metal's middle from the site's, distance from (cx, cz),
-- north and west from the high bits down, so that a plain integer sort gives the order. By a site's place, metals has its metal
-- and rich how many of its cells have more than the ground, which is the poorest cell of the map that was looked at.
local function ranked(e, cx, cz)
  local r = e.radius + 1
  local w, h = e.w + 2 * r, e.h + 2 * r
  local bytes = Map.metal(cx - r, cz - r, w, h)
  local mapW, mapH = Map.size()
  local ground = 255
  for z = math.max(r - cz, 0), math.min(mapH - cz + r, h) - 1 do
    for x = math.max(r - cx, 0), math.min(mapW - cx + r, w) - 1 do
      ground = math.min(ground, bytes:byte(z * w + x + 1))
    end
  end

  -- the sums north-west of each corner: of the metal, of the metal times twice its cell's middle along each axis, of the rich cells
  local sums, sumsX, sumsZ, sumsRich, stride = {}, {}, {}, {}, w + 1
  for i = 1, stride do sums[i], sumsX[i], sumsZ[i], sumsRich[i] = 0, 0, 0, 0 end
  for z = 1, h do
    local row, rowX, rowRich, at = 0, 0, 0, z * stride + 1
    sums[at], sumsX[at], sumsZ[at], sumsRich[at] = 0, 0, 0, 0
    for x = 1, w do
      local m = bytes:byte((z - 1) * w + x)
      row, rowX, rowRich = row + m, rowX + m * (2 * x - 1), m > ground and rowRich + 1 or rowRich
      local i = at + x
      local north = i - stride
      sums[i], sumsX[i] = sums[north] + row, sumsX[north] + rowX
      sumsZ[i], sumsRich[i] = sumsZ[north] + row * (2 * z - 1), sumsRich[north] + rowRich
    end
  end

  local keys, metals, rich = {}, {}, {}
  for z = 0, 2 * r do
    for x = 0, 2 * r do
      local sx, sz = cx - r + x, cz - r + z
      if sx >= 0 and sz >= 0 and sx + e.w <= mapW and sz + e.h <= mapH then
        local a = z * stride + x + 1
        local b = a + e.h * stride
        local metal = under(sums, a, b, e.w)
        if metal > 0 then
          -- in sixteenths of half a cell
          local offX = 16 * math.abs(under(sumsX, a, b, e.w) - metal * (2 * x + e.w)) // metal
          local offZ = 16 * math.abs(under(sumsZ, a, b, e.w) - metal * (2 * z + e.h)) // metal
          local off = math.min(offX * offX + offZ * offZ, 0x3ffff)
          local dx, dz = x - r, z - r
          keys[#keys + 1] = -metal << 46 | off << 28 | (dx * dx + dz * dz) << 16 | z << 8 | x
          metals[z << 8 | x], rich[z << 8 | x] = metal, under(sumsRich, a, b, e.w)
        end
      end
    end
  end
  table.sort(keys)

  local sites = {metals = metals, rich = rich}
  for i, k in ipairs(keys) do
    sites[2 * i - 1], sites[2 * i] = cx - r + (k & 255), cz - r + (k >> 8 & 255)
  end
  return sites
end

-- The sites around (cx, cz), the one with its middle nearest a vent's first: packed as that distance, the distance from
-- the pointer's site, north and west. Empty when no vent is near enough to be under a building there.
local function vented(e, cx, cz)
  local r = e.radius
  local f, middles = View.features({"type", "cx", "cz"}), {}
  for i = 1, f.n do
    local d = FeatureDefs[f.type[i]]
    if d and d.geothermal then
      -- the site that has its middle on the vent's
      local x, z = f.cx[i] + (d.footprintX - e.w) // 2, f.cz[i] + (d.footprintZ - e.h) // 2
      if math.abs(x - cx) <= r + e.w and math.abs(z - cz) <= r + e.h then middles[#middles + 1] = {x, z} end
    end
  end
  if #middles == 0 then return {} end

  local mapW, mapH = Map.size()
  local keys = {}
  for z = 0, 2 * r do
    for x = 0, 2 * r do
      local sx, sz = cx - r + x, cz - r + z
      if sx >= 0 and sz >= 0 and sx + e.w <= mapW and sz + e.h <= mapH then
        local near
        for _, m in ipairs(middles) do
          local d = (sx - m[1]) * (sx - m[1]) + (sz - m[2]) * (sz - m[2])
          if not near or d < near then near = d end
        end
        local dx, dz = x - r, z - r
        keys[#keys + 1] = near << 32 | (dx * dx + dz * dz) << 16 | z << 8 | x
      end
    end
  end
  table.sort(keys)

  local sites = {}
  for i, k in ipairs(keys) do
    sites[2 * i - 1], sites[2 * i] = cx - r + (k & 255), cz - r + (k >> 8 & 255)
  end
  return sites
end

local function firstValid(type, sites)
  for from = 1, #sites, 2 * MAX_SITES do
    local batch = table.move(sites, from, math.min(from + 2 * MAX_SITES - 1, #sites), 1, {})
    local valid = Site.test(type, batch)
    for i = 1, #batch // 2 do
      if valid[i] then return batch[2 * i - 1], batch[2 * i] end
    end
  end
end

-- The first valid site within the radius that is not on the edge of a deposit that the radius ends in: a valid site beside such a
-- one has more metal and more rich cells. The pointer's own site is taken as it is, and with an edge passed over nothing is taken but a deposit,
-- so that the building never moves to a worse place.
local function firstWhole(type, e, cx, cz, sites)
  local r, metals, rich = e.radius + 1, sites.metals, sites.rich
  local valid = {}
  for from = 1, #sites, 2 * MAX_SITES do
    local batch = table.move(sites, from, math.min(from + 2 * MAX_SITES - 1, #sites), 1, {})
    for i, ok in ipairs(Site.test(type, batch)) do
      valid[batch[2 * i] - cz + r << 8 | batch[2 * i - 1] - cx + r] = ok
    end
  end

  local passed = false
  for i = 1, #sites, 2 do
    local x, z = sites[i] - cx, sites[i + 1] - cz
    local at = z + r << 8 | x + r
    if valid[at] and math.abs(x) < r and math.abs(z) < r then
      if x == 0 and z == 0 then return cx, cz end
      local edge = false
      for dz = -256, 256, 256 do
        for beside = at + dz - 1, at + dz + 1 do
          edge = edge or valid[beside] and rich[beside] > rich[at] and metals[beside] > metals[at]
        end
      end
      if not edge then
        if passed and rich[at] == 0 then return end
        return sites[i], sites[i + 1]
      end
      passed = true
    end
  end
end

local site = {}

if METAL_RADIUS > 0 or GEO_RADIUS > 0 then
  Client.on("site", function(t)
    if t.alt or t.covered then return end
    local e = snapping(t.type)
    if not e then return end
    local tick = Client.tick()
    -- metal is where it was, but a vent can be explored while the pointer rests
    if site.type ~= t.type or site.cx ~= t.cx or site.cz ~= t.cz or e.vent and site.tick ~= tick then
      site = {type = t.type, cx = t.cx, cz = t.cz, sites = (e.vent and vented or ranked)(e, t.cx, t.cz)}
    end
    if site.tick ~= tick then
      if e.vent then
        site.x, site.z = firstValid(t.type, site.sites)
      else
        site.x, site.z = firstWhole(t.type, e, t.cx, t.cz, site.sites)
      end
      site.tick = tick
    end
    if site.x and (site.x ~= t.cx or site.z ~= t.cz) then return site.x, site.z end
  end)
end

local reclaimable = {}
local wrecks = {}

local function wreckSize(type)
  local s = reclaimable[type]
  if s == nil then
    local d = FeatureDefs[type]
    s = d and d.reclaimable and {w = d.footprintX, h = d.footprintZ} or false
    reclaimable[type] = s
  end
  return s
end

-- Places are compared as they are seen, at z - y / 2: a wreck under water is drawn well away from the point of the surface
-- that the pointer is over.
local function nearestWreck(x, y, z)
  local tick = Client.tick()
  if wrecks.tick ~= tick then
    wrecks = {tick = tick}
    local f = View.features({"type", "cx", "cz", "y"})
    for i = 1, f.n do
      local s = wreckSize(f.type[i])
      if s then wrecks[#wrecks + 1] = {cx = f.cx[i], cz = f.cz[i], w = s.w, h = s.h, top = 16 * f.cz[i] - f.y[i] // 2} end
    end
  end

  local limit, sz = 16 * WRECK_RADIUS, z - y // 2
  local best, bestD
  for i = 1, #wrecks do
    local f = wrecks[i]
    local dx = math.max(16 * f.cx - x, 0, x - 16 * (f.cx + f.w) + 1)
    local dz = math.max(f.top - sz, 0, sz - f.top - 16 * f.h + 1)
    if dx <= limit and dz <= limit then
      local d = dx * dx + dz * dz
      if not best or d < bestD or d == bestD and (f.cz < best.cz or f.cz == best.cz and f.cx < best.cx) then
        best, bestD = f, d
      end
    end
  end
  return best
end

if WRECK_RADIUS > 0 then
  Client.on("point", function(t)
    if t.mode ~= RECLAIM or t.alt or t.covered or t.hover or t.hoverFeature then return end
    local f = nearestWreck(t.x, t.y, t.z)
    if f then return 8 * (2 * f.cx + f.w), 8 * (2 * f.cz + f.h) end
  end)
end
