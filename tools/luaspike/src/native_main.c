#include <stdio.h>
#include <time.h>
int spike_init(void); int spike_raise(int, int, int); int spike_err(int); int spike_pcall(int); int spike_cpu(int); const char *spike_det(void);
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }
int main(void) {
  if (spike_init()) { puts("init failed"); return 1; }
  double t; long long c;
  t = now(); c = 0; for (int i = 0; i < 200000; i++) c += spike_raise(1, 64, 0); printf("raise_early %.3f us/raise sum %lld\n", (now() - t) / 200000 * 1e6, c);
  t = now(); c = 0; for (int i = 0; i < 2000; i++) c += spike_raise(0, 1024, 0); printf("loop_c %.2f ns/cand sum %lld\n", (now() - t) / (2000.0 * 1024) * 1e9, c);
  t = now(); c = 0; for (int i = 0; i < 2000; i++) c += spike_raise(0, 1024, 1); printf("loop_t %.2f ns/cand sum %lld\n", (now() - t) / (2000.0 * 1024) * 1e9, c);
  t = now(); c = spike_pcall(200000); printf("pcall_ok %.3f us/call sum %lld\n", (now() - t) / 200000 * 1e6, c);
  t = now(); c = spike_err(100000); printf("pcall_err %.3f us/call sum %lld\n", (now() - t) / 100000 * 1e6, c);
  t = now(); c = 0; for (int i = 0; i < 20; i++) c += spike_cpu(1000000); printf("cpu %.2f ms/run sum %lld\n", (now() - t) / 20 * 1e3, c);
  printf("det %s\n", spike_det());
  const char *spike_test(void); printf("test %s\n", spike_test());
  return 0;
}
