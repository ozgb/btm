#include "lua.h"
#include "lauxlib.h"
#include "lualib.h"
#include <string.h>
#define NC 4096
static lua_State *Ls;
static int flying[NC];
static unsigned char ans[NC];
static char detbuf[2048];

static int l_flying(lua_State *L) { lua_Integer i = lua_tointeger(L, 1); lua_pushboolean(L, flying[i - 1]); return 1; }
static int l_answer(lua_State *L) { ans[lua_tointeger(L, 1) - 1] = (unsigned char)lua_toboolean(L, 2); return 0; }

static const char *script =
"WeaponDefs = {}\n"
"for w = 0, 15 do WeaponDefs[w] = {custom = {nottoair = (w % 2 == 0) and '1' or nil}} end\n"
"Flying = {}\n"
"for i = 1, 4096 do Flying[i] = ((i * 2654435761) % 7) < 3 end\n"
"Answers = {}\n"
"function FilterTargets(weapon, n)\n"
"  if WeaponDefs[weapon].custom.nottoair ~= '1' then return 0 end\n"
"  local c = 0\n"
"  for i = 1, n do if flying(i) then answer(i, false); c = c + 1 end end\n"
"  return c\n"
"end\n"
"function FilterTargetsT(weapon, n)\n"
"  if WeaponDefs[weapon].custom.nottoair ~= '1' then return 0 end\n"
"  local c, F, A = 0, Flying, Answers\n"
"  for i = 1, n do local f = F[i]; A[i] = not f; if f then c = c + 1 end end\n"
"  return c\n"
"end\n"
"function ErrBench(k) local c = 0 for i = 1, k do if not pcall(error, 'x') then c = c + 1 end end return c end\n"
"local function nop() end\n"
"function PcallOk(k) local c = 0 for i = 1, k do if pcall(nop) then c = c + 1 end end return c end\n"
"function Cpu(k)\n"
"  local s = 0\n"
"  for i = 1, k do s = (s + i * i) % 1000003 end\n"
"  local t = {}\n"
"  for i = 1, 2000 do t[i] = (i * 7919) % 2003 end\n"
"  table.sort(t, function(a, b) return a > b end)\n"
"  local parts = {}\n"
"  for i = 1, 200 do parts[#parts + 1] = tostring(i) .. ':' .. t[i] end\n"
"  local str = table.concat(parts, ',')\n"
"  local h = 0\n"
"  for i = 1, #str do h = (h * 31 + str:byte(i)) % 2147483647 end\n"
"  local keys = {}\n"
"  for i = 1, 50 do keys[{}] = i; keys['k' .. i] = i end\n"
"  return (s + h) % 2147483647\n"
"end\n"
"function Det()\n"
"  local o = {}\n"
"  for _, x in ipairs({0.1, 1/3, math.pi * 1e10, 2^53 + 1.0, -0.0, 1e300 * 1e10, 123456789.123}) do o[#o + 1] = string.format('%.17g', x) end\n"
"  o[#o + 1] = tostring(0.1); o[#o + 1] = tostring(tonumber('0x1p-1074'))\n"
"  o[#o + 1] = string.format('%.17g|%.17g|%.17g|%.17g', math.sin(1), math.exp(1.5), math.log(10), 1.1 ^ 7.3)\n"
"  local order = {}\n"
"  local t = {}\n"
"  for i = 1, 20 do t['key' .. i] = i end\n"
"  for k in pairs(t) do order[#order + 1] = k end\n"
"  o[#o + 1] = table.concat(order, ',')\n"
"  return table.concat(o, ' ')\n"
"end\n";

int spike_init(void) {
  Ls = luaL_newstate();
  if (!Ls) return -1;
  luaL_requiref(Ls, LUA_GNAME, luaopen_base, 1); lua_pop(Ls, 1);
  luaL_requiref(Ls, LUA_TABLIBNAME, luaopen_table, 1); lua_pop(Ls, 1);
  luaL_requiref(Ls, LUA_STRLIBNAME, luaopen_string, 1); lua_pop(Ls, 1);
  luaL_requiref(Ls, LUA_MATHLIBNAME, luaopen_math, 1); lua_pop(Ls, 1);
  luaL_requiref(Ls, LUA_COLIBNAME, luaopen_coroutine, 1); lua_pop(Ls, 1);
  lua_register(Ls, "flying", l_flying);
  lua_register(Ls, "answer", l_answer);
  for (int i = 0; i < NC; i++) flying[i] = (int)((((unsigned long long)(i + 1) * 2654435761ull) % 7) < 3);
  if (luaL_dostring(Ls, script) != LUA_OK) return -2;
  return 0;
}

static int call1(const char *fn, int nargs, lua_Integer a, lua_Integer b) {
  lua_getglobal(Ls, fn);
  lua_pushinteger(Ls, a);
  if (nargs > 1) lua_pushinteger(Ls, b);
  if (lua_pcall(Ls, nargs, 1, 0) != LUA_OK) { lua_pop(Ls, 1); return -1; }
  int r = (int)lua_tointeger(Ls, -1);
  lua_pop(Ls, 1);
  return r;
}

int spike_raise(int weapon, int n, int variant) { return call1(variant ? "FilterTargetsT" : "FilterTargets", 2, weapon, n); }
int spike_err(int k) { return call1("ErrBench", 1, k, 0); }
int spike_pcall(int k) { return call1("PcallOk", 1, k, 0); }
int spike_cpu(int k) { return call1("Cpu", 1, k, 0); }
const char *spike_det(void) {
  lua_getglobal(Ls, "Det");
  if (lua_pcall(Ls, 0, 1, 0) != LUA_OK) return "error";
  size_t len; const char *s = lua_tolstring(Ls, -1, &len);
  if (len >= sizeof detbuf) len = sizeof detbuf - 1;
  memcpy(detbuf, s, len); detbuf[len] = 0;
  lua_pop(Ls, 1);
  return detbuf;
}
static const char *tests =
"local out = {}\n"
"local function add(k, v) out[#out + 1] = k .. '=' .. tostring(v) end\n"
"local co = coroutine.wrap(function(a) local s = a for i = 1, 3 do s = s + coroutine.yield(s) end return s end)\n"
"add('co', table.concat({co(1), co(2), co(3), co(4)}, ','))\n"
"local gen = coroutine.wrap(function() for i = 1, 3 do pcall(function() coroutine.yield(i) end) end return 'done' end)\n"
"add('yield_in_pcall', table.concat({gen(), gen(), gen(), gen()}, ','))\n"
"add('nested', select(2, pcall(function() local ok, e = pcall(error, 'inner') return 'caught ' .. e .. ' ' .. tostring(select(2, pcall(error, {code = 7})).code) end)))\n"
"add('c_error', select(2, pcall(string.rep, 'x', -1, 'y')) == '' and 'empty' or 'other')\n"
"add('c_error2', (select(2, pcall(string.format, '%d', 'notanumber')):gsub('^.-:%d+: ', '')))\n"
"local function rec(n) return rec(n + 1) + 1 end\n"
"add('stack', (select(2, pcall(rec, 1)):match('stack overflow') or 'no'))\n"
"local function crec(n) return pcall(crec, n + 1) end\n"
"add('cstack', tostring(select(1, crec(1))))\n"
"add('xpcall', select(2, xpcall(function() error('boom', 0) end, function(m) return 'handled ' .. m end)))\n"
"add('close', (function() local log = {} do local x <close> = setmetatable({}, {__close = function() log[#log + 1] = 'closed' end}) pcall(error, 'e') end return log[1] end)())\n"
"local big = {} for i = 1, 100000 do big[i] = {i} end big = nil collectgarbage() collectgarbage()\n"
"add('gc', collectgarbage('count') < 2000)\n"
"return table.concat(out, ' ')\n";
const char *spike_test(void) {
  if (luaL_loadstring(Ls, tests) != LUA_OK || lua_pcall(Ls, 0, 1, 0) != LUA_OK) {
    const char *e = lua_tostring(Ls, -1); size_t n = strlen(e); if (n >= sizeof detbuf) n = sizeof detbuf - 1;
    memcpy(detbuf, e, n); detbuf[n] = 0; lua_pop(Ls, 1); return detbuf;
  }
  size_t len; const char *s = lua_tolstring(Ls, -1, &len);
  if (len >= sizeof detbuf) len = sizeof detbuf - 1;
  memcpy(detbuf, s, len); detbuf[len] = 0; lua_pop(Ls, 1);
  return detbuf;
}
int spike_mem(void) { return lua_gc(Ls, LUA_GCCOUNT, 0); }
