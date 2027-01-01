// test THREADS OUT-DIRECTORY FILE...: gives each file, all that Boogie has sent to one Z3, to a solver, and writes down what it says. With `-` for the directory it only prints what comes on its output.
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "bridge.h"
#if defined(_WIN32)
#include <windows.h>
#include <fcntl.h>
#include <io.h>
#define NOWHERE "NUL"
#define RUNS DWORD WINAPI
typedef HANDLE Thread;
static void start(Thread *t, size_t stack, RUNS (*f)(void *), void *x) { *t = CreateThread(0, stack, f, x, STACK_SIZE_PARAM_IS_A_RESERVATION, 0); }
static void join(Thread t) { WaitForSingleObject(t, INFINITE); CloseHandle(t); }
#else
#include <pthread.h>
#define NOWHERE "/dev/null"
#define RUNS void *
typedef pthread_t Thread;
static void start(Thread *t, size_t stack, RUNS (*f)(void *), void *x) { pthread_attr_t a; pthread_attr_init(&a); pthread_attr_setstacksize(&a, stack); pthread_create(t, &a, f, x); }
static void join(Thread t) { pthread_join(t, 0); }
#endif
/// What the program around it has in runtime/native/machine.c.
uint64_t sd_physical(void) { return 64ull << 30; }
int sd_processors(void) { return 64; }
static char **files; static int many; static const char *dir; static atomic_int next_;
/// Another thread gives the text, as Boogie does.
typedef struct Job { char *s; size_t n; int32_t z; } Job;
static RUNS talk(void *x) {
  Job *j = x; char *s = j->s; uint16_t *w = malloc(2 * j->n + 64); size_t from = 0; int deep = 0; char q = 0;
  // Lines that begin with "(" where no command is open begin a new one.
  for (size_t i = 0; i < j->n; i++) {
    char c = s[i];
    if (q) { if (c == q) q = 0; }
    else if (c == '"' || c == '|') q = c;
    else if (c == ';') { while (i < j->n && s[i] != '\n') i++; if (i < j->n) i--; }
    else if (c == '(') deep++;
    else if (c == ')') deep--;
    else if (c == '\n' && !deep) { for (size_t k = from; k < i; k++) w[k - from] = (uint8_t) s[k]; sdz_say(j->z, w, i - from); from = i + 1; }
  }
  // Then the input ends. Z3 still answers all that has come.
  if (from < j->n) { for (size_t k = from; k < j->n; k++) w[k - from] = (uint8_t) s[k]; sdz_say(j->z, w, j->n - from); }
  sdz_end(j->z, -1); free(w); return 0;
}
static RUNS work(void *x) {
  for (int i; (i = atomic_fetch_add(&next_, 1)) < many;) {
    FILE *f = fopen(files[i], "rb"); fseek(f, 0, SEEK_END); size_t n = ftell(f); rewind(f);
    char *s = malloc(n + 1); n = fread(s, 1, n, f); fclose(f);
    char name[4096]; const char *b = strrchr(files[i], '/'); snprintf(name, sizeof name, "%s/%s", dir, b ? b + 1 : files[i]);
    int print = !strcmp(dir, "-");
    FILE *o = print ? stdout : fopen(name, "wb"); strcat(name, ".err"); FILE *e = fopen(print ? NOWHERE : name, "wb"); int32_t z = sdz_new(); Job job = {s, n, z}; Thread p; start(&p, 1 << 23, talk, &job);
    uint16_t *l = 0; size_t room = 0;
    // What comes on each of the two outputs goes into a file of its own.
    for (int f; (f = sdz_step(z));) {
      size_t m = sdz_line(z, 0);
      if (m >= room) l = realloc(l, 2 * (room = 2 * m + 64));
      sdz_line(z, l);
      for (size_t j = 0; j < m; j++) fputc(l[j], f == 2 ? e : o);
      fputc('\n', f == 2 ? e : o);
    }
    join(p); free(l);
    sdz_free(z); fclose(e); if (!print) fclose(o); free(s);
  }
  (void) x; return 0;
}
/// Of so many pieces of text the first Z3 loses each last one, or jumps out of it. 0: only where that has to be. And it has only so many megabytes, and the second one begins when it has so many.
int sdz_lose, sdz_jump, sdz_room, sdz_ahead, sdz_halt;
int main(int n, char **v) {
  if (getenv("LOSE")) sdz_lose = atoi(getenv("LOSE"));
  if (getenv("JUMP")) sdz_jump = atoi(getenv("JUMP"));
  if (getenv("ROOM")) sdz_room = atoi(getenv("ROOM"));
  if (getenv("AHEAD")) sdz_ahead = atoi(getenv("AHEAD"));
  if (getenv("HALT")) sdz_halt = atoi(getenv("HALT"));
  int t = atoi(v[1]); dir = v[2]; files = v + 3; many = n - 3;
#if defined(_WIN32)
  _setmode(1, _O_BINARY);
#endif
  Thread p[256]; for (int i = 0; i < t; i++) start(p + i, 1 << 30, work, 0);
  for (int i = 0; i < t; i++) join(p[i]);
  if (!strcmp(dir, "-")) return 0;
  size_t c[10]; sdz_counts(c); fprintf(stderr, "%zu copies used, %zu starts, %zu from nothing; %zu saved, %zu MB at the end; %zu times the second one, %zu of them after a trap; %zu began before, and %zu of these were needed; %zu questions ended in the middle\n", c[0], c[1], c[2], c[3], c[4] >> 20, c[5], c[6], c[7], c[8], c[9]);
}
