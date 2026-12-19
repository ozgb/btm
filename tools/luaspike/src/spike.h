/* Force-included into every Lua source file (-include). */
#ifndef SPIKE_H
#define SPIKE_H
/* With noreturn, clang may emit unreachable after a throw, but the asyncify throw returns while unwinding. */
#define l_noret void
/* Stock Lua seeds these from the clock and from addresses; synced scripts need fixed values. */
#define luai_makeseed(L) 0x9e3779b9u
#define l_randomizePivot() 0u
#define lua_getlocaledecpoint() '.'
#define strcoll strcmp
#if defined(SPIKE_WASM)
/* Each nested C call costs several wasm frames: at 150 or more, wasmi's default depth of 1000 traps before Lua's own error. */
#define LUAI_MAXCCALLS 100
#define l_signalT int
void spike_throw(void);
int spike_try(void (*f)(void *, void *), void *L, void *ud);
/* Used only in luaD_rawrunprotected, whose locals are f and ud; luaD_throw sets the status before throwing. */
#define LUAI_THROW(L, c) spike_throw()
#define LUAI_TRY(L, c, a) spike_try((void (*)(void *, void *))f, L, ud)
#define luai_jmpbuf int
#endif
#endif
