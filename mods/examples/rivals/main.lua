-- Two small AIs for computer players in one script. Settler builds for longer and attacks with an army, Raider sends each tank at once.
-- btm calls the function below once a tick for each computer player that the match gives to one of them. The game plays the others.

local MOVE, BUILD = 26, 25 -- the numbers of Move_Ground and MobileBuild in the order type table (specs/orders.md)

-- By the place in the manifest's `computers`, from 0: what the builders build, over and over, and how many units attack together.
local PLANS = {
  [0] = {builds = {"energy", "metal", "energy", "factory", "tower", "tower"}, army = 6},
  [1] = {builds = {"energy", "metal", "factory"}, army = 1},
}

-- What a building is for, or nil for one that these AIs don't build.
local function purpose(type)
  local mobile, builder, weapon, energy, uses, metal, depth =
    Read.unitType(type, "mobile", "builder", "weapon1", "energyMake", "energyUse", "extractsMetal", "minWaterDepth")
  if mobile or depth > 0 then return nil end
  if builder then return "factory" end
  if metal > 0 then return "metal" end
  if weapon then return "tower" end
  if energy > 0 or uses < 0 then return "energy" end
end

-- The type that a builder can build for a purpose with the least metal.
local function cheapest(builder, wanted)
  local best, least
  for _, type in ipairs(Read.unitType(Unit.type(builder), "builds")) do
    local metal = Read.unitType(type, "metal")
    if purpose(type) == wanted and (not least or metal < least) then best, least = type, metal end
  end
  return best
end

-- Whether nothing stands on the cells of a building at a place, or right beside them, and the ground is flat and dry.
local function free(cx, cz, width, depth, slope)
  local sea = Game.sea()
  for z = cz - 1, cz + depth do
    for x = cx - 1, cx + width do
      local unit, feature, low, high = Read.cell(x, z, "unit", "feature", "low", "high")
      if unit or feature or low < sea or high - low > slope then return false end
    end
  end
  return true
end

-- The middle of the best site near a builder: for a metal extractor the one with the most metal, else the first.
local function site(builder, type)
  local x, z = Read.unit(builder, "cellX", "cellZ")
  local width, depth, slope, extracts = Read.unitType(type, "footprintX", "footprintZ", "maxSlope", "extractsMetal")
  local cellsX, cellsZ = Read.game("cellsX", "cellsZ")
  local bestX, bestZ, most
  for ring = 4, 16, 4 do
    for cz = z - ring, z + ring, 4 do
      for cx = x - ring, x + ring, 4 do
        local edge = math.max(math.abs(cx - x), math.abs(cz - z)) == ring
        local inside = cx > 1 and cz > 1 and cx + width < cellsX - 1 and cz + depth < cellsZ - 1
        if edge and inside and free(cx, cz, width, depth, slope) then
          local metal = Read.cell(cx + width // 2, cz + depth // 2, "metal")
          if not most or metal > most then bestX, bestZ, most = cx, cz, metal end
          if extracts == 0 then return 16 * cx + 8 * width, 16 * cz + 8 * depth end
        end
      end
    end
  end
  if most then return 16 * bestX + 8 * width, 16 * bestZ + 8 * depth end
end

local function idle(unit)
  local order = Read.order(unit, 1, "name")
  return not order or order == "" or order == "Standby"
end

local steps = {} -- by player: how far its builders are in the plan
local made = {}  -- by factory: how many units it was told to build

local function build(player, builder, plan)
  local step = steps[player] or 0
  steps[player] = step + 1
  local type = cheapest(builder, plan.builds[step % #plan.builds + 1])
  if not type then return end
  local x, z = site(builder, type)
  if x then Mod.change("ORDERS_COMMAND", {unit = builder, type = BUILD, queue = false, pos = {x, Unit.height(builder), z}, params = {type, 1}}) end
end

-- Every fourth unit of a factory is a builder, the first one too.
local function produce(factory)
  local n = made[factory] or 0
  made[factory] = n + 1
  local builders, fighters = {}, {}
  for _, type in ipairs(Read.unitType(Unit.type(factory), "builds")) do
    local flying, builder, weapon = Read.unitType(type, "flying", "builder", "weapon1")
    if not flying and builder then builders[#builders + 1] = type elseif not flying and weapon then fighters[#fighters + 1] = type end
  end
  local list = (n % 4 == 0 and #builders > 0 or #fighters == 0) and builders or fighters
  if #list > 0 then Mod.change("ORDERS_QUEUE_BUILD", {unit = factory, count = 1, name = Unit.typeName(list[n % #list + 1])}) end
end

-- The enemy's unit that is nearest to a unit.
local function nearest(player, unit)
  local allied = Read.player(player, "allied")
  local x, z = Read.unit(unit, "x", "z")
  local units, owners, xs, zs = Read.units({"owner", "x", "z"})
  local target, least
  for i, other in ipairs(units) do
    local far = (xs[i] - x) ^ 2 + (zs[i] - z) ^ 2
    if owners[i] ~= player and not allied[owners[i]] and (not least or far < least) then target, least = other, far end
  end
  return target
end

Mod.on("ComputerTurn", function(player, index)
  -- once a second is enough, and not every player in the same tick
  if Game.tick() % 30 ~= player then return end
  local plan, army = PLANS[index], {}
  for _, unit in ipairs(Unit.all(player)) do
    if Unit.finished(unit) and idle(unit) then
      local mobile, builder, weapon, flying = Read.unitType(Unit.type(unit), "mobile", "builder", "weapon1", "flying")
      if builder and mobile and not flying then
        build(player, unit, plan)
      elseif builder and not mobile then
        produce(unit)
      elseif mobile and weapon and not flying then
        army[#army + 1] = unit
      end
    end
  end
  if #army < plan.army then return end
  local target = nearest(player, army[1])
  if not target then return end
  local x, y, z = Unit.position(target)
  for _, unit in ipairs(army) do
    Mod.change("ORDERS_COMMAND", {unit = unit, type = MOVE, queue = false, pos = {x, y, z}})
  end
end)
