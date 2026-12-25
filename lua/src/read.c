/* Read and Feature of specs/lua-read.md: the match's records, by the names of their fields. */
#include "btm.h"
#include "lauxlib.h"
#include <string.h>

/* kit:layout.json: where the records are, and what finds one from another. Every reference is an offset from
 * g_blockBase, but for the weapons and the players, which are in the Game record. */
#define G_PLAYERS 7011u
#define G_WEAPONS 11507u
#define G_SHOTCOUNT 82419u
#define G_SHOTS 82423u
#define G_SPOTS 82443u
#define G_WIDTH 82483u
#define G_HEIGHT 82487u
#define G_FEATURECOUNT 82515u
#define G_FEATURES 82543u
#define G_CELLS 82567u
#define G_SQUARES 82591u
#define G_SQUARESX 82595u
#define G_SQUARESZ 82599u
#define G_UNITS 82775u
#define G_UNITSEND 82779u
#define G_DEFCOUNT 82831u
#define G_DEFS 82843u
#define PLAYERS 10
#define PLAYER_SIZE 331u
#define P_INFO 39u
#define WEAPONS 256
#define WEAPON_SIZE 277u
#define UNIT_SIZE 280u
#define U_MOTION 0u
#define U_SLOTS 4u
#define U_ORDERS 92u
#define U_STATE 158u
#define U_DEFINDEX 166u
#define U_PLAYER 255u
#define SLOTS 3
#define SLOT_SIZE 28u
#define SLOT_X 0u
#define SLOT_Z 2u
#define SLOT_FLAGS 27u
#define SLOT_ARMED 2u
#define SLOT_NO_PLACE (-32768)
#define ORDER_KIND 4u
#define ORDER_NEXT 74u
#define KIND_BUILDINGBUILD 12
#define KIND_MOBILEBUILD 25
#define KIND_VTOL_MOBILEBUILD 54
#define SIM_ORDERTYPES 652u
#define ORDERTYPE_SIZE 25u
#define ORDERTYPE_NAME 21u
#define SHOTS 300
#define SHOT_SIZE 107u
#define SHOT_FLAGS 105u
#define SHOT_DEAD 2u
#define D_SIZE 585u
#define D_BUILDCOUNT 338u
#define MAX_BUILDS 30u
#define CELL_SIZE 13u
#define CELL_HEIGHT 4u
#define CELL_FEATURE 8u
#define CELL_SPOT 10u
#define CELL_COLUMNS 11u
#define CELL_FLAGS 12u
#define CELL_HAS_SPOT 1u
#define NO_FEATURE 0xfffbu
#define COVERED 0xfffeu
#define SPOT_SIZE 48u
#define FEATURE_SIZE 256u
#define FEATURE_NAME 128u
#define F_FOOTPRINTX 148u
#define F_FOOTPRINTZ 150u
#define F_FLAGS 254u
#define F_SPRITE 1u
#define SQUARE_SIZE 10u
#define SQUARE_HEAD 6u
#define M_COUNT 0u
#define M_PIECES 34u
#define PIECE_SIZE 54u
#define PIECE_OBJECT 0u
#define OBJECT_NAME 28u

/* The most fields that one call of a function that reads many records takes. */
#define MANY 64

enum record {
  R_unit, R_slot, R_order, R_shot, R_unitType, R_weapon, R_player, R_game, R_cell, R_feature, R_featureType, R_piece
};

enum kind {
  K_U8, K_U16, K_I16, K_I32, K_F32, K_F64, K_FIX, K_YES8, K_YESF, K_FLAG, K_BITS2, K_BITS3, K_AIR, K_TEXT, K_UNIT,
  K_UNITID, K_TYPE, K_TYPES, K_WEAPON, K_ARM, K_FEATURE, K_PLAYER, K_PIECE, K_PLAYERS, K_MOTION, K_INFO, K_SLOT_UNIT,
  K_SLOT_PLACE, K_ORDER_NAME, K_ORDER_TYPE, K_ORDER_COUNT, K_CELL_FEATURE, K_CELL_UNITS, K_PLACE, K_FEATURE_OWNER,
  K_FEATURE_DAMAGE, K_FEATURE_BURNS
};

static const struct field {
  const char *name;
  uint8_t record, kind;
  uint16_t arg;
  uint32_t offset;
} fields[] = {
#define F(record, name, kind, source, offset, arg, class, mark, meaning) {#name, R_##record, K_##kind, arg, offset},
#define REFUSED(record, reason, names)
#include "read_fields.h"
#undef F
#undef REFUSED
};
#define FIELDS ((int)(sizeof fields / sizeof *fields))

static uint32_t rd8(uint32_t a) { return *(const uint8_t *)(uintptr_t)a; }
static int32_t rds16(uint32_t a) { return (int16_t)rd16(a); }

/* The word at *offset* of the Game record, 0 with no match. */
static uint32_t game(uint32_t offset) { return g_game ? rd32(g_game + offset) : 0; }

/* The record that the reference *ref* names, 0 for none. */
static uint32_t at_ref(uint32_t ref) { return ref ? g_blockBase + ref : 0; }

/* ---- the records */

/* The unit of number *k*, or 0 when there is no such number or its slot holds none. */
static uint32_t unit_of(lua_Integer k) {
  uint32_t first = game(G_UNITS), last = game(G_UNITSEND);
  if (!first || last < first || k < 0 || k > (lua_Integer)((last - first) / UNIT_SIZE)) return 0;
  uint32_t u = g_blockBase + first + (uint32_t)k * UNIT_SIZE;
  return rd16(u + U_DEFINDEX) ? u : 0;
}

static uint32_t cell_of(int32_t cx, int32_t cz) {
  int32_t width = (int32_t)game(G_WIDTH), height = (int32_t)game(G_HEIGHT);
  if (!game(G_CELLS) || cx < 0 || cx >= width || cz < 0 || cz >= height) return 0;
  return g_blockBase + game(G_CELLS) + CELL_SIZE * (uint32_t)(cz * width + cx);
}

/* The cell's column and row. */
static void place_of(uint32_t cell, int32_t *cx, int32_t *cz) {
  uint32_t n = (cell - g_blockBase - game(G_CELLS)) / CELL_SIZE;
  *cx = (int32_t)(n % game(G_WIDTH));
  *cz = (int32_t)(n / game(G_WIDTH));
}

/* The north-west cell of the feature that covers *cell* (specs/map.md, "The feature tests"), 0 for no feature. */
static uint32_t feature_cell(uint32_t cell) {
  if (rd16(cell + CELL_FEATURE) == COVERED) {
    int32_t cx, cz;
    place_of(cell, &cx, &cz);
    cell = cell_of(cx - (int32_t)rd8(cell + CELL_COLUMNS), cz - (int32_t)rd8(cell + CELL_SPOT));
  }
  return cell && rd16(cell + CELL_FEATURE) < NO_FEATURE ? cell : 0;
}

static uint32_t feature_type(lua_Integer k) {
  if (!game(G_FEATURES) || k < 0 || k >= (int32_t)game(G_FEATURECOUNT)) return 0;
  return g_blockBase + game(G_FEATURES) + FEATURE_SIZE * (uint32_t)k;
}

/* The spot of the feature at *cell*, its north-west cell, 0 for one with none. */
static uint32_t spot_of(uint32_t cell) {
  if (!(rd8(cell + CELL_FLAGS) & CELL_HAS_SPOT) || !game(G_SPOTS)) return 0;
  return g_blockBase + game(G_SPOTS) + SPOT_SIZE * rd16(cell + CELL_SPOT);
}

/* map's GetGroundHeight (specs/map.md) at a world pixel. */
static int32_t ground(int32_t x, int32_t z) {
  uint32_t at = cell_of(x >> 4, z >> 4), east = cell_of((x >> 4) + 1, z >> 4), south = cell_of(x >> 4, (z >> 4) + 1);
  if (!at || !east || !south) return -1;
  int32_t a = (int32_t)rd8(at + CELL_HEIGHT), b = (int32_t)rd8(east + CELL_HEIGHT);
  int32_t c = (int32_t)rd8(south + CELL_HEIGHT), d = (int32_t)rd8(south + CELL_SIZE + CELL_HEIGHT);
  int32_t n = a + (b - a) * (x & 15) / 16, s = c + (d - c) * (x & 15) / 16;
  return n + (s - n) * (z & 15) / 16;
}

/* ---- the values */

static void push_number_below(lua_State *L, uint32_t v, uint32_t end) {
  if (v < end) lua_pushinteger(L, v);
  else lua_pushnil(L);
}

static void push_unit(lua_State *L, uint32_t ref) {
  uint32_t first = game(G_UNITS), k = (ref - first) / UNIT_SIZE;
  if (ref && ref >= first && (ref - first) % UNIT_SIZE == 0 && unit_of(k)) lua_pushinteger(L, k);
  else lua_pushnil(L);
}

static void push_unit_id(lua_State *L, int32_t k) {
  if (k > 0 && unit_of(k)) lua_pushinteger(L, k);
  else lua_pushnil(L);
}

static void push_weapon(lua_State *L, uint32_t ref, uint32_t lowest) {
  uint32_t i = (g_blockBase + ref - (g_game + G_WEAPONS)) / WEAPON_SIZE;
  if (ref && i >= lowest && i < WEAPONS) lua_pushinteger(L, i);
  else lua_pushnil(L);
}

static void push_float(lua_State *L, uint32_t at) {
  float v;
  memcpy(&v, (const void *)(uintptr_t)at, 4);
  lua_pushnumber(L, v);
}

static void push_double(lua_State *L, uint32_t at) {
  double v;
  memcpy(&v, (const void *)(uintptr_t)at, 8);
  lua_pushnumber(L, v);
}

static void push_fixed(lua_State *L, uint32_t at) { lua_pushnumber(L, (lua_Number)(int32_t)rd32(at) / 65536); }

static void push_text(lua_State *L, uint32_t at, uint32_t size) {
  const char *s = (const char *)(uintptr_t)at;
  lua_pushlstring(L, s, strnlen(s, size));
}

static void push_types(lua_State *L, uint32_t list, uint32_t count) {
  if (!list) count = 0;
  if (count > MAX_BUILDS) count = MAX_BUILDS;
  lua_createtable(L, (int)count, 0);
  for (uint32_t i = 0; i < count; i++) {
    lua_pushinteger(L, rd16(list + 2 * i));
    lua_rawseti(L, -2, i + 1);
  }
}

/* The kind's name in the order type table (specs/orders.md). */
static void push_order_name(lua_State *L, uint32_t kind) {
  uint32_t table = g_simGlobals + SIM_ORDERTYPES, first = rd32(table + 4), last = rd32(table + 8);
  uint32_t name = first && kind < (last - first) / ORDERTYPE_SIZE ? rd32(g_blockBase + first + ORDERTYPE_SIZE * kind + ORDERTYPE_NAME) : 0;
  if (name) lua_pushstring(L, (const char *)(uintptr_t)name);
  else lua_pushnil(L);
}

/* The unit that heads the square of the unit grid (specs/map.md, "The bucket grid") that the cell lies in. */
static void push_first_unit(lua_State *L, uint32_t cell) {
  int32_t cx, cz;
  place_of(cell, &cx, &cz);
  uint32_t x = (uint32_t)cx >> 3, z = (uint32_t)cz >> 3, width = game(G_SQUARESX);
  if (game(G_SQUARES) && x < width && z < game(G_SQUARESZ))
    push_unit(L, rd32(g_blockBase + game(G_SQUARES) + SQUARE_SIZE * (z * width + x) + SQUARE_HEAD));
  else lua_pushnil(L);
}

/* A number of the place of the feature at *cell*, its north-west cell: the cell's column and row, then the middle of its
 * footprint and the ground's height there. */
static void push_place(lua_State *L, uint32_t cell, int which) {
  int32_t cx, cz;
  place_of(cell, &cx, &cz);
  if (which < 2) {
    lua_pushinteger(L, which ? cz : cx);
    return;
  }
  uint32_t t = feature_type(rd16(cell + CELL_FEATURE));
  int32_t x = 16 * cx + 8 * (t ? rds16(t + F_FOOTPRINTX) : 1), z = 16 * cz + 8 * (t ? rds16(t + F_FOOTPRINTZ) : 1);
  int32_t y = which == 3 ? ground(x, z) : 0;
  if (y < 0) lua_pushnil(L);
  else lua_pushnumber(L, which == 2 ? x : which == 3 ? y : z);
}

static void push_damage(lua_State *L, uint32_t cell, uint32_t offset) {
  uint32_t spot = spot_of(cell), t = feature_type(rd16(cell + CELL_FEATURE));
  if (!spot) lua_pushinteger(L, rd16(cell + CELL_SPOT));
  else if (t && !(rd16(t + F_FLAGS) & F_SPRITE)) lua_pushinteger(L, rd16(spot + offset));
  else lua_pushnil(L);
}

/* The value of the field of the record at *record*. read_fields.h says what each kind is. */
static void push_field(lua_State *L, const struct field *f, uint32_t record) {
  uint32_t at = record + f->offset, v;
  switch (f->kind) {
    case K_U8: lua_pushinteger(L, rd8(at)); break;
    case K_U16: lua_pushinteger(L, rd16(at)); break;
    case K_I16: lua_pushinteger(L, rds16(at)); break;
    case K_I32: lua_pushinteger(L, (int32_t)rd32(at)); break;
    case K_F32: push_float(L, at); break;
    case K_F64: push_double(L, at); break;
    case K_FIX: push_fixed(L, at); break;
    case K_YES8: lua_pushboolean(L, rd8(at) != 0); break;
    case K_YESF: lua_pushboolean(L, (rd32(at) & 0x7fffffffu) != 0); break;
    case K_FLAG: lua_pushboolean(L, rd8(at + f->arg / 8) >> f->arg % 8 & 1); break;
    case K_BITS2: lua_pushinteger(L, rd8(at + f->arg / 8) >> f->arg % 8 & 3); break;
    case K_BITS3: lua_pushinteger(L, rd8(at + f->arg / 8) >> f->arg % 8 & 7); break;
    case K_AIR: lua_pushboolean(L, (rd8(at) & 3) == 2); break;
    case K_TEXT: push_text(L, at, f->arg); break;
    case K_UNIT: push_unit(L, rd32(at)); break;
    case K_UNITID: push_unit_id(L, (int32_t)rd16(at)); break;
    case K_TYPE:
      if (rd16(at)) lua_pushinteger(L, rd16(at));
      else lua_pushnil(L);
      break;
    case K_TYPES: push_types(L, at_ref(rd32(at)), rd32(record + D_BUILDCOUNT)); break;
    case K_WEAPON: push_weapon(L, rd32(at), 0); break;
    case K_ARM: push_weapon(L, rd32(at), 1); break;
    case K_FEATURE: push_number_below(L, rd16(at), NO_FEATURE); break;
    case K_PLAYER: push_number_below(L, rd8(at), PLAYERS); break;
    case K_PIECE: push_number_below(L, rd8(at), 255); break;
    case K_PLAYERS:
      lua_createtable(L, PLAYERS - 1, 1);
      for (uint32_t i = 0; i < PLAYERS; i++) {
        lua_pushboolean(L, rd8(at + i) != 0);
        lua_rawseti(L, -2, i);
      }
      break;
    case K_MOTION:
      v = at_ref(rd32(record + U_MOTION));
      if (v) push_fixed(L, v + f->offset);
      else lua_pushnil(L);
      break;
    case K_INFO:
      v = at_ref(rd32(record + P_INFO));
      if (v) lua_pushinteger(L, rd8(v + f->offset));
      else lua_pushnil(L);
      break;
    case K_SLOT_UNIT: push_unit_id(L, rds16(record + SLOT_Z) == SLOT_NO_PLACE ? (int32_t)rd16(record + SLOT_X) : 0); break;
    case K_SLOT_PLACE:
      if (rds16(record + SLOT_Z) == SLOT_NO_PLACE) lua_pushnil(L);
      else lua_pushnumber(L, rds16(at));
      break;
    case K_ORDER_NAME: push_order_name(L, rd8(at)); break;
    case K_ORDER_TYPE:
      v = rd8(record + ORDER_KIND);
      if (v == KIND_BUILDINGBUILD || v == KIND_MOBILEBUILD || v == KIND_VTOL_MOBILEBUILD) lua_pushinteger(L, rd16(at));
      else lua_pushnil(L);
      break;
    case K_ORDER_COUNT:
      if (rd8(record + ORDER_KIND) == KIND_BUILDINGBUILD) lua_pushinteger(L, (int32_t)rd32(at));
      else lua_pushnil(L);
      break;
    case K_CELL_FEATURE:
      v = feature_cell(record);
      push_number_below(L, v ? rd16(v + CELL_FEATURE) : ~0u, NO_FEATURE);
      break;
    case K_CELL_UNITS: push_first_unit(L, record); break;
    case K_PLACE: push_place(L, record, f->arg); break;
    case K_FEATURE_OWNER: push_number_below(L, rd8(at) >> f->arg & 15, PLAYERS); break;
    case K_FEATURE_DAMAGE: push_damage(L, record, f->offset); break;
    case K_FEATURE_BURNS:
      v = spot_of(record);
      lua_pushboolean(L, v && rd8(v + f->offset) & 1);
      break;
    default: lua_pushnil(L);
  }
}

/* ---- the functions
 * Each is a closure over a table of the names that it has looked up, so that it searches the list once for a name. */

static const struct field *field_at(lua_State *L, int i, int record, const char *fn) {
  size_t n;
  if (lua_type(L, i) != LUA_TSTRING) luaL_error(L, "%s: a field's name expected, got %s", fn, luaL_typename(L, i));
  const char *s = lua_tolstring(L, i, &n);
  lua_pushvalue(L, i);
  int known = lua_rawget(L, lua_upvalueindex(1)) != LUA_TNIL;
  int k = known ? (int)lua_tointeger(L, -1) : 0;
  lua_pop(L, 1);
  if (known) return &fields[k];
  while (k < FIELDS && (fields[k].record != record || strlen(fields[k].name) != n || memcmp(fields[k].name, s, n))) k++;
  if (k == FIELDS) luaL_error(L, "%s: no field '%s'", fn, s);
  lua_pushvalue(L, i);
  lua_pushinteger(L, k);
  lua_rawset(L, lua_upvalueindex(1));
  return &fields[k];
}

/* The values of the fields that the arguments from *first* on name, of the record at *at*; nil for each when it is 0. */
static int give(lua_State *L, int record, const char *fn, int first, uint32_t at) {
  int last = lua_gettop(L);
  if (last < first) return luaL_error(L, "%s: a field's name expected", fn);
  luaL_checkstack(L, last - first + 8, "too many fields");
  for (int i = first; i <= last; i++) {
    const struct field *f = field_at(L, i, record, fn);
    if (at) push_field(L, f, at);
    else lua_pushnil(L);
  }
  return last - first + 1;
}

/* The integer argument *i*, an error that names it when it is not from *lowest* to below *end*. */
static lua_Integer number_arg(lua_State *L, int i, const char *fn, const char *what, lua_Integer lowest, lua_Integer end) {
  lua_Integer k = arg_integer(L, i, "integer expected");
  if (k < lowest || k >= end) luaL_error(L, "%s: no %s %I", fn, what, (LUAI_UACINT)k);
  return k;
}

static uint32_t unit_arg(lua_State *L, const char *fn) {
  uint32_t first = game(G_UNITS), last = game(G_UNITSEND);
  return unit_of(number_arg(L, 1, fn, "unit", 0, first && last >= first ? (last - first) / UNIT_SIZE + 1 : 0));
}

static uint32_t cell_arg(lua_State *L, const char *fn) {
  lua_Integer cx = arg_integer(L, 1, "integer expected"), cz = arg_integer(L, 2, "integer expected");
  uint32_t c = cx < INT32_MIN || cx > INT32_MAX || cz < INT32_MIN || cz > INT32_MAX ? 0 : cell_of((int32_t)cx, (int32_t)cz);
  if (!c) luaL_error(L, "%s: no cell %I, %I", fn, (LUAI_UACINT)cx, (LUAI_UACINT)cz);
  return c;
}

static int read_unit(lua_State *L) { return give(L, R_unit, "Read.unit", 2, unit_arg(L, "Read.unit")); }

static int read_slot(lua_State *L) {
  uint32_t u = unit_arg(L, "Read.slot");
  uint32_t s = u + U_SLOTS + SLOT_SIZE * (uint32_t)number_arg(L, 2, "Read.slot", "weapon slot", 0, SLOTS);
  return give(L, R_slot, "Read.slot", 3, u && rd8(s + SLOT_FLAGS) & SLOT_ARMED ? s : 0);
}

static int read_order(lua_State *L) {
  uint32_t u = unit_arg(L, "Read.order");
  lua_Integer n = number_arg(L, 2, "Read.order", "order", 1, LUA_MAXINTEGER);
  uint32_t o = u ? at_ref(rd32(u + U_ORDERS)) : 0;
  while (o && --n) o = at_ref(rd32(o + ORDER_NEXT));
  return give(L, R_order, "Read.order", 3, o);
}

/* The shot at place *n* of the table, 0 when there is none or it is over. */
static uint32_t shot_of(uint32_t n) {
  uint32_t s = game(G_SHOTS) && n < game(G_SHOTCOUNT) ? g_blockBase + game(G_SHOTS) + SHOT_SIZE * n : 0;
  return s && !(rd16(s + SHOT_FLAGS) & SHOT_DEAD) ? s : 0;
}

static int read_shot(lua_State *L) {
  return give(L, R_shot, "Read.shot", 2, shot_of((uint32_t)number_arg(L, 1, "Read.shot", "shot", 0, SHOTS)));
}

static int read_unit_type(lua_State *L) {
  lua_Integer count = game(G_DEFS) ? (int32_t)game(G_DEFCOUNT) : 0;
  uint32_t k = (uint32_t)number_arg(L, 1, "Read.unitType", "unit type", 0, count);
  return give(L, R_unitType, "Read.unitType", 2, k ? g_blockBase + game(G_DEFS) + D_SIZE * k : 0);
}

static int read_weapon(lua_State *L) {
  uint32_t i = (uint32_t)number_arg(L, 1, "Read.weapon", "weapon", 0, WEAPONS);
  uint32_t w = g_game ? g_game + G_WEAPONS + WEAPON_SIZE * i : 0;
  return give(L, R_weapon, "Read.weapon", 2, w && rd8(w) ? w : 0);
}

static int read_player(lua_State *L) {
  uint32_t i = (uint32_t)number_arg(L, 1, "Read.player", "player", 0, PLAYERS);
  uint32_t p = g_game ? g_game + G_PLAYERS + PLAYER_SIZE * i : 0;
  return give(L, R_player, "Read.player", 2, p && rd32(p) ? p : 0);
}

static int read_game(lua_State *L) { return give(L, R_game, "Read.game", 1, g_game); }

static int read_cell(lua_State *L) { return give(L, R_cell, "Read.cell", 3, cell_arg(L, "Read.cell")); }

static int read_feature(lua_State *L) {
  return give(L, R_feature, "Read.feature", 3, feature_cell(cell_arg(L, "Read.feature")));
}

static int read_feature_type(lua_State *L) {
  lua_Integer count = game(G_FEATURES) ? (int32_t)game(G_FEATURECOUNT) : 0;
  return give(L, R_featureType, "Read.featureType", 2,
              feature_type(number_arg(L, 1, "Read.featureType", "feature type", 0, count)));
}

static uint32_t lower(uint32_t c) { return c >= 'A' && c <= 'Z' ? c + 32 : c; }

/* Whether the text at *at*, of at most *size* bytes up to a 0, is the *n* bytes of *s*, in any case. */
static int same_text(uint32_t at, uint32_t size, const char *s, size_t n) {
  size_t k = 0;
  if (n > size) return 0;
  while (k < n && lower(rd8(at + (uint32_t)k)) == lower((unsigned char)s[k])) k++;
  return k == n && s[0] && !memchr(s, 0, n) && (n == size || !rd8(at + (uint32_t)n));
}

/* A piece by its number, or by its name in the model, in any case. */
static int read_piece(lua_State *L) {
  uint32_t u = unit_arg(L, "Read.piece"), m = u ? at_ref(rd32(u + U_STATE)) : 0, p = 0;
  int32_t count = m ? (int32_t)rd32(m + M_COUNT) : 0;
  if (lua_type(L, 2) == LUA_TSTRING) {
    size_t n;
    const char *s = lua_tolstring(L, 2, &n);
    for (int32_t i = 0; i < count && !p; i++) {
      uint32_t at = m + M_PIECES + PIECE_SIZE * (uint32_t)i, object = rd32(at + PIECE_OBJECT);
      uint32_t name = object ? rd32(object + OBJECT_NAME) : 0;
      if (name && same_text(name, (uint32_t)n + 1, s, n)) p = at;
    }
  } else {
    lua_Integer i = number_arg(L, 2, "Read.piece", "piece", 0, m ? count : LUA_MAXINTEGER);
    if (m) p = m + M_PIECES + PIECE_SIZE * (uint32_t)i;
  }
  return give(L, R_piece, "Read.piece", 3, p);
}

/* The fields that the list at argument 1 names. */
static int fields_arg(lua_State *L, int record, const char *fn, const struct field **f) {
  if (!lua_istable(L, 1)) return luaL_error(L, "%s: a list of fields' names expected", fn);
  lua_Unsigned n = lua_rawlen(L, 1);
  if (n > MANY) return luaL_error(L, "%s: more than %d fields", fn, MANY);
  for (int i = 0; i < (int)n; i++) {
    lua_rawgeti(L, 1, i + 1);
    f[i] = field_at(L, lua_gettop(L), record, fn);
    lua_pop(L, 1);
  }
  luaL_checkstack(L, (int)n + 8, NULL);
  return (int)n;
}

/* Lists for *rows* records from stack place *base* on: the records' numbers, then one for each of *n* fields. */
static int start_lists(lua_State *L, int n, int rows) {
  int base = lua_gettop(L) + 1;
  for (int i = 0; i <= n; i++) lua_createtable(L, rows, 0);
  return base;
}

/* Adds the record at *at*, of number *k*, as row *row*: false stands for nil, so that each list has every row. */
static void add_row(lua_State *L, int base, int row, uint32_t k, uint32_t at, const struct field **f, int n) {
  lua_pushinteger(L, k);
  lua_rawseti(L, base, row);
  for (int i = 0; i < n; i++) {
    push_field(L, f[i], at);
    if (lua_isnil(L, -1)) {
      lua_pop(L, 1);
      lua_pushboolean(L, 0);
    }
    lua_rawseti(L, base + 1 + i, row);
  }
}

static int read_units(lua_State *L) {
  const struct field *f[MANY];
  int n = fields_arg(L, R_unit, "Read.units", f), whose = !lua_isnoneornil(L, 2), rows = 0;
  uint32_t player = whose ? (uint32_t)number_arg(L, 2, "Read.units", "player", 0, PLAYERS) : 0;
  uint32_t first = game(G_UNITS), last = game(G_UNITSEND), count = first && last >= first ? (last - first) / UNIT_SIZE + 1 : 0;
#define LISTED(u) (rd16((u) + U_DEFINDEX) && (!whose || rd8((u) + U_PLAYER) == player))
  uint32_t u = g_blockBase + first;
  for (uint32_t k = 0; k < count; k++) rows += LISTED(u + k * UNIT_SIZE);
  int base = start_lists(L, n, rows);
  rows = 0;
  for (uint32_t k = 0; k < count; k++, u += UNIT_SIZE)
    if (LISTED(u)) add_row(L, base, ++rows, k, u, f, n);
#undef LISTED
  return n + 1;
}

static int read_shots(lua_State *L) {
  const struct field *f[MANY];
  int n = fields_arg(L, R_shot, "Read.shots", f), rows = 0, base = start_lists(L, n, 0);
  for (uint32_t k = 0; k < SHOTS; k++) {
    uint32_t s = shot_of(k);
    if (s) add_row(L, base, ++rows, k, s, f, n);
  }
  return n + 1;
}

/* The features whose north-west cell is in the rectangle of cells: their columns, rows and types, in three lists. */
static int read_features(lua_State *L) {
  lua_Integer edge[4], of = -1;
  for (int i = 0; i < 4; i++) edge[i] = arg_integer(L, i + 1, "integer expected");
  if (!lua_isnoneornil(L, 5))
    of = number_arg(L, 5, "Read.features", "feature type", 0, game(G_FEATURES) ? (int32_t)game(G_FEATURECOUNT) : 0);
  int32_t width = game(G_CELLS) ? (int32_t)game(G_WIDTH) : 0, height = (int32_t)game(G_HEIGHT);
  int32_t x0 = edge[0] < 0 ? 0 : edge[0] > width ? width : (int32_t)edge[0], x1 = edge[2] >= width ? width - 1 : (int32_t)edge[2];
  int32_t z0 = edge[1] < 0 ? 0 : edge[1] > height ? height : (int32_t)edge[1], z1 = edge[3] >= height ? height - 1 : (int32_t)edge[3];
  if (edge[2] < 0 || edge[3] < 0) x1 = z1 = -1;
  int base = start_lists(L, 2, 0), rows = 0;
  for (int32_t z = z0; z <= z1; z++)
    for (int32_t x = x0; x <= x1; x++) {
      uint32_t t = rd16(cell_of(x, z) + CELL_FEATURE);
      if (t >= NO_FEATURE || (of >= 0 && t != of)) continue;
      rows++;
      lua_pushinteger(L, x);
      lua_rawseti(L, base, rows);
      lua_pushinteger(L, z);
      lua_rawseti(L, base + 1, rows);
      lua_pushinteger(L, t);
      lua_rawseti(L, base + 2, rows);
    }
  return 3;
}

static int feature_find(lua_State *L) {
  size_t n;
  if (lua_type(L, 1) != LUA_TSTRING) luaL_typeerror(L, 1, "string");
  const char *s = lua_tolstring(L, 1, &n);
  uint32_t t;
  for (lua_Integer k = 0; (t = feature_type(k)); k++)
    if (same_text(t, FEATURE_NAME, s, n)) {
      lua_pushinteger(L, k);
      return 1;
    }
  lua_pushnil(L);
  return 1;
}

static int feature_name(lua_State *L) {
  uint32_t t = feature_type(arg_integer(L, 1, "integer expected"));
  if (t) push_text(L, t, FEATURE_NAME);
  else lua_pushnil(L);
  return 1;
}

void open_read(lua_State *L) {
  static const luaL_Reg read[] = {{"unit", read_unit}, {"unitType", read_unit_type}, {"weapon", read_weapon},
                                  {"player", read_player}, {"game", read_game}, {"slot", read_slot},
                                  {"order", read_order}, {"shot", read_shot}, {"cell", read_cell},
                                  {"feature", read_feature}, {"featureType", read_feature_type}, {"piece", read_piece},
                                  {"units", read_units}, {"shots", read_shots}, {"features", read_features}, {NULL, NULL}};
  luaL_newlibtable(L, read);
  for (const luaL_Reg *r = read; r->name; r++) {
    lua_newtable(L);
    lua_pushcclosure(L, r->func, 1);
    lua_setfield(L, -2, r->name);
  }
  lua_setglobal(L, "Read");
  static const luaL_Reg feature[] = {{"find", feature_find}, {"name", feature_name}, {NULL, NULL}};
  luaL_newlib(L, feature);
  lua_setglobal(L, "Feature");
}
