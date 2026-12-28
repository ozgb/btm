/* Mod.log (specs/lua.md, section 4.7): the host writes the line. Nothing comes back, so a script can't tell whether it did. */
#include "btm.h"
#include "lauxlib.h"

int mod_log(lua_State *L) {
  size_t n;
  const char *s = luaL_checklstring(L, 1, &n);
  hooks_log(s, (int32_t)n);
  return 0;
}
