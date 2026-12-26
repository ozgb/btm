-- What of the client API is written in Lua. core runs this text once in each mod's state, before the mod's own, with a load's limit to
-- itself. Everything in it is local but the functions it puts in the API's tables, so a mod can't reach or replace what these use.
--
-- The module carries lists of whole numbers and of strings only (`list` in lua/client/client.c), and eight arguments. A function that
-- takes other numbers in lists, or a table with names, is written here and gives the host strings of packed numbers.
local error, pairs, pcall, type = error, pairs, pcall, type
local concat, unpack = table.concat, table.unpack
local gsub, pack, rep = string.gsub, string.pack, string.rep

-- The host's functions for this text alone. Where another function raises an error, these return its text.
local host = Prelude
Prelude = nil

-- Calls one of them. What it returns, or the text of an error, the module's about a list among them: for `error(text, 2)`, which names
-- the line of the mod that called.
local function ask(f, ...)
  local ok, result = pcall(f, ...)
  if ok then return result end
  return (gsub(result, "^btm/prelude%.lua:%d+: ", ""))
end

local MANY = 256
local FLOATS = "<" .. rep("f", MANY)

-- A column of `n` numbers as 32-bit floats, for the host's `Columns`: `value` is a list of at least `n` numbers, or one number for all of
-- them, which is packed once. Without such, nil and what is wrong with it. The numbers are packed many at a time, as each step here
-- counts towards the mod's instructions.
local function column(value, n)
  local kind = type(value)
  if kind == "number" then return pack("<f", value) end
  if kind ~= "table" then return nil, "is neither a list of numbers nor a number" end
  if #value < n then return nil, "has fewer than " .. n .. " numbers" end
  local parts = {}
  for first = 1, n, MANY do
    local left = n - first + 1
    local ok, bytes
    if left >= MANY then
      ok, bytes = pcall(pack, FLOATS, unpack(value, first, first + MANY - 1))
    else
      ok, bytes = pcall(pack, "<" .. rep("f", left), unpack(value, first, n))
    end
    if not ok then return nil, "is not a list of numbers" end
    parts[#parts + 1] = bytes
  end
  return concat(parts)
end

-- How units and features are drawn in the next frame. `zs` is nil for units.
local function look(xs, zs, fields)
  if type(xs) ~= "table" or (zs ~= nil and type(zs) ~= "table") then return "a list is missing" end
  if type(fields) ~= "table" then return "the fields are not a table" end
  local names, columns = {}, {}
  for name, value in pairs(fields) do
    if type(name) ~= "string" then return "a field has no name" end
    local bytes, why = column(value, #xs)
    if not bytes then return "the field " .. name .. " " .. why end
    names[#names + 1] = name
    columns[#columns + 1] = bytes
  end
  return ask(host.look, xs, zs, names, columns)
end

-- Raises what is wrong, if anything is, as an error of the line that called the function `name`.
local function told(name, why)
  if why then error(name .. ": " .. why, 3) end
end

function Look.unit(id, fields)
  told("Look.unit", type(id) ~= "number" and "a unit is a whole number" or look({id}, nil, fields))
end

function Look.feature(cx, cz, fields)
  local cell = type(cx) == "number" and type(cz) == "number"
  told("Look.feature", not cell and "a cell is two whole numbers" or look({cx}, {cz}, fields))
end

function Look.units(ids, columns)
  told("Look.units", look(ids, nil, columns))
end

function Look.features(cxs, czs, columns)
  told("Look.features", look(cxs, czs or false, columns))
end
