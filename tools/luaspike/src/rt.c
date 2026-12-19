/* Lua's error unwinding without wasm exception handling. spike_throw starts an asyncify unwind. spike_try is
 * left out of asyncify's instrumentation (asyncify-removelist), so the unwind stops when it reaches it,
 * like a C++ catch. Nothing is ever rewound: the saved locals are discarded. */
__attribute__((import_module("asyncify"), import_name("start_unwind"))) void asyncify_start_unwind(void *);
__attribute__((import_module("asyncify"), import_name("stop_unwind"))) void asyncify_stop_unwind(void);
void *spike_get_sp(void);
void spike_set_sp(void *);

struct adata { unsigned char *cur, *end; };
/* Holds the locals of every frame between the throw and the try; asyncify traps if it overflows. */
static unsigned char ubuf[1 << 20] __attribute__((aligned(16)));
static struct adata ad;
static volatile int unwinding;

#if defined(SPIKE_NOASYNC)
void spike_throw(void) { __builtin_trap(); }
__attribute__((noinline)) int spike_try(void (*f)(void *, void *), void *L, void *ud) { f(L, ud); return 0; }
#else
__attribute__((noinline)) void spike_throw(void) {
  ad.cur = ubuf;
  ad.end = ubuf + sizeof ubuf;
  unwinding = 1;
  asyncify_start_unwind(&ad);
}

__attribute__((noinline)) int spike_try(void (*f)(void *, void *), void *L, void *ud) {
  void *sp = spike_get_sp();
  f(L, ud);
  if (unwinding) {
    asyncify_stop_unwind();
    unwinding = 0;
    /* The unwound frames never ran their epilogues. */
    spike_set_sp(sp);
    return 1;
  }
  return 0;
}
#endif
