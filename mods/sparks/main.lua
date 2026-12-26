-- What the two shaders draw: the prints that units leave on the ground, and the explosions that throw sparks.

-- Prints. A column each, as Shader.rows takes them. A new one goes in the place of the oldest.
local APART = 10     -- world pixels from one print of a unit to its next
local MOST = 4096
local x, y, z, made, alongX, alongZ, wide = {}, {}, {}, {}, {}, {}, {}
local place = 0
local last = {}      -- the last print of each unit in sight, by the unit's id

local function prints(now, sea)
  local units, still = View.units({"id", "type", "x", "y", "z", "flying"}), {}
  for i = 1, units.n do
    local id, ux, uz = units.id[i], units.x[i], units.z[i]
    local from = last[id]
    if units.flying[i] or units.y[i] <= sea then
      from = nil
    elseif not from then
      from = {ux, uz}
    else
      local dx, dz = ux - from[1], uz - from[2]
      local far = math.sqrt(dx * dx + dz * dz)
      if far >= APART then
        place = place % MOST + 1
        x[place], y[place], z[place], made[place] = ux, units.y[i], uz, now
        alongX[place], alongZ[place], wide[place] = dx / far, dz / far, UnitDefs[units.type[i]].footprintX * 6
        from = {ux, uz}
      end
    end
    still[id] = from
  end
  last = still
  Shader.rows("prints.wgsl", #x, x, y, z, made, alongX, alongZ, wide)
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
  local now = Client.tick() / 30
  prints(now, sea)
  sparks(now)
end)
