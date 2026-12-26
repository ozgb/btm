-- What the two shaders draw: the prints that units leave on the ground, and the explosions that throw sparks.

-- Prints. One is a foot, or a piece of one of a vehicle's two tracks, which goes on from the last piece. It never changes, so it is packed
-- once, as the three values that prints.wgsl reads of it. A new one goes in the place of the oldest.
local MOST = 8192
local PIECE = 12     -- how long a piece is, in world pixels; it is shorter in a sharp turn
local JUMP = 64      -- a unit that is this far from its last print was put there
local all, place = {}, 0
local last = {}      -- where the last print of each unit in sight ended, by the unit's id
local kinds = {}     -- what each type of unit leaves

-- One from the place `a` to `b`, each with the way that the unit looked there, on this side of its middle.
local function leave(a, b, side, wide, long, foot)
  place = place % MOST + 1
  all[place] = string.pack("<ffff ffff ffff", a.x + math.cos(a.look) * side, a.z - math.sin(a.look) * side,
    b.x + math.cos(b.look) * side, b.z - math.sin(b.look) * side, a.look, b.look, a.gone, wide, Client.tick() / 30, long, foot, 0)
end

-- Walkers have the category KBOT and vehicles TANK. The commanders have neither, and are small.
local function kind(type)
  if not kinds[type] then
    local def = UnitDefs[type]
    local words = def.categories
    local walks = words.KBOT or not words.TANK and def.footprintX <= 2
    kinds[type] = {walks = walks, none = not def.mobile or def.flying or def.canHover and not walks, half = def.modelWidth / 2}
  end
  return kinds[type]
end

local function prints(sea)
  local units, still = View.units({"id", "type", "x", "y", "z", "heading"}), {}
  for i = 1, units.n do
    local id, of, x, y, z = units.id[i], kind(units.type[i]), units.x[i], units.y[i], units.z[i]
    -- nothing on the water, and nothing of a unit that is carried
    if not of.none and y > sea and y < Map.height(x, z) + 8 then
      local now = {x = x, z = z, look = (units.heading[i] + 32768) * math.pi / 32768, gone = 0, side = 1}
      local from = last[id] or now
      local far = math.sqrt((x - from.x) ^ 2 + (z - from.z) ^ 2)
      still[id] = from
      if far > JUMP then
        still[id] = now
      elseif of.walks and far >= of.half then
        -- a foot, on the other side than the last
        local long = of.half * 0.4
        local ahead, across = math.sin(now.look) * long, math.cos(now.look) * long
        leave({x = x - ahead, z = z - across, look = now.look, gone = -long}, {x = x + ahead, z = z + across, look = now.look},
          from.side * long, of.half * 0.25, 2 * long, 1)
        now.side = -from.side
        still[id] = now
      elseif not of.walks and (far >= PIECE or math.cos(now.look - from.look) < 0.97) then
        leave(from, now, of.half * -0.72, of.half * 0.2, far, 0)
        leave(from, now, of.half * 0.72, of.half * 0.2, far, 0)
        now.gone = from.gone + far
        still[id] = now
      end
    end
  end
  last = still
  Shader.send("prints.wgsl", table.concat(all), #all)
end

-- Sparks. The shader finds where each one is by itself, so it only has to know when and where they flew off.
local EACH = 24      -- the same number is in sparks.wgsl
local LAST = 1.5     -- seconds
local blasts = {}    -- the time of each explosion, by its id, and the shader's value of it

local function sparks(now)
  local seen, shown, bytes = View.explosions({"id", "x", "y", "z", "splash"}), {}, {}
  for i = 1, seen.n do
    local id = seen.id[i]
    shown[id] = true
    if not blasts[id] and not seen.splash[i] then
      blasts[id] = {now, string.pack("<ffff", seen.x[i], seen.y[i], seen.z[i], now)}
    end
  end
  for id, blast in pairs(blasts) do
    if now - blast[1] <= LAST then
      bytes[#bytes + 1] = blast[2]
    elseif not shown[id] then
      blasts[id] = nil
    end
  end
  Shader.send("sparks.wgsl", table.concat(bytes), #bytes * EACH)
end

local _, _, sea = Map.size()
Client.on("frame", function()
  prints(sea)
  sparks(Client.tick() / 30)
end)
