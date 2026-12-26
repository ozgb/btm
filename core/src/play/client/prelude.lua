-- What of the client API is written in Lua. core runs this text once in each mod's state, before the mod's own, with a load's limit to
-- itself. Everything in it is local but the functions it puts in the API's tables, so a mod can't reach or replace what these use.
--
-- The module carries lists of whole numbers and of strings only (`list` in lua/client/client.c), and eight arguments. A function that
-- takes other numbers in lists, or a table with names, is written here and gives the host strings of packed numbers.
local error, pcall, type = error, pcall, type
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
