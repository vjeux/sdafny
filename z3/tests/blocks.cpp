// Blocks of many sizes, in a random order. Each has a pattern that says which one it is, so two that overlap would show.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef unsigned long long u64; typedef unsigned u32;
static u64 seed = 1;
static u32 rnd() { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return (u32)(seed >> 11); }
// The numbers that `rand` of the GNU library gives. The runtime keeps its own in the same part of the memory as what it knows about blocks.
static u32 ring[31]; static int turn = -1;
static u32 gnu() {
  if (turn < 0) { u64 x = 1; for (int i = 0; i < 31; i++) { ring[i] = (u32)x; x = x * 16807 % 2147483647; } turn = 0; for (int i = 0; i < 310; i++) gnu(); }
  u32 v = ring[(turn + 3) % 31] += ring[turn]; turn = (turn + 1) % 31; return v >> 1;
}
struct B { char *p; u64 n; u32 tag; };
static B b[4096];
static u64 used, most, ops[4];
static u64 size() { u32 k = rnd() % 100; if (k < 50) return rnd() % 200; if (k < 75) return rnd() % 4000; if (k < 90) return rnd() % 60000; if (k < 98) return rnd() % 1000000; return rnd() % 20000000; }
// Both ends and some places between them.
static void fill(B &x) { u64 n = x.n; for (u64 i = 0; i < n; i += i < 64 || i + 64 > n ? 1 : n / 40 + 1) x.p[i] = (char)(x.tag * 31 + i); }
static void fail(const char *s, int i) { printf("WRONG: %s %d\n", s, i); exit(1); }
static void check(B &x, u64 n, u64 was, int i) { for (u64 k = 0; k < n; k += k < 64 || k + 64 > was ? 1 : was / 40 + 1) if (x.p[k] != (char)(x.tag * 31 + k)) fail("content", i); }
int main(int argc, char **argv) {
  int rounds = argc > 1 ? atoi(argv[1]) : 1000000; seed = argc > 2 ? atoi(argv[2]) : 1; int many = argc > 3 ? atoi(argv[3]) : 2000;
  u32 tags = 0; int first = rand(); if (first != 1804289383 || first != (int)gnu()) fail("first random number", first);
  for (int r = 0; r < rounds; r++) {
    if (rnd() % 50 == 0 && rand() != (int)gnu()) fail("random number", r);
    int i = rnd() % many; B &x = b[i];
    if (!x.p) {
      x.n = size(); if (used + x.n > 900000000ull) continue;
      x.p = (char *)malloc(x.n); if (!x.p) fail("full", i);
      if ((u64)x.p % 16) fail("place", i);
      x.tag = ++tags; used += x.n; ops[0]++; fill(x);
    } else if (rnd() % 3 == 0) {
      u64 n = rnd() % 4 ? x.n * 3 / 2 + 1 : size(); if (n == 0) n = 1; if (used - x.n + n > 900000000ull) continue;
      check(x, x.n, x.n, i); u64 was = x.n;
      char *q = (char *)realloc(x.p, n); if (!q) { printf("asked for %llu with %llu used\n", n, used); fail("full", i); }
      ops[q == x.p ? 1 : 2]++; x.p = q; check(x, n < was ? n : was, was, i);
      used += n - was; x.n = n; x.tag = ++tags; fill(x);
    } else { check(x, x.n, x.n, i); free(x.p); used -= x.n; x.p = 0; ops[3]++; }
    if (used > most) most = used;
  }
  for (int i = 0; i < many; i++) if (b[i].p) { check(b[i], b[i].n, b[i].n, i); free(b[i].p); }
  // Tables that grow side by side.
  u64 n[4] = {40000, 50000, 60000, 70000}; char *t[4]; for (int i = 0; i < 4; i++) { t[i] = (char *)malloc(n[i]); memset(t[i], i + 1, n[i]); }
  for (int r = 0; r < 60; r++) { int i = rnd() % 4; if (n[i] > 300000000) continue; void *small = malloc(500); u64 m = n[i] * 3 / 2; t[i] = (char *)realloc(t[i], m); if (!t[i] || t[i][0] != i + 1 || t[i][n[i] - 1] != i + 1) fail("table", i); memset(t[i], i + 1, m); n[i] = m; if (r % 2) free(small); }
  for (int i = 0; i < 4; i++) { for (u64 k = 0; k < n[i]; k++) if (t[i][k] != i + 1) fail("table", i); free(t[i]); }
  printf("right: %llu new, %llu larger in place, %llu moved, %llu free, %llu MB at most\n", ops[0], ops[1], ops[2], ops[3], most >> 20);
}
