/* Mod.change (specs/lua.md, section 4.11): a change named as btm names it, its fields a table, made into the bytes that
 * hooks.Send takes. The kinds are change_kinds.h's. */
#include "btm.h"
#include "lauxlib.h"
#include <float.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

/* kit:layout.json: Game's units and unit types, a unit's type and model state, and the model state's piece count. */
#define G_UNITS 82775u
#define G_UNITSEND 82779u
#define G_DEFCOUNT 82831u
#define UNIT_SIZE 280u
#define U_STATE 158u
#define U_DEFINDEX 166u
#define S_COUNT 0u

/* The mod region (specs/mods.md, sections 3.2 and 3.4) and a mod's hook state record (specs/hooks.md, section 3.2). */
#define R_SECTIONS 56u
#define R_DIRECTORY 60u
#define SECTION_MOD_TABLE 1u
#define MOD_ENTRY 64u
#define MOD_RECORD 40u
#define H_SENT 4u
#define H_TICKFIRST 16u
#define SENDS_PER_TICK 1024u

/* The largest payload of a kind a script may send, AI_WEIGHT's; its type set holds the unit types below 512. */
#define MAX_SIZE 80
#define TYPE_SET 512

enum type { T_KIND, T_REFUSED, T_FILLED, T_INT, T_BITS, T_FLAG, T_ANGLE, T_NUMBER, T_FIXED, T_TEXT, T_UNIT, T_UNIT_OR_NONE,
            T_UNIT_NUMBER,
            T_TYPE, T_TYPES, T_PIECE };
enum need { NEEDED, N_MAY, N_SETS, N_WITH };

/* A kind, or a field of the kind before it. */
struct row {
  const char *name, *why;
  int32_t lo, hi;
  uint16_t at; /* a field's offset, a kind's size */
  uint16_t other;
  uint8_t type, need, bits;
  uint8_t count, up_to; /* a list's length, 0 for a single value; 1 when it may be shorter */
};

#define KIND(n, number, size) {.name = #n, .type = T_KIND, .lo = number, .at = size},
#define REFUSED(n, number, size, text) {.name = #n, .type = T_REFUSED, .lo = number, .at = size, .why = text},
#define FIELD(n, offset, ...) {.name = #n, .at = offset, __VA_ARGS__},
#define FILLED .type = T_FILLED
#define INT(l, h) .type = T_INT, .lo = l, .hi = h
#define WHOLE INT(INT32_MIN, INT32_MAX)
#define BITS(mask) .type = T_BITS, .hi = mask
#define FLAG .type = T_FLAG
#define ANGLE .type = T_ANGLE, .lo = -32768, .hi = 65535
#define NUMBER .type = T_NUMBER
#define FIXED .type = T_FIXED
#define POINT LIST(3, FIXED)
#define TEXT(size) .type = T_TEXT, .hi = size
#define UNIT .type = T_UNIT
#define UNIT_OR_NONE .type = T_UNIT_OR_NONE, .need = N_MAY
/* A unit's number, kept as the number (btm's own kinds take numbers), or -1 for none. */
#define UNIT_NUMBER .type = T_UNIT_NUMBER
#define TYPE .type = T_TYPE
#define TYPES .type = T_TYPES
#define PIECE(of, least) .type = T_PIECE, .other = of, .lo = least
#define LIST(n, ...) __VA_ARGS__, .count = n
#define UP_TO(n, ...) LIST(n, __VA_ARGS__), .up_to = 1
#define MAY .need = N_MAY
#define SETS(offset, mask) .need = N_SETS, .other = offset, .bits = mask
#define WITH(offset) .need = N_WITH, .other = offset

static const struct row rows[] = {
#include "change_kinds.h"
    {.name = NULL, .type = T_KIND}};

#define SCRIPTS_START_KIND 416
#define ORDERS_ADD_KIND 288
#define ORDERS_COMMAND_KIND 295
#define BUILD_WEAPON 13

/* The payload being made, and the kind it is of. */
struct change {
  const struct row *kind;
  unsigned char bytes[MAX_SIZE];
};

static void put32(struct change *c, uint32_t at, uint32_t v) { memcpy(c->bytes + at, &v, 4); }

static uint32_t word(const struct change *c, uint32_t at) {
  uint32_t v;
  memcpy(&v, c->bytes + at, 4);
  return v;
}

/* A script's name of a field: the part of `record.hitPoints` after the point. */
static const char *key_of(const struct row *f) {
  const char *point = strrchr(f->name, '.');
  return point ? point + 1 : f->name;
}

/* Whether a script's string of n bytes is the name: one with a 0 in it is none. */
static int is_name(const char *name, const char *s, size_t n) { return strlen(name) == n && !memcmp(name, s, n); }

static int is_field(const struct row *f) { return f->name && f->type > T_REFUSED; }

static uint32_t type_count(void) { return g_game ? rd32(g_game + G_DEFCOUNT) : 0; }

/* The record of unit number k in the block, or 0 when no unit has it. */
static uint32_t unit_offset(lua_Integer k) {
  uint32_t first = g_game ? rd32(g_game + G_UNITS) : 0, last = g_game ? rd32(g_game + G_UNITSEND) : 0;
  if (!first || last < first || k < 1 || k > (lua_Integer)((last - first) / UNIT_SIZE)) return 0;
  uint32_t u = first + (uint32_t)k * UNIT_SIZE;
  return rd16(g_blockBase + u + U_DEFINDEX) ? u : 0;
}

/* The highest piece of the unit at a block offset, -1 when there is none. */
static int32_t last_piece(uint32_t unit) {
  uint32_t state = unit ? rd32(g_blockBase + unit + U_STATE) : 0;
  return state ? (int32_t)rd32(g_blockBase + state + S_COUNT) - 1 : -1;
}

/* What one value of the field must be, pushed as text. */
static const char *wanted(lua_State *L, const struct change *c, const struct row *f) {
  char hex[16];
  switch (f->type) {
  case T_INT: case T_ANGLE: return lua_pushfstring(L, "an integer from %d to %d", (int)f->lo, (int)f->hi);
  case T_BITS:
    snprintf(hex, sizeof hex, "0x%x", (unsigned)f->hi);
    return lua_pushfstring(L, "an integer with no other bits than those of %s", hex);
  case T_FLAG: return lua_pushliteral(L, "true or false");
  case T_NUMBER: return lua_pushliteral(L, "a number a 32-bit float can hold");
  case T_FIXED: return lua_pushliteral(L, "a number from -32768 to below 32768");
  case T_TEXT: return lua_pushfstring(L, "a string of at most %d bytes, none of them 0", (int)f->hi - 1);
  case T_UNIT: return lua_pushliteral(L, "a unit's number");
  case T_UNIT_OR_NONE: return lua_pushliteral(L, "a unit's number, or 0 or nil for none");
  case T_UNIT_NUMBER: return lua_pushliteral(L, "a unit's number, or -1 for none");
  case T_TYPE: return lua_pushfstring(L, "a unit type from 1 to %d", (int)type_count() - 1);
  case T_TYPES: {
    int last = (int)type_count() - 1;
    return lua_pushfstring(L, "a list of unit types from 1 to %d", last < TYPE_SET ? last : TYPE_SET - 1);
  }
  default: {
    int32_t last = last_piece(word(c, f->other));
    if (last < f->lo) return lua_pushliteral(L, "a piece of the unit, which has none");
    return lua_pushfstring(L, "a piece of the unit, from %d to %d", (int)f->lo, (int)last);
  }
  }
}

static int bad(lua_State *L, const struct change *c, const struct row *f) {
  const char *each = wanted(L, c, f), *key = key_of(f), *kind = c->kind->name;
  if (!f->count) return luaL_error(L, "Mod.change: %s: %s must be %s", kind, key, each);
  return luaL_error(L, "Mod.change: %s: %s must be a list of %s%d, each %s", kind, key, f->up_to ? "at most " : "", (int)f->count,
                    each);
}

/* The integer at a stack index, in the range; 0 when it is anything else. */
static int integer_at(lua_State *L, int i, lua_Integer lo, lua_Integer hi, lua_Integer *v) {
  int ok = 0;
  *v = lua_type(L, i) == LUA_TNUMBER ? lua_tointegerx(L, i, &ok) : 0;
  return ok && *v >= lo && *v <= hi;
}

/* Whether the table on the top of the stack has n keys, which with values at 1 to n is that it has nothing else. */
static int has_keys(lua_State *L, lua_Integer n) {
  lua_Integer keys = 0;
  for (lua_pushnil(L); lua_next(L, -2); lua_pop(L, 1)) keys++;
  return keys == n;
}

/* Puts the unit types of the list on the top of the stack in the set at the field: at keys 1 to n, with nothing else in it. */
static int put_types(lua_State *L, struct change *c, const struct row *f) {
  if (!lua_istable(L, -1)) return 0;
  lua_Integer n = (lua_Integer)lua_rawlen(L, -1), last = (lua_Integer)type_count() - 1, k;
  if (last >= TYPE_SET) last = TYPE_SET - 1;
  for (lua_Integer i = 1; i <= n; i++) {
    lua_rawgeti(L, -1, i);
    int ok = integer_at(L, -1, 1, last, &k);
    lua_pop(L, 1);
    if (!ok) return 0;
    c->bytes[f->at + k / 8] |= (unsigned char)(1u << (k % 8));
  }
  return has_keys(L, n);
}

/* Puts the value on the top of the stack in the payload at an offset; 0 when it isn't one the field takes. */
static int put(lua_State *L, struct change *c, const struct row *f, uint32_t at) {
  lua_Integer v;
  switch (f->type) {
  case T_INT: case T_ANGLE:
    if (!integer_at(L, -1, f->lo, f->hi, &v)) return 0;
    break;
  case T_BITS:
    if (!integer_at(L, -1, INT32_MIN, UINT32_MAX, &v) || ((uint32_t)v & ~(uint32_t)f->hi)) return 0;
    break;
  case T_FLAG:
    if (lua_isboolean(L, -1)) v = lua_toboolean(L, -1);
    else if (!integer_at(L, -1, 0, 1, &v)) return 0;
    break;
  case T_NUMBER: {
    if (lua_type(L, -1) != LUA_TNUMBER) return 0;
    double d = lua_tonumber(L, -1);
    if (!(d >= -FLT_MAX && d <= FLT_MAX)) return 0;
    float x = (float)d;
    memcpy(c->bytes + at, &x, 4);
    return 1;
  }
  case T_FIXED: {
    if (lua_type(L, -1) != LUA_TNUMBER) return 0;
    double d = floor(lua_tonumber(L, -1) * 65536.0);
    if (!(d >= -2147483648.0 && d <= 2147483647.0)) return 0;
    v = (lua_Integer)d;
    break;
  }
  case T_TEXT: {
    size_t n;
    if (lua_type(L, -1) != LUA_TSTRING) return 0;
    const char *s = lua_tolstring(L, -1, &n);
    if (n >= (size_t)f->hi || memchr(s, 0, n)) return 0;
    memcpy(c->bytes + at, s, n);
    return 1;
  }
  case T_UNIT: case T_UNIT_OR_NONE:
    if (!integer_at(L, -1, f->type == T_UNIT ? 1 : -1, INT64_MAX, &v)) return 0;
    if (v > 0) {
      lua_Integer k = v;
      v = unit_offset(k);
      if (!v) return luaL_error(L, "Mod.change: %s: %s: there is no unit with the number %I", c->kind->name, key_of(f), k);
    } else v = 0;
    break;
  case T_UNIT_NUMBER:
    if (!integer_at(L, -1, -1, INT64_MAX, &v)) return 0;
    if (v > 0 && !unit_offset(v))
      return luaL_error(L, "Mod.change: %s: %s: there is no unit with the number %I", c->kind->name, key_of(f), v);
    if (v == 0) v = -1;
    break;
  case T_TYPE:
    if (!integer_at(L, -1, 1, (lua_Integer)type_count() - 1, &v)) return 0;
    break;
  case T_TYPES: return put_types(L, c, f);
  default:
    if (!integer_at(L, -1, f->lo, last_piece(word(c, f->other)), &v)) return 0;
  }
  put32(c, at, (uint32_t)v);
  return 1;
}

/* Puts the list on the top of the stack in the payload: at keys 1 to n, with nothing else in it. */
static int put_list(lua_State *L, struct change *c, const struct row *f) {
  if (!lua_istable(L, -1)) return 0;
  lua_Integer n = (lua_Integer)lua_rawlen(L, -1);
  if (n > f->count || (n < f->count && !f->up_to)) return 0;
  for (lua_Integer i = 1; i <= n; i++) {
    lua_rawgeti(L, -1, i);
    int ok = put(L, c, f, f->at + 4 * (uint32_t)(i - 1));
    lua_pop(L, 1);
    if (!ok) return 0;
  }
  return has_keys(L, n);
}

/* The fields table, at index 2, has no key that isn't a field a script gives. */
static void check_keys(lua_State *L, const struct change *c) {
  for (lua_pushnil(L); lua_next(L, 2); lua_pop(L, 1)) {
    if (lua_type(L, -2) != LUA_TSTRING) luaL_error(L, "Mod.change: %s: a field is given by its name", c->kind->name);
    size_t n;
    const char *key = lua_tolstring(L, -2, &n);
    const struct row *f = c->kind + 1;
    while (is_field(f) && !is_name(key_of(f), key, n)) f++;
    if (!is_field(f)) luaL_error(L, "Mod.change: %s has no field '%s'", c->kind->name, key);
    if (f->type == T_FILLED) luaL_error(L, "Mod.change: %s: %s is filled in by btm, not by a script", c->kind->name, key);
  }
}

/* Pushes a field of the fields table, read with no metamethod: whether it is given. */
static int push_field(lua_State *L, const char *key) {
  lua_pushstring(L, key);
  return lua_rawget(L, 2) != LUA_TNIL;
}

/* SCRIPTS_START's form and count (specs/scripts.md, "Apply"), from what the script gave. */
static void put_form(lua_State *L, struct change *c) {
  int index = push_field(L, "index"), name = push_field(L, "name");
  push_field(L, "args");
  uint32_t n = lua_istable(L, -1) ? (uint32_t)lua_rawlen(L, -1) : 0;
  if (index == name) luaL_error(L, "Mod.change: %s needs the field 'name' or the field 'index', and not both", c->kind->name);
  put32(c, 8, index ? 2 : n > 0);
  put32(c, 56, n);
  lua_pop(L, 3);
}

/* Whether the change gives a BuildWeapon order for a weapon slot other than 0 to 2, for which orders specifies nothing
 * (specs/orders.md, "BuildWeapon"): it would read past the unit's slots. */
static int is_bad_slot(const struct change *c) {
  int gives = c->kind->lo == ORDERS_ADD_KIND || c->kind->lo == ORDERS_COMMAND_KIND;
  return gives && word(c, 8) == BUILD_WEAPON && word(c, 36) > 2;
}

/* Whether the mod's sends of this tick are at the limit, the one refusal of hooks.Send that no error names. */
static int at_limit(const struct book *b) {
  uint32_t r = g_modRegion, n = r ? rd32(r + R_SECTIONS) : 0, dir = r ? r + rd32(r + R_DIRECTORY) : 0;
  for (uint32_t i = 0; i < n; i++) {
    if (rd32(dir + 16 * i) != SECTION_MOD_TABLE) continue;
    uint32_t record = r + rd32(r + rd32(dir + 16 * i + 4) + MOD_ENTRY * (uint32_t)b->index + MOD_RECORD);
    return rd32(record + H_SENT) - rd32(record + H_TICKFIRST) >= SENDS_PER_TICK;
  }
  return 1;
}

int mod_change(lua_State *L) {
  struct change c = {0};
  if (lua_type(L, 1) != LUA_TSTRING) return luaL_typeerror(L, 1, "string");
  size_t n;
  const char *name = lua_tolstring(L, 1, &n);
  if (book_of(L)->phase != PHASE_HANDLER) return luaL_error(L, "Mod.change: only in a handler call");
  for (c.kind = rows; c.kind->name; c.kind++)
    if (c.kind->type <= T_REFUSED && is_name(c.kind->name, name, n)) break;
  if (!c.kind->name) return luaL_error(L, "Mod.change: no kind named '%s'", name);
  if (c.kind->type == T_REFUSED) return luaL_error(L, "Mod.change: %s is not for scripts: %s", name, c.kind->why);
  lua_settop(L, 2);
  if (lua_isnil(L, 2)) {
    lua_createtable(L, 0, 0);
    lua_replace(L, 2);
  }
  if (!lua_istable(L, 2)) return luaL_typeerror(L, 2, "table");
  check_keys(L, &c);
  put32(&c, 0, (uint32_t)c.kind->lo);
  for (const struct row *f = c.kind + 1; is_field(f); f++) {
    if (f->type == T_FILLED) continue;
    int given = push_field(L, key_of(f)), with = f->need == N_WITH && word(&c, f->other);
    if (given && f->need == N_WITH && !with)
      return luaL_error(L, "Mod.change: %s: %s goes with present = true", name, key_of(f));
    if (!given && (f->need == NEEDED || with)) return luaL_error(L, "Mod.change: %s needs the field '%s'", name, key_of(f));
    if (given && !(f->count ? put_list(L, &c, f) : put(L, &c, f, f->at))) return bad(L, &c, f);
    if (given && f->need == N_SETS) put32(&c, f->other, word(&c, f->other) | f->bits);
    lua_pop(L, 1);
  }
  if (c.kind->lo == SCRIPTS_START_KIND) put_form(L, &c);
  if (is_bad_slot(&c)) return luaL_error(L, "Mod.change: %s: params: order type 13 takes a weapon slot from 0 to 2 first", name);
  int32_t ticket = hooks_send(c.bytes, c.kind->at);
  if (ticket) {
    lua_pushinteger(L, ticket);
    return 1;
  }
  if (!at_limit(book_of(L))) return luaL_error(L, "Mod.change: %s is not in the manifest's sends", name);
  lua_pushnil(L);
  return 1;
}
