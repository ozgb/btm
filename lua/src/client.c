/* The script API of the unsynced build (specs/lua.md, section 4.10): Mod and Draw, and the export Frame. This build
 * runs in a memory of its own, outside the match state, so it has no Unit, Store, UnitDefs or WeaponDefs. */
#include "btm.h"
#include "lauxlib.h"
#include <math.h>
#include <string.h>

#define DRAW_IMPORT(name) __attribute__((import_module("draw"), import_name(name)))
DRAW_IMPORT("Fill") int32_t draw_fill(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t colour);
DRAW_IMPORT("Pixel") int32_t draw_pixel(int32_t x, int32_t y, int32_t colour);
DRAW_IMPORT("Line") int32_t draw_line(int32_t ax, int32_t ay, int32_t bx, int32_t by, int32_t colour);
DRAW_IMPORT("Circle") int32_t draw_circle(int32_t x, int32_t y, int32_t r, int32_t colour);
DRAW_IMPORT("Nano") int32_t draw_nano(int32_t colour);
DRAW_IMPORT("Colour") int32_t draw_colour(int32_t r, int32_t g, int32_t b);

/* Far outside any screen, and small enough that the rasteriser's 32-bit products don't wrap. */
#define COORD_MAX 16384

/* A coordinate: a number, rounded down and held within COORD_MAX of 0. */
static int32_t coord(lua_State *L, int i) {
  if (lua_type(L, i) != LUA_TNUMBER) luaL_typeerror(L, i, "number");
  lua_Number v = floor(lua_tonumber(L, i));
  if (v != v) luaL_argerror(L, i, "not a number");
  return v < -COORD_MAX ? -COORD_MAX : v > COORD_MAX ? COORD_MAX : (int32_t)v;
}

static int32_t byte_arg(lua_State *L, int i, const char *what) {
  lua_Integer v = arg_integer(L, i, what);
  if (v < 0 || v > 255) luaL_argerror(L, i, what);
  return (int32_t)v;
}

static int32_t colour(lua_State *L, int i) { return byte_arg(L, i, "a colour from 0 to 255 expected"); }

static void in_frame(lua_State *L) {
  if (book_of(L)->phase != PHASE_HANDLER) luaL_error(L, "Draw: only in a DrawWorld function");
}

static int drawn(lua_State *L, int32_t ok) {
  if (!ok) return luaL_error(L, "Draw: too many items in one frame");
  return 0;
}

static int fill(lua_State *L) {
  in_frame(L);
  return drawn(L, draw_fill(coord(L, 1), coord(L, 2), coord(L, 3), coord(L, 4), colour(L, 5)));
}

static int pixel(lua_State *L) {
  in_frame(L);
  return drawn(L, draw_pixel(coord(L, 1), coord(L, 2), colour(L, 3)));
}

static int line(lua_State *L) {
  in_frame(L);
  return drawn(L, draw_line(coord(L, 1), coord(L, 2), coord(L, 3), coord(L, 4), colour(L, 5)));
}

static int circle(lua_State *L) {
  in_frame(L);
  int32_t r = coord(L, 3);
  if (r < 0) luaL_argerror(L, 3, "a radius of 0 or more expected");
  return drawn(L, draw_circle(coord(L, 1), coord(L, 2), r, colour(L, 4)));
}

static int nearest(lua_State *L) {
  static const char what[] = "an integer from 0 to 255 expected";
  in_frame(L);
  lua_pushinteger(L, draw_colour(byte_arg(L, 1, what), byte_arg(L, 2, what), byte_arg(L, 3, what)));
  return 1;
}

/* Draw.nano(c1, c2, ...): the colours of this frame's nano particles, in turn. */
static int nano(lua_State *L) {
  in_frame(L);
  int n = lua_gettop(L);
  for (int i = 1; i <= n; i++) colour(L, i);
  for (int i = 1; i <= n; i++) drawn(L, draw_nano(colour(L, i)));
  return 0;
}

static int mod_on(lua_State *L) {
  struct book *b = book_of(L);
  if (b->phase != PHASE_LOAD) return luaL_error(L, "Mod.on: only while a script loads");
  if (lua_type(L, 1) != LUA_TSTRING) luaL_typeerror(L, 1, "string");
  const char *name = lua_tostring(L, 1);
  if (strcmp(name, "DrawWorld")) return luaL_error(L, "Mod.on: no hook named '%s' for an unsynced script", name);
  luaL_checktype(L, 2, LUA_TFUNCTION);
  lua_settop(L, 2);
  lua_rawgeti(L, LUA_REGISTRYINDEX, b->handlers);
  if (lua_rawgeti(L, -1, b->script) != LUA_TNIL)
    return luaL_error(L, "Mod.on: this script has a handler for DrawWorld");
  lua_pop(L, 1);
  lua_pushvalue(L, 2);
  lua_rawseti(L, -2, b->script);
  return 0;
}

/* The fields of the table a DrawWorld function gets, in the order of the record the engine writes. */
static const char *const view_fields[VIEW_WORDS] = {"tick", "steps",  "width", "height", "left",
                                                    "top",  "right", "bottom", "x",      "y"};

static int frame_body(lua_State *L) {
  const int32_t *view = lua_touserdata(L, 2);
  lua_settop(L, 1);
  lua_createtable(L, 0, VIEW_WORDS);
  for (int i = 0; i < VIEW_WORDS; i++) {
    lua_pushinteger(L, view[i]);
    lua_setfield(L, -2, view_fields[i]);
  }
  lua_call(L, 1, 0);
  return 0;
}

int client_frame(lua_State *L, struct book *b, int32_t script, uint32_t view) {
  lua_settop(L, 0);
  lua_rawgeti(L, LUA_REGISTRYINDEX, b->handlers);
  if (lua_rawgeti(L, -1, script) != LUA_TFUNCTION) return LUA_OK;
  lua_replace(L, 1);
  lua_pushcfunction(L, frame_body);
  lua_insert(L, 1);
  lua_pushlightuserdata(L, (void *)(uintptr_t)view);
  return lua_pcall(L, 2, 0, 0);
}

void open_api(lua_State *L) {
  static const luaL_Reg draw[] = {{"fill", fill},     {"pixel", pixel},    {"line", line},
                                  {"circle", circle}, {"colour", nearest}, {"nano", nano}, {NULL, NULL}};
  luaL_newlib(L, draw);
  lua_setglobal(L, "Draw");
  static const luaL_Reg mod[] = {{"on", mod_on}, {NULL, NULL}};
  luaL_newlib(L, mod);
  lua_setglobal(L, "Mod");
}

lua_Integer arg_integer(lua_State *L, int i, const char *what) {
  int ok = 0;
  lua_Integer v = lua_type(L, i) == LUA_TNUMBER ? lua_tointegerx(L, i, &ok) : 0;
  if (!ok) luaL_argerror(L, i, what);
  return v;
}
