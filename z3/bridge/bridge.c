// Z3 as a part of sDafny. All that a Z3 knows lies in one piece of memory with places instead of addresses, so a copy of that piece is another Z3 that goes on from the same point.
//
// Boogie sends a question like this: `(reset)`, options, declarations and axioms, `(push 1)`, the question. Many questions have the same text up to `(push 1)`, where Z3 simplifies the axioms and gives them to its
// solver. Here Z3 reads such a beginning once, and each question gets a copy. That is the same as reading it again: Z3's program begins each question anew, too. Options outlive `(reset)`, so they belong to what is
// compared. A beginning is not kept if Z3 has said something about it, such as a warning, because it has to say that each time.
//
// There are two ports of Z3 here. In the first one a pointer takes 4 bytes, so its data is smaller and faster to go through, but it has only 4 GB. The second one is as large as the official program. The first one notices when it
// cannot do the same as the official one: when its memory is full, or when Z3 asks how much memory it uses. Then the second one begins the question anew, and says all that has not been said yet.
// A step with very long numbers can take minutes, and nobody asks for the time meanwhile. Here such a step ends with the time for its question: see `sdz_stop`.
// When the first one fills up so fast that it will not get to an answer, the second one begins before that, in a thread of its own. Then only a little time is lost: see `soon`.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <setjmp.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include "bridge.h"

// runtime/exports.blood: the memory and its length come first.
void sdz_open(uint8_t *, size_t, uint64_t);
void sdz_begin(uint8_t *, size_t);
int32_t sdz_run(uint8_t *, size_t, uint64_t, uint64_t, int32_t);
// The same in the second one.
void sdw_open(uint8_t *, size_t, uint64_t);
void sdw_begin(uint8_t *, size_t);
int32_t sdw_run(uint8_t *, size_t, uint64_t, uint64_t, int32_t);
void sdw_finish(uint8_t *, size_t);
// Where the code of one of them must not go on, such as a wrong index, Blood ends the call and gives back 0. These say whether that was so in the last call, and what it was.
int32_t z3small_last_trap_code(void); const char *z3small_last_trap_msg(void);
int32_t z3wide_last_trap_code(void); const char *z3wide_last_trap_msg(void);

/// Nothing lies below this place, see mem32.blood. Behind it: where free memory begins and ends, whether the first Z3 has noticed that it is not enough (libc.blood), and where the stack begins (library.blood).
enum { LOW = 16384, TOP = LOW + 96, STACK = LOW + 120, LOST = LOW + 448, END = LOW + 456, PEAK = LOW + 488, SOON = LOW + 504, BEGIN = 1 << 20, EMPTY = 1 << 20 };
/// For locals that need an address.
static const size_t ROOM = 64 << 20;
/// Pointers have 4 bytes, so there are 4 GB, and room behind them for the last object: see mem32.blood.
static const size_t BEHIND = 65536, SMALL = (1ull << 32) + 65536;

/// The port itself cannot go on. That is no answer of Z3, so the whole program ends, like the other parts of sDafny.
static void fails(void);
static _Noreturn void broken(const char *why, size_t n) { fails(); fflush(stdout); fprintf(stderr, "sDafny cannot do this yet: Z3: %.*s\n", (int) n, why); fflush(stderr); _exit(70); }
static void checkWide(void) { if (z3wide_last_trap_code()) { const char *m = z3wide_last_trap_msg(); broken(m, strlen(m)); } }
static _Noreturn void stop(const char *why) { fails(); fflush(stdout); fprintf(stderr, "Z3: %s\n", why); fflush(stderr); _exit(134); }
static void *need(void *p) { if (!p) stop("the system gives no memory"); return p; }

/// Takes the memory of a part away, but not its addresses: who looks there again finds zeros.
static void empty(uint8_t *p, size_t n) {
  const size_t page = (size_t) sysconf(_SC_PAGESIZE);
  uint8_t *from = (uint8_t *) (((size_t) p + page - 1) & -page), *to = (uint8_t *) (((size_t) p + n) & -page);
  if (from >= to) { memset(p, 0, n); return; }
  memset(p, 0, from - p), memset(to, 0, p + n - to);
#if defined(__APPLE__)
  // There `madvise` leaves the old words where they are. New memory in the same place has zeros.
  if (mmap(from, to - from, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED, -1, 0) == MAP_FAILED) stop("the system gives no memory");
#else
  madvise(from, to - from, MADV_DONTNEED);
#endif
}

static int64_t nanos(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000000000ll + t.tv_nsec; }

#ifdef SDZ_TEST
/// For tests: of so many pieces of text the first one loses each last one, or jumps out of it; and it has only so many megabytes.
/// The second one begins when the first one has so many megabytes, whatever else is going on.
/// And each third question ends as if its time were over, when Z3 has looked at the time so often.
extern int sdz_lose, sdz_jump, sdz_room, sdz_ahead, sdz_halt;
static atomic_int runs_;
#define LOSES(n) (n && atomic_fetch_add(&runs_, 1) % n == 0)
#else
#define LOSES(n) false
enum { sdz_room = 0, sdz_ahead = 0 };
#endif

// ---------------------------------------------------------------- texts

typedef struct Text { char *at; size_t n, room; } Text;
static void add(Text *t, const char *s, size_t n) {
  if (!n) return;
  if (t->n + n > t->room) t->at = need(realloc(t->at, t->room = 2 * (t->n + n) + 256));
  memcpy(t->at + t->n, s, n);
  t->n += n;
}
static bool starts(const char *s, size_t n, const char *with) { size_t k = strlen(with); return n >= k && !memcmp(s, with, k); }
static int lines(const char *s, size_t n) { int r = 0; for (const char *e = s + n; (s = memchr(s, '\n', e - s)); s++) r++; return r; }

// ---------------------------------------------------------------- copies

/// What a Z3 knew at some point. The stack is empty then, so it isn't kept.
/// `whole`: it is a complete beginning, and not only what Z3 does before the first declaration.
/// `extra`: so much of `key` are options that were set before the beginning.
typedef struct Copy { bool whole; size_t extra; Text key; uint8_t *low, *high; size_t nlow, nhigh; atomic_int uses; struct Copy *next; size_t age; } Copy;
static pthread_mutex_t gate = PTHREAD_MUTEX_INITIALIZER;
static Copy *copies;
static size_t kept, clock_;
/// Bytes for all copies: a gigabyte, or a part of the memory if there is less than 32.
static size_t most;
static struct { atomic_size_t hits, starts, fresh, saved, wide, traps, ahead, taken, stopped; } count;

/// `todo`: text that has come, and nobody has read it yet. `rest`: the beginning of a command whose end hasn't come. `lines_`: what Z3 has said, each line with the number of its stream in front and its length; `part`: the beginning of a line in each stream, `half`: the last one has ended with \r, so a \n does not end another one.
/// `from` and `since`: what this Z3 has read since it knew nothing: the text of a copy, and the pieces after that, each with its length and its line in front. `told`: how many lines it has said meanwhile.
/// `wide`: the second one works, with `large` as its memory. `skip`: so many lines have been said before.
/// `late`: the time of one of its timers is over (`alarm`, 0 for none), or the one that it has left to end (`end`). Z3 asks for this mark all the time, and the watcher sets it.
/// `plain`: there was something that Boogie does not send by itself, such as another option. A `(reset)` may leave it behind, and it can open files. From then on only the second one works, and it does all by itself, its resets, too.
/// `gone`: it has ended in the middle of something, so nothing is left to do.
/// `eager`: somebody has set an option that Boogie does not set by itself, such as a limit for the memory, and Z3 can end because of it. Then Z3 reads each command before the next one can be written, so whoever writes to one that has ended notices it. Who writes sets this. `busy`: it reads.
/// `stops`: the last piece that it reads is a question, and may end in the middle when its time is over. `stopped`: that has happened, after so many `steps`. `stale`: since then nobody has needed what it knew before that question. Its memory has only a part of something, so it has to read all of that again when somebody needs it.
/// `spoiled`: something has jumped out of the first one. Blood's code does not know that, and a trap after that would never end. So the first one does nothing any more in this thread.
/// `ahead`: the second one reads the same in another thread, as a `Solver` of its own; `began`, `base` and `toldBefore`: when the first one has begun with this piece, how much memory it had, and how many lines it had said.
/// In that other one: `second`; `done`: it has read all; `over`: it has ended meanwhile; `failed`: the port itself cannot go on; `alone`: nobody waits for it any more; `quit`: so it shall end.
/// `full`: what the first one says about its memory, see LOST and SOON.
struct Solver {
  uint8_t *mem, *large; size_t size, largeSize;
  const volatile uint16_t *full;
  Solver *ahead; int64_t began; uint64_t base; size_t toldBefore[2];
  bool second, done, over, failed, alone; atomic_bool quit;
  Text before, options, todo, work, rest, lines_, part[2], key, since; Copy *from; size_t said, told[2], skip[2];
  bool gathers, more, live, spoke, used, wide, spoiled, plain, gone, half[2], eager, busy, stops, stopped, stale; uint64_t steps;
#ifdef SDZ_TEST
  int asked, calls, asks;
#endif
  Copy **like; int many; size_t seen, fed, woken;
  atomic_bool dead, late; int64_t alarm, end; bool ended; int line, at, code; jmp_buf out, in;
  pthread_mutex_t gate; pthread_cond_t came, idle;
};
static _Thread_local Solver *now;
/// Ahead of the first one that is no reason to end the program: that one may still get to an answer. If not, it happens again when somebody needs the second one.
static void fails(void) { if (now && now->second) { now->failed = true; longjmp(now->out, 1); } }

static uint64_t word(Solver *z, size_t at) { uint64_t v; memcpy(&v, z->mem + at, 8); return v; }
static void put(uint8_t *mem, size_t at, uint64_t v) { memcpy(mem + at, &v, 8); }
/// Whether the runtime has its variables where this file thinks, see libc.blood and library.blood.
static void places(const uint8_t *mem) { uint64_t v; memcpy(&v, mem + LOW, 8); if (v != ((uint64_t) TOP | (uint64_t) LOST << 16 | (uint64_t) END << 32 | (uint64_t) PEAK << 48)) stop("bridge.c does not belong to this library"); }
static void unuse(Copy *c) { if (c && atomic_fetch_sub(&c->uses, 1) == 1) { free(c->key.at); munmap(c->low, c->nlow + c->nhigh); free(c); } }
static Copy *find(const Text *key) {
  Copy *r = 0;
  pthread_mutex_lock(&gate);
  for (Copy *c = copies; c && !r; c = c->next) if (c->key.n == key->n && !memcmp(c->key.at, key->at, key->n)) r = c;
  if (r) { atomic_fetch_add(&r->uses, 1); r->age = ++clock_; }
  pthread_mutex_unlock(&gate);
  return r;
}
/// The beginning that comes can still be one of these copies. `seen`: how much of the text has been compared with them.
static void forget(Solver *z) { for (int i = 0; i < z->many; i++) unuse(z->like[i]); free(z->like); z->like = 0, z->many = 0; }
static void hope(Solver *z) {
  forget(z);
  pthread_mutex_lock(&gate);
  int n = 0; for (Copy *c = copies; c; c = c->next) n++;
  z->like = need(malloc((n + 1) * sizeof *z->like));
  for (Copy *c = copies; c; c = c->next) if (c->whole) { atomic_fetch_add(&c->uses, 1); z->like[z->many++] = c; }
  pthread_mutex_unlock(&gate);
  z->seen = 0;
}
static bool hopes(Solver *z, const Text *key) {
  int n = 0;
  for (int i = 0; i < z->many; i++) {
    Copy *c = z->like[i];
    if (c->key.n >= key->n && !memcmp(c->key.at + z->seen, key->at + z->seen, key->n - z->seen)) z->like[n++] = c; else unuse(c);
  }
  z->many = n, z->seen = key->n;
  return n > 0;
}
static void save(Solver *z, const Text *key, size_t extra, bool whole) {
  Copy *c = need(calloc(1, sizeof *c));
  uint64_t stack = word(z, STACK), top = word(z, TOP);
  c->nlow = (stack - ROOM + 4095) & ~4095ull, c->nhigh = top - stack;
  c->low = mmap(0, c->nlow + c->nhigh, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
  if (c->low == MAP_FAILED) { free(c); return; }
  c->high = c->low + c->nlow;
  memcpy(c->low + LOW, z->mem + LOW, c->nlow - LOW);
  memcpy(c->high, z->mem + stack, c->nhigh);
  add(&c->key, key->at, key->n);
  c->whole = whole, c->extra = extra;
  atomic_store(&c->uses, 1);
  pthread_mutex_lock(&gate);
  c->age = ++clock_, c->next = copies, copies = c, kept += c->nlow + c->nhigh;
  atomic_fetch_add(&count.saved, 1);
  // The one that nobody has used for the longest time goes first.
  while (kept > most) {
    Copy **old = 0;
    for (Copy **p = &copies; *p; p = &(*p)->next) if (*p != c && (!old || (*p)->age < (*old)->age)) old = p;
    if (!old) break;
    Copy *o = *old; *old = o->next, kept -= o->nlow + o->nhigh; unuse(o);
  }
  pthread_mutex_unlock(&gate);
}
/// This Z3 is one that has read the text of this copy, or nothing.
static void begins(Solver *z, Copy *c) {
  if (c) atomic_fetch_add(&c->uses, 1);
  unuse(z->from);
  z->from = c, z->since.n = 0, z->told[0] = z->told[1] = z->skip[0] = z->skip[1] = 0;
  if (z->large) munmap(z->large, z->largeSize);
  z->large = 0, z->wide = z->stale = false;
}
/// Whether the first one has lost something: then nothing else that it does counts. Another bit says that its memory is filling up.
static bool isLost(Solver *z) { return word(z, LOST) & 1; }
static void widen(Solver *z);
static void take(Solver *z, Copy *c) {
  begins(z, c);
  if (z->spoiled) { widen(z); return; }
  // What a large question has used goes back to the system.
  uint64_t top, had = z->used ? word(z, TOP) : 0; memcpy(&top, c->low + TOP, 8);
  if (had && word(z, PEAK) > had) had = word(z, PEAK);
  if (had > top + (64 << 20)) empty(z->mem + top, had - top);
  z->used = true;
  uint64_t stack; memcpy(&stack, c->low + STACK, 8);
  memcpy(z->mem + LOW, c->low + LOW, c->nlow - LOW);
  memcpy(z->mem + stack, c->high, c->nhigh);
}

// ---------------------------------------------------------------- a Z3

/// No object lies at the beginning, none between the variables and the stack, and none at the end: where that is used, the program ends.
static void guard(uint8_t *mem, size_t size) {
  mprotect(mem, LOW, PROT_NONE);
  mprotect(mem + BEGIN, EMPTY, PROT_NONE);
  mprotect(mem + size - 2 * BEHIND, BEHIND, PROT_NONE);
#ifdef MADV_DONTDUMP
  // When the program ends with a signal, the system can write its memory to a file, and looks at all of these addresses for that.
  madvise(mem, size, MADV_DONTDUMP);
#endif
}

/// All that the first one knows goes.
static void blank(Solver *z) {
  empty(z->mem + LOW, z->size - LOW);
#if defined(__APPLE__)
  guard(z->mem, z->size); // these places are new, too
#endif
}

/// Z3 writes something: 1 is its output, 2 is for errors. .NET ends a line at each of these: \n, \r, and both together. Gives back how many lines have ended.
static size_t say(Solver *z, int f, const char *s, size_t n) {
  Text *t = &z->part[f == 2]; bool *half = &z->half[f == 2]; size_t r = 0;
  const char *e = s + n;
  while (s < e) {
    if (*half && *s == '\n') { *half = false; s++; continue; }
    *half = false;
    const char *p = s; while (p < e && *p != '\n' && *p != '\r') p++;
    add(t, s, p - s);
    if (p == e) break;
    *half = *p == '\r', s = p + 1, r++;
    char c = (char) f; uint64_t l = t->n;
    add(&z->lines_, &c, 1); add(&z->lines_, (char *) &l, 8); add(&z->lines_, t->at, t->n);
    t->n = 0;
  }
  return r;
}
/// It is over: `(exit)`, or so many errors that Z3 gives up.
static void over(Solver *z, int32_t r) { if (r) { z->code = r - 1; longjmp(z->out, 1); } }
/// The second Z3 reads a piece. The text lies behind all that it uses.
static void readWide(Solver *z, const char *s, size_t n, int line) {
  uint64_t to = z->largeSize - 2 * BEHIND - n, top; memcpy(&top, z->large + TOP, 8);
  if (n > z->largeSize / 4 || to < top + (1 << 20)) stop("the text is too long");
  if (n) memcpy(z->large + to, s, n);
  put(z->large, END, to - BEHIND);
  int32_t r = sdw_run(z->large, z->largeSize, to, n, line);
  if (z->stopped) return;
  checkWide(); over(z, r);
}
/// From so much memory on the first one is asked whether it will do, and after so much more again.
static const uint64_t FIRST = 512 << 20, STEP = 128 << 20;
/// The first one reads it. False: what it has said about this piece does not count.
static bool readSmall(Solver *z, const char *s, size_t n, int line) {
  uint64_t to = z->size - 2 * BEHIND - n;
  if (n > z->size / 4 || to < word(z, TOP) + (1 << 24)) return false;
  if (setjmp(z->in)) {
    // It wanted to end, by itself or because something was missing.
    z->spoiled = true;
    if (isLost(z)) return false;
    longjmp(z->out, 1);
  }
  if (n) memcpy(z->mem + to, s, n);
  put(z->mem, END, to - BEHIND);
  if (sdz_room) put(z->mem, END, word(z, STACK) + ((uint64_t) sdz_room << 20));
  z->began = nanos(), z->base = word(z, TOP);
  put(z->mem, SOON, sdz_ahead ? word(z, STACK) + ((uint64_t) sdz_ahead << 20) : z->base + STEP > FIRST ? z->base + STEP : FIRST);
  if (LOSES(sdz_jump)) put(z->mem, LOST, 1);
  int32_t r = sdz_run(z->mem, z->size, to, n, line);
  if (z3small_last_trap_code()) { if (z->stopped) return true; if (!isLost(z)) atomic_fetch_add(&count.traps, 1); return false; }
  if (isLost(z) || LOSES(sdz_lose)) return false;
  put(z->mem, LOST, 0), put(z->mem, SOON, UINT64_MAX);
  over(z, r);
  return true;
}
/// The second one gets its memory, and reads all that the first one has read since it knew nothing.
static void readAgain(Solver *z) {
  bool stops = z->stops; z->stops = false;
  size_t whole = (size_t) sysconf(_SC_PHYS_PAGES) * (size_t) sysconf(_SC_PAGESIZE);
  z->largeSize = whole / 4 * 3 / BEGIN * BEGIN;
  while ((z->large = mmap(0, z->largeSize, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0)) == MAP_FAILED) if ((z->largeSize = z->largeSize / 2 / BEGIN * BEGIN) < 4 * ROOM) { z->large = 0; stop("the system gives no addresses"); }
  guard(z->large, z->largeSize);
  z->wide = true;
  sdw_open(z->large, z->largeSize, ROOM); checkWide(); places(z->large);
  sdw_begin(z->large, z->largeSize); checkWide();
  Copy *c = z->from;
  if (c && c->extra) readWide(z, c->key.at, c->extra, z->at);
  if (c) readWide(z, c->key.at + c->extra, c->key.n - c->extra, z->at);
  for (size_t i = 0, n; i < z->since.n; i += n) { int line; memcpy(&n, z->since.at + i, 8); memcpy(&line, z->since.at + i + 8, 4); i += 12; z->stops = stops && i + n == z->since.n; readWide(z, z->since.at + i, n, line); }
}
/// The second one takes over. What the first one has said until now does not come again.
static void widen(Solver *z) {
  // The first one gives its memory back.
  blank(z), z->used = false;
  if (z->large) munmap(z->large, z->largeSize);
  z->large = 0, z->stale = false;
  z->skip[0] = z->told[0], z->skip[1] = z->told[1];
  atomic_fetch_add(&count.wide, 1);
  readAgain(z);
}

// ---------------------------------------------------------------- the second one ahead of time

static void watched(Solver *z);
static void number(Solver *z);
/// How many threads work on a question.
static atomic_int busy_;
/// How many of those that were ahead have ended, or belong to nobody any more.
static atomic_size_t ahead_;
/// Nobody needs this one any more. Its head stays, like all others.
static void release(Solver *s) {
  begins(s, 0);
  pthread_mutex_lock(&gate); s->mem = 0; pthread_mutex_unlock(&gate);
  free(s->since.at); free(s->lines_.at); free(s->part[0].at); free(s->part[1].at);
  Text none = {0}; s->since = s->lines_ = s->part[0] = s->part[1] = none;
}
static void *reads(void *x) {
  Solver *s = now = x;
  if (!setjmp(s->out)) readAgain(s); else s->over = true;
  atomic_fetch_sub(&busy_, 1);
  pthread_mutex_lock(&s->gate);
  s->done = true; bool alone = s->alone;
  pthread_cond_signal(&s->idle);
  pthread_mutex_unlock(&s->gate);
  if (alone) release(s);
  return 0;
}
/// The first one has passed one of the marks. If it goes on at this pace, will it be full before its time is over? Then the second one begins now. Only while there are processors and memory that nobody else needs: the first one may still find an answer.
static void soon(Solver *z) {
  uint64_t top = word(z, TOP); int64_t t = nanos(), left = z->alarm && z->alarm - t < 60000000000ll ? z->alarm - t : 60000000000ll;
  double more = (double) (top > z->base ? top - z->base : 0) / (t - z->began + 1) * (left > 0 ? left : 0);
  static long processors, pages; if (!processors) pages = sysconf(_SC_PHYS_PAGES) / 4096 * sysconf(_SC_PAGESIZE) / 4096, processors = sysconf(_SC_NPROCESSORS_ONLN);
  bool free_ = atomic_load(&busy_) < processors && ((uint64_t) pages << 24) >= (uint64_t) (12 + 12 * (atomic_load(&count.ahead) - atomic_load(&ahead_))) << 30;
  if (!sdz_ahead && (!free_ || top + more < 3.6 * (1ull << 30))) { put(z->mem, SOON, top + STEP); return; }
  Solver *s = calloc(1, sizeof *s);
  if (!s) return;
  static const uint16_t no; static uint8_t some;
  s->second = true, s->mem = &some, s->full = &no, s->at = z->at, s->stops = z->stops;
  for (int f = 0; f < 2; f++) s->told[f] = s->skip[f] = z->toldBefore[f];
  add(&s->since, z->since.at, z->since.n);
  if ((s->from = z->from)) atomic_fetch_add(&s->from->uses, 1);
  pthread_mutex_init(&s->gate, 0); pthread_cond_init(&s->idle, 0);
  pthread_mutex_lock(&gate); s->end = z->end, s->ended = z->ended, z->ahead = s; number(s); pthread_mutex_unlock(&gate);
  // Its stack is as large as that of the threads that sDafny makes for a Z3, and no signal of the program shall come to it.
  pthread_attr_t a; pthread_attr_init(&a); pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED); pthread_attr_setstacksize(&a, 256 << 20);
  sigset_t all, had; sigfillset(&all); pthread_sigmask(SIG_SETMASK, &all, &had);
  pthread_t p; atomic_fetch_add(&busy_, 1); atomic_fetch_add(&count.ahead, 1);
  bool runs = !pthread_create(&p, &a, reads, s);
  pthread_sigmask(SIG_SETMASK, &had, 0); pthread_attr_destroy(&a);
  if (!runs) { atomic_fetch_sub(&busy_, 1); atomic_fetch_add(&ahead_, 1); pthread_mutex_lock(&gate); z->ahead = 0; pthread_mutex_unlock(&gate); release(s); }
}
/// The first one has an answer, or has ended.
static void leave(Solver *z) {
  Solver *s = z->ahead;
  if (!s) return;
  pthread_mutex_lock(&gate); z->ahead = 0; pthread_mutex_unlock(&gate);
  atomic_fetch_add(&ahead_, 1);
  pthread_mutex_lock(&s->gate); s->alone = true; bool done = s->done; pthread_mutex_unlock(&s->gate);
  if (done) { release(s); return; }
  atomic_store(&s->quit, true); atomic_store(&s->late, true);
}
/// The first one is full, and the second one has begun before: what that one finds counts. False: there is none, or it could not go on.
static bool takes(Solver *z) {
  Solver *s = z->ahead;
  if (!s) return false;
  blank(z), z->used = false;
  pthread_mutex_lock(&s->gate); while (!s->done) pthread_cond_wait(&s->idle, &s->gate); pthread_mutex_unlock(&s->gate);
  pthread_mutex_lock(&gate); z->ahead = 0; pthread_mutex_unlock(&gate);
  atomic_fetch_add(&ahead_, 1);
  if (s->failed) { release(s); return false; }
  atomic_fetch_add(&count.wide, 1); atomic_fetch_add(&count.taken, 1);
  z->large = s->large, z->largeSize = s->largeSize, s->large = 0, z->wide = true;
  add(&z->lines_, s->lines_.at, s->lines_.n);
  for (int f = 0; f < 2; f++) { Text t = z->part[f]; z->part[f] = s->part[f], s->part[f] = t, z->half[f] = s->half[f], z->told[f] = s->told[f], z->skip[f] = s->skip[f]; }
  z->spoke |= s->spoke, z->code = s->code, z->gone = s->gone, z->stopped = s->stopped, z->steps = s->steps;
  bool over = s->over;
  release(s);
  if (over) longjmp(z->out, 1);
  return true;
}
static const char *begin(const char *s, const char *e);
static bool isKnown(const char *s, size_t n);
static bool is(const char *s, size_t n, const char *what) { return n == strlen(what) && !memcmp(s, what, n); }
/// What Boogie wants to know after a question whose time was over. False: this needs what Z3 knew before that question.
static bool answers(Solver *z, const char *s, size_t n, int line) {
  const char *p = begin(s, s + n); size_t k = s + n - p; char t[64]; int m = 0;
  if (is(p, k, "(get-info :reason-unknown)")) m = snprintf(t, sizeof t, "(:reason-unknown \"canceled\")\n");
  else if (is(p, k, "(get-info :rlimit)")) m = snprintf(t, sizeof t, "(:rlimit %llu)\n", (unsigned long long) z->steps);
  else if (is(p, k, "(get-info :name)")) m = snprintf(t, sizeof t, "(:name \"Z3\")\n");
  // Whoever needs that reads these two first.
  else if (is(p, k, "(pop 1)") || isKnown(p, k)) { add(&z->since, (char *) &n, 8); add(&z->since, (char *) &line, 4); add(&z->since, s, n); }
  else return !k;
  if (m) say(z, 1, t, m);
  return true;
}
/// Lets Z3 read a text of whole commands.
static void run(Solver *z, const char *s, size_t n) {
  int line = z->line;
  z->line += lines(s, n);
  if (z->stale) { if (answers(z, s, n, line)) return; widen(z); }
  size_t since = z->since.n, said = z->lines_.n, told[2] = {z->told[0], z->told[1]}; bool spoke = z->spoke;
  add(&z->since, (char *) &n, 8); add(&z->since, (char *) &line, 4); add(&z->since, s, n);
  const char *p = begin(s, s + n); z->stops = !z->plain && is(p, s + n - p, "(check-sat)");
  z->toldBefore[0] = told[0], z->toldBefore[1] = told[1];
#ifdef SDZ_TEST
  // Each third question ends after so many looks at the time.
  if (z->stops) z->asked = !sdz_halt || z->asks++ % 3, z->calls = 0;
#endif
  if (z->wide) readWide(z, s, n, line);
  else if (readSmall(z, s, n, line)) leave(z);
  else {
    // Lines of this piece go, and so does the beginning of a line from earlier: the second one says it again.
    z->lines_.n = said, z->spoke = spoke;
    for (int f = 0; f < 2; f++) z->told[f] = told[f], z->part[f].n = 0, z->half[f] = false;
    if (!takes(z)) widen(z);
  }
  z->stops = false;
  if (!z->stopped) return;
  // Its time was over in the middle of something long. From now on it knows what it knew before the question.
  static const char unknown[] = "unknown\n";
  z->stopped = false, z->stale = true, z->since.n = since, z->told[0] = told[0], z->told[1] = told[1];
  atomic_fetch_add(&count.stopped, 1);
  say(z, 1, unknown, sizeof unknown - 1);
}
/// A Z3 that knows nothing. Its memory has to hold only zeros.
static void fresh(Solver *z) {
  begins(z, 0);
  if (z->spoiled) { widen(z); return; }
  if (z->used) blank(z);
  z->used = true;
  if (setjmp(z->in)) stop("it ends before it has read anything");
  sdz_open(z->mem, z->size, ROOM);
  if (!z3small_last_trap_code()) { places(z->mem); sdz_begin(z->mem, z->size); }
  if (z3small_last_trap_code()) { const char *m = z3small_last_trap_msg(); broken(m, strlen(m)); }
}

/// Length of the first command there, with what stands before it. Texts, quoted names and comments are what Z3's scanner takes for them. 0: its end has not come yet.
static size_t command(const char *s, size_t n) {
  size_t i = 0; int deep = 0;
  while (i < n) {
    char c = s[i++];
    if (c == ';') { while (i < n && s[i] != '\n') i++; }
    else if (c == '"') { while (i < n && s[i] != '"') i++; if (i++ >= n) return 0; }
    else if (c == '|') { bool escape = false; while (i < n && (s[i] != '|' || escape)) escape = s[i++] == '\\'; if (i++ >= n) return 0; }
    else if (c == '#' && i < n && s[i] == '|') { const char *e = memmem(s + i + 1, n - i - 1, "|#", 2); if (!e) return 0; i = e + 2 - s; }
    else if (c == '(') deep++;
    else if (c == ')' && deep && --deep == 0) return i;
  }
  return 0;
}
/// Where the command itself begins, or the end if only comments and space are left. Z3 looks at what comes behind a command before some of them count, so a letter there that begins no command can undo the one before. Boogie never sends such a thing, and here it is a gap.
static const char *begin(const char *s, const char *e) {
  for (;;) {
    while (s < e && (*s == '\n' || *s == '\r' || *s == ' ' || *s == '\t')) s++;
    if (s < e && *s == ';') while (s < e && *s != '\n') s++;
    else if (e - s > 1 && *s == '#' && s[1] == '|') { const char *k = memmem(s + 2, e - s - 2, "|#", 2); s = k ? k + 2 : e; }
    else break;
  }
  if (s < e && *s != '(') { static const char why[] = "something stands between two commands"; broken(why, sizeof why - 1); }
  return s;
}
/// How much of a beginning only sets options, and with `first` the command after that, too.
static size_t head(const Text *t, bool first) {
  size_t i = 0;
  for (size_t k; (k = command(t->at + i, t->n - i)); i += k) { const char *p = begin(t->at + i, t->at + i + k); if (!starts(p, t->at + i + k - p, "(set-")) return first ? i + k : i; }
  return i;
}
/// The options that are set when the beginning is read, but those that it sets itself; or the time limit alone. That one only counts while Z3 works: what it knows is the same with every limit that it does not reach.
static void rest(const Text *options, const Text *begin, Text *to, bool own) {
  size_t h = head(begin, false);
  for (size_t i = 0; i < options->n;) {
    const char *s = options->at + i; size_t n = (const char *) memchr(s, '\n', options->n - i) - s + 1, name = 0;
    while (s[13 + name] != ' ') name++;
    bool q = starts(s, n, "(set-option :timeout ");
    if (own ? q : !q && !memmem(begin->at, h, s, 14 + name)) add(to, s, n);
    i += n;
  }
}
/// The options that hold while the beginning is read, and what has come of it.
static void keyOf(Solver *z, Text *key, size_t *extra) { rest(&z->options, &z->before, key, false); *extra = key->n; add(key, z->before.at, z->before.n); }
/// Z3 begins to read the beginning: no copy has it. Up to its first declaration Z3 only sets itself up, and that part is nearly always the same.
static void live(Solver *z) {
  Text key = {0}, first = {0}; size_t extra, i = head(&z->before, true); const char *s = z->before.at;
  keyOf(z, &key, &extra);
  add(&first, key.at, extra + i);
  int line = z->at; z->spoke = false, z->line = line;
  Copy *c = find(&first);
  if (c) { take(z, c); unuse(c); z->line += lines(s, i); atomic_fetch_add(&count.starts, 1); }
  else {
    fresh(z);
    if (extra) { run(z, key.at, extra); z->line = line; }
    run(z, s, i);
    if (!z->spoke && !z->wide) save(z, &first, extra, false);
    atomic_fetch_add(&count.fresh, 1);
  }
  z->live = true, z->fed = i;
  free(key.at), free(first.at);
  forget(z);
}
/// Reads what has come since.
static void feed(Solver *z) { if (z->fed < z->before.n) { size_t from = z->fed; z->fed = z->before.n; run(z, z->before.at + from, z->fed - from); } }
/// Keeps the last value of each option, in the order in which they were set.
static void note(Solver *z, const char *s, size_t n) {
  size_t name = 13; while (name < n && s[name] != ' ') name++;
  for (size_t i = 0; i < z->options.n;) {
    char *o = z->options.at + i; size_t k = (char *) memchr(o, '\n', z->options.n - i) - o + 1;
    if (k > name && !memcmp(o, s, name + 1)) { memmove(o, o + k, z->options.n - i - k); z->options.n -= k; break; }
    i += k;
  }
  add(&z->options, s, n); add(&z->options, "\n", 1);
}
static void options(Solver *z, const char *s, size_t n) {
  for (size_t i = 0, k; (k = command(s + i, n - i)); i += k) { const char *p = begin(s + i, s + i + k); if (starts(p, s + i + k - p, "(set-option :")) note(z, p, s + i + k - p); }
}
/// The beginning is complete: the memory gets what Z3 knows behind it. Its options hold for the next one, too.
static void ready(Solver *z, bool keep) {
  Text key = {0}, set = {0}; size_t extra; Copy *c = 0;
  keyOf(z, &key, &extra);
  if (!z->live && (c = find(&key))) { take(z, c); unuse(c); atomic_fetch_add(&count.hits, 1); }
  else {
    if (!z->live) live(z);
    feed(z);
    if (keep && !z->spoke && !z->wide) save(z, &key, extra, true);
  }
  z->line = z->at;
  rest(&z->options, &z->before, &set, true);
  if (set.n) run(z, set.at, set.n);
  z->line = z->at + lines(z->before.at, z->before.n);
  options(z, z->before.at, z->before.n);
  free(key.at), free(set.at);
  forget(z);
  z->gathers = z->more = z->live = false, z->before.n = z->key.n = 0;
}
/// The options that Boogie and Dafny set, `b` for those that are true or false and `n` for numbers. Another one can be wrong, or change more than its name says.
static const char *const known[] = {"bprint-success", "bproduce-models", "bauto_config", "btype_check", "bsmt.delay_units", "bsmt.mbqi", "bsmt.arith.nl", "bmodel_evaluator.completion", "bmodel.completion", "bmodel.compact", "bmodel.v2", "bpp.bv_literals",
  "nsmt.qi.eager_threshold", "nsmt.case_split", "nsmt.arith.solver", "nsmt.random_seed", "nsat.random_seed", "ntimeout", "nrlimit", 0};
static bool isKnown(const char *s, size_t n) {
  if (starts(s, n, "(set-info :smt-lib-version 2.6)") || starts(s, n, "(set-info :category \"industrial\")")) return true;
  if (!starts(s, n, "(set-option :")) return false;
  s += 13, n -= 13;
  for (int i = 0; known[i]; i++) {
    size_t k = strlen(known[i] + 1);
    if (n < k + 3 || memcmp(s, known[i] + 1, k) || s[k] != ' ') continue;
    const char *v = s + k + 1; size_t m = n - k - 2;
    if (v[m] != ')') return false;
    // Then Z3 says something about each command.
    if (!i) return m == 5 && !memcmp(v, "false", 5);
    if (known[i][0] == 'b') return (m == 4 && !memcmp(v, "true", 4)) || (m == 5 && !memcmp(v, "false", 5));
    for (size_t d = 0; d < m; d++) if (v[d] < '0' || v[d] > '9') return false;
    return m < 10;
  }
  return false;
}
/// Whether this is a command that a `(reset)` leaves no trace of.
static bool isUsual(const char *s, size_t n) {
  static const char *const all[] = {"(push ", "(pop ", "(check-sat", "(get-", "(echo ", "(apply ", 0};
  for (int i = 0; all[i]; i++) if (starts(s, n, all[i])) return true;
  return false;
}
/// One command with what stands before it.
static void one(Solver *z, const char *s, size_t n) {
  const char *p = begin(s, s + n); size_t k = s + n - p;
  if (z->plain) { run(z, s, n); return; }
  if (k == 7 && starts(p, k, "(reset)")) {
    // Declarations that no question has followed: Z3 may still have something to say about them.
    if (z->gathers && z->more) ready(z, false);
    else if (z->gathers) options(z, z->before.at, z->before.n), z->line += lines(z->before.at, z->before.n);
    z->gathers = true, z->more = false, z->before.n = z->key.n = 0, z->line += lines(s, n), z->at = z->line;
    return;
  }
  bool quiet = isKnown(p, k), tells = starts(p, k, "(declare-") || starts(p, k, "(define-") || starts(p, k, "(assert "), push = k == 8 && starts(p, k, "(push 1)");
  if (!quiet && !tells && !isUsual(p, k)) { if (z->gathers) ready(z, false); z->plain = true; if (!z->wide) widen(z); run(z, s, n); return; }
  if (!z->gathers) { options(z, s, n); run(z, s, n); return; }
  // Boogie asks this to see whether Z3 is there, always behind `(reset)`, too. It changes nothing.
  if (k == 16 && starts(p, k, "(get-info :name)") && !z->more) { static const char name[] = "(:name \"Z3\")\n"; add(&z->before, s, p - s); z->key.n = 0; say(z, 1, name, sizeof name - 1); return; }
  add(&z->before, s, n);
  z->more |= !quiet;
  if (!z->live) {
    // The text to compare grows with each command. Only an option can change what stands in front of it.
    if (quiet) z->key.n = 0;
    else if (tells) {
      if (z->key.n) add(&z->key, s, n);
      else { size_t extra; keyOf(z, &z->key, &extra); hope(z); }
      if (!hopes(z, &z->key)) live(z);
    }
  }
  if (!quiet && !tells) ready(z, push);
}
/// More text, as it comes. A command begins in one piece and can end in a later one. What stands between two commands goes to Z3 with the second one, so its scanner sees each letter.
static void read_(Solver *z, const char *s, size_t n) {
  if (z->rest.n) { add(&z->rest, s, n); s = z->rest.at, n = z->rest.n; }
  size_t i = 0;
  for (size_t k; (k = command(s + i, n - i)); i += k) one(z, s + i, k);
  if (z->rest.n) { memmove(z->rest.at, z->rest.at + i, n - i); z->rest.n = n - i; } else add(&z->rest, s + i, n - i);
  if (z->live) feed(z);
}
/// Nothing comes any more. Z3 may still have something to say about what it has not read yet, or about a command without an end.
static void last(Solver *z) {
  bool some = begin(z->rest.at, z->rest.at + z->rest.n) < z->rest.at + z->rest.n;
  if (z->gathers && (z->more || some)) ready(z, false);
  if (some) run(z, z->rest.at, z->rest.n);
}

/// All of them, by their numbers. Those that have ended keep theirs.
static Solver **all_[1024];
static int many;
static Solver *at(int32_t n) { return all_[n >> 10][n & 1023]; }
/// Whoever calls this holds `gate`.
static void number(Solver *z) {
  int n = ++many;
  if (n >> 20) { now = 0; stop("too many of them"); }
  if (!all_[n >> 10]) all_[n >> 10] = need(calloc(1024, sizeof(Solver *)));
  all_[n >> 10][n & 1023] = z;
}

/// One thread looks at the clock for all of them. It sleeps until the first time that one of them has given.
static pthread_cond_t sooner; static int64_t wakes; static bool watches;
static int64_t due(const Solver *z) { int64_t e = z->ended ? z->end : INT64_MAX; return z->alarm && z->alarm < e ? z->alarm : e; }
static void *watch(void *none) {
  pthread_mutex_lock(&gate);
  for (;;) {
    int64_t t = nanos(); wakes = INT64_MAX;
    for (int i = 1; i <= many; i++) {
      Solver *z = at(i); int64_t d;
      if (!z->mem || atomic_load(&z->late) || (d = due(z)) == INT64_MAX) continue;
      if (d <= t) atomic_store(&z->late, true); else if (d < wakes) wakes = d;
    }
    if (wakes == INT64_MAX) { pthread_cond_wait(&sooner, &gate); continue; }
#if defined(__APPLE__)
    // Its conditions only know the time of day, or how long to wait.
    int64_t n = wakes - t; struct timespec s = {n / 1000000000, n % 1000000000};
    pthread_cond_timedwait_relative_np(&sooner, &gate, &s);
#else
    struct timespec s = {wakes / 1000000000, wakes % 1000000000};
    pthread_cond_timedwait(&sooner, &gate, &s);
#endif
  }
  return none;
}
/// This one has a new time. Whoever calls this holds `gate`.
static void watched(Solver *z) {
  int64_t d = due(z);
  if (d == INT64_MAX) return;
  if (d <= nanos()) { atomic_store(&z->late, true); return; }
  if (watches) { if (d < wakes) pthread_cond_signal(&sooner); return; }
  watches = true;
  pthread_condattr_t c; pthread_condattr_init(&c);
#if !defined(__APPLE__)
  pthread_condattr_setclock(&c, CLOCK_MONOTONIC);
#endif
  pthread_cond_init(&sooner, &c);
  pthread_attr_t a; pthread_attr_init(&a); pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED); pthread_attr_setstacksize(&a, 1 << 18);
  // No signal of the program shall come to it.
  sigset_t all, had; sigfillset(&all); pthread_sigmask(SIG_SETMASK, &all, &had);
  pthread_t p; if (pthread_create(&p, &a, watch, 0)) stop("the system gives no thread");
  pthread_sigmask(SIG_SETMASK, &had, 0);
}

int32_t sdz_new(void) {
  Solver *z = need(calloc(1, sizeof *z));
  size_t whole = (size_t) sysconf(_SC_PHYS_PAGES) * (size_t) sysconf(_SC_PAGESIZE);
  pthread_mutex_lock(&gate); if (!most) most = whole / 32 < 1ull << 30 ? whole / 32 : 1ull << 30; pthread_mutex_unlock(&gate);
  z->size = SMALL;
  if ((z->mem = mmap(0, z->size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0)) == MAP_FAILED) stop("the system gives no addresses");
  guard(z->mem, z->size);
  z->gathers = true, z->line = z->at = 1;
  pthread_mutex_init(&z->gate, 0); pthread_cond_init(&z->came, 0); pthread_cond_init(&z->idle, 0);
  z->full = (uint16_t *) (z->mem + LOST);
  pthread_mutex_lock(&gate); number(z); int n = many; pthread_mutex_unlock(&gate);
  return n;
}
/// Whether the lines at the beginning set an option that Boogie does not set by itself.
static bool unusual(const char *s, const char *e) {
  while (starts(s, e - s, "(set-")) { const char *l = memchr(s, '\n', e - s); if (!l) l = e; if (!isKnown(s, l - s)) return true; s = l < e ? l + 1 : e; }
  return false;
}
/// The number of a piece in front of it: its length. 0: it has ended, and reads nothing any more. 2: whoever writes has to call `sdz_wait` now.
static int32_t bring(Solver *z, const uint16_t *s, uint64_t n) {
  pthread_mutex_lock(&z->gate);
  Text *t = &z->todo;
  bool wake = true, reads = !atomic_load(&z->dead), quiet = false;
  if (reads) {
    size_t from = t->n, k = 0; add(t, (const char *) &k, 8);
    if (t->n + 3 * n + 1 > t->room) t->at = need(realloc(t->at, t->room = 2 * (t->n + 3 * n) + 256));
    char *o = t->at + t->n;
    for (uint64_t i = 0; i < n; i++) {
      uint32_t c = s[i];
      if (c < 0x80) { *o++ = c; continue; }
      if (c >= 0xd800 && c < 0xe000) { if (c < 0xdc00 && i + 1 < n && s[i + 1] >= 0xdc00 && s[i + 1] < 0xe000) c = 0x10000 + ((c - 0xd800) << 10) + (s[++i] - 0xdc00); else c = 0xfffd; }
      if (c < 0x800) *o++ = 0xc0 | c >> 6; else { if (c < 0x10000) *o++ = 0xe0 | c >> 12; else { *o++ = 0xf0 | c >> 18; *o++ = 0x80 | (c >> 12 & 63); } *o++ = 0x80 | (c >> 6 & 63); }
      *o++ = 0x80 | (c & 63);
    }
    *o++ = '\n';
    t->n = o - t->at, k = t->n - from - 8; memcpy(t->at + from, &k, 8);
    // Whoever only declares something expects no answer: that can wait for what comes next.
    const char *c = t->at + from + 8;
    quiet = starts(c, k, "(declare-") || starts(c, k, "(assert ") || starts(c, k, "(set-") || starts(c, k, "\n") || starts(c, k, ";");
    if (!z->eager && unusual(c, c + k)) z->eager = true;
    wake = !quiet || z->eager || t->n > z->woken + 16384;
  }
  if (wake) { z->woken = t->n; pthread_cond_signal(&z->came); }
  int32_t r = !reads ? 0 : quiet && z->eager ? 2 : 1;
  pthread_mutex_unlock(&z->gate);
  return r;
}
int32_t sdz_say(int32_t z, const uint16_t *s, uint64_t n) { return bring(at(z), s, n); }
/// Waits until it has read all that has come, or has ended.
void sdz_wait(int32_t a) { Solver *z = at(a); pthread_mutex_lock(&z->gate); while (!atomic_load(&z->dead) && (z->busy || z->todo.n)) pthread_cond_wait(&z->idle, &z->gate); pthread_mutex_unlock(&z->gate); }
/// The end of a pipe that nobody reads.
int32_t sdz_broken(void) {
  int f[2];
#if defined(__APPLE__)
  if (pipe(f)) return -1;
  fcntl(f[1], F_SETFD, FD_CLOEXEC);
#else
  if (pipe2(f, O_CLOEXEC)) return -1;
#endif
  close(f[0]);
  return f[1];
}
/// Nothing comes any more. It may still work for so many milliseconds, or as long as it needs if that is negative.
void sdz_end(int32_t a, int64_t ms) {
  Solver *z = at(a);
  pthread_mutex_lock(&z->gate);
  pthread_mutex_lock(&gate);
  z->end = ms < 0 ? INT64_MAX : nanos() + ms * 1000000, z->ended = true;
  watched(z);
  if (z->ahead) z->ahead->end = z->end, z->ahead->ended = true, watched(z->ahead);
  pthread_mutex_unlock(&gate);
  pthread_cond_signal(&z->came);
  pthread_mutex_unlock(&z->gate);
}

/// Works until there is a line to read: 1 for one of its output, 2 for one of errors, 0 if it has ended.
int32_t sdz_step(int32_t a) {
  Solver *z = at(a);
  now = z;
  for (;;) {
    if (z->said < z->lines_.n) return z->lines_.at[z->said];
    z->said = z->lines_.n = 0;
    if (z->dead) return 0;
    pthread_mutex_lock(&z->gate);
    while (!z->woken && !z->ended) pthread_cond_wait(&z->came, &z->gate);
    bool all = !z->todo.n;
    Text t = z->work; z->work = z->todo, z->todo = t, z->todo.n = 0, z->woken = 0, z->busy = true;
    pthread_mutex_unlock(&z->gate);
    atomic_fetch_add(&busy_, 1);
    // Only this Z3 ends when it calls `exit`, as a program of its own would.
    if (!setjmp(z->out)) { if (all) last(z); for (size_t i = 0, k; i < z->work.n; i += k) { memcpy(&k, z->work.at + i, 8); i += 8; read_(z, z->work.at + i, k); } }
    else all = true;
    // At its end Z3's program takes everything apart, and that can still write something into a file. Nobody notices it if there is none.
    if (all && z->plain && z->wide && !z->gone && !setjmp(z->out)) { sdw_finish(z->large, z->largeSize); checkWide(); }
    leave(z);
    atomic_fetch_sub(&busy_, 1);
    pthread_mutex_lock(&z->gate);
    if (all) z->dead = true;
    z->busy = false; pthread_cond_broadcast(&z->idle);
    pthread_mutex_unlock(&z->gate);
    z->work.n = 0;
    if (z->dead) for (int f = 0; f < 2; f++) if (z->part[f].n) say(z, f + 1, "\n", 1);
  }
}
/// The letter there, and how many bytes it has. What is no letter counts as U+FFFD, as in .NET: each part that could have become one is one.
static uint32_t letter(const uint8_t *s, const uint8_t *e, int *k) {
  uint32_t c = *s; *k = 1;
  if (c < 0x80) return c;
  int more = c >= 0xc2 && c < 0xe0 ? 1 : c >= 0xe0 && c < 0xf0 ? 2 : c >= 0xf0 && c < 0xf5 ? 3 : 0;
  uint32_t low = c == 0xe0 ? 0xa0 : c == 0xf0 ? 0x90 : 0x80, high = c == 0xed ? 0x9f : c == 0xf4 ? 0x8f : 0xbf, v = c & (0x3f >> more);
  if (!more) return 0xfffd;
  for (int i = 1; i <= more; i++, low = 0x80, high = 0xbf) { if (s + i >= e || s[i] < low || s[i] > high) return 0xfffd; v = v << 6 | (s[i] & 63); *k = i + 1; }
  return v;
}
/// How many letters of UTF-16 the line has. With `to` it goes there, and the next one is there to read.
uint64_t sdz_line(int32_t a, uint16_t *to) {
  Solver *z = at(a);
  uint64_t n, r = 0; memcpy(&n, z->lines_.at + z->said + 1, 8);
  const uint8_t *s = (uint8_t *) z->lines_.at + z->said + 9, *e = s + n;
  for (int k; s < e; s += k) { uint32_t c = letter(s, e, &k); if (c < 0x10000) { if (to) to[r] = c; r++; } else { if (to) to[r] = 0xd800 + ((c - 0x10000) >> 10), to[r + 1] = 0xdc00 + (c & 0x3ff); r += 2; } }
  if (to) z->said += 9 + n;
  return r;
}
/// It has ended. Somebody can still say something to it, and that gets lost, so its head stays.
void sdz_free(int32_t a) {
  Solver *z = at(a);
  pthread_mutex_lock(&z->gate);
  leave(z); forget(z); begins(z, 0);
  pthread_mutex_lock(&gate); uint8_t *mem = z->mem; z->mem = 0; pthread_mutex_unlock(&gate);
  munmap(mem, z->size); free(z->since.at); free(z->rest.at); free(z->before.at); free(z->options.at); free(z->todo.at); free(z->work.at); free(z->lines_.at); free(z->part[0].at); free(z->part[1].at); free(z->key.at);
  Text none = {0}; z->before = z->options = z->todo = z->work = z->lines_ = z->part[0] = z->part[1] = z->key = z->since = z->rest = none;
  pthread_mutex_unlock(&z->gate);
}
/// What it has given back at its end.
int32_t sdz_code(int32_t a) { return at(a)->code; }
void sdz_counts(size_t *to) { to[0] = count.hits, to[1] = count.starts, to[2] = count.fresh, to[3] = count.saved, to[4] = kept, to[5] = count.wide, to[6] = count.traps, to[7] = count.ahead, to[8] = count.taken, to[9] = count.stopped; }

// ---------------------------------------------------------------- what Z3 asks the system for

int64_t sdz_write(int32_t fd, const uint8_t *s, size_t n) {
  // A file that an option has opened, such as `trace`.
  if (fd != 1 && fd != 2) return write(fd, s, n);
  Solver *z = now; bool e = fd == 2; const char *p = (const char *) s, *end = p + n;
  z->spoke = true;
  while (z->skip[e] && p < end) {
    if (z->half[e] && *p == '\n') { z->half[e] = false; p++; continue; }
    z->half[e] = false;
    while (p < end && *p != '\n' && *p != '\r') p++;
    if (p < end) z->half[e] = *p++ == '\r', z->skip[e]--;
  }
  z->told[e] += say(z, fd, p, end - p);
  return (int64_t) n;
}
int64_t sdz_read(int32_t fd, uint8_t *to, size_t n) { return read(fd, to, n); }
/// Linux's numbers for clocks: the time of day is 0, the one that always goes on 1, and the processor time of the program 2. Its times are compared with those of `nanos`, so it has to be the same clock.
int32_t sdz_clock(int32_t id, struct timespec *t) { return clock_gettime(id == 1 ? CLOCK_MONOTONIC : id == 2 ? CLOCK_PROCESS_CPUTIME_ID : CLOCK_REALTIME, t); }
/// A file, with the numbers that Linux has for what shall happen with it.
int32_t sdz_file(const char *path, int32_t f, uint32_t mode) { return open(path, (f & 3) | (f & 0x40 ? O_CREAT : 0) | (f & 0x80 ? O_EXCL : 0) | (f & 0x200 ? O_TRUNC : 0) | (f & 0x400 ? O_APPEND : 0), (mode_t) mode); }
/// The first Z3 has noticed that it cannot answer: then nothing else that it does counts.
static void lost(void) { if (!now->wide && isLost(now)) longjmp(now->in, 1); }
/// Whether there is something to look at. LOST counts, too: there the first Z3 has noticed that it cannot answer, or that its memory is filling up.
bool sdz_late(void) {
  Solver *z = now;
#ifdef SDZ_TEST
  if (sdz_halt && z->stops && !z->asked && ++z->calls >= sdz_halt) return true;
#endif
  return atomic_load_explicit(&z->late, memory_order_relaxed) || *z->full;
}
/// There was something: Z3 looks. True: it must not go on, and the call ends.
bool sdz_asked(void) {
  if (!now->wide && isLost(now)) return true;
#ifdef SDZ_TEST
  if (now->stops && sdz_halt && ++now->asked == 1) { now->stopped = true, now->steps = 0; return true; }
#endif
  if (!now->wide && word(now, LOST)) { put(now->mem, LOST, 0); if (!now->ahead) soon(now); }
  if (atomic_load(&now->quit)) longjmp(now->out, 1);
  pthread_mutex_lock(&gate); bool over = now->ended && nanos() >= now->end; pthread_mutex_unlock(&gate);
  if (over) { now->gone = true; longjmp(now->out, 1); }
  return false;
}
/// Z3 is in the middle of something long, and the time for the whole command is over. In the original it goes on, and sees that at the end of this step. If this is a question, it ends here: then Z3 says what it would have said with a little less time. True: the call ends.
bool sdz_stop(uint64_t steps) { if (!now->stops) return false; now->stopped = true, now->steps = steps; return true; }
/// When the first of its timers ends, or 0 if none runs.
void sdz_alarm(int64_t at) {
  pthread_mutex_lock(&gate);
  now->alarm = at, atomic_store(&now->late, false);
  // Somebody may have wanted its end just before that.
  if (atomic_load(&now->quit)) atomic_store(&now->late, true);
  watched(now);
  pthread_mutex_unlock(&gate);
}
/// What the port says when it ends with 134.
static _Noreturn void ended(void) {
  Text t = {0};
  for (size_t i = now->said, n; i < now->lines_.n; i += 9 + n) { memcpy(&n, now->lines_.at + i + 1, 8); if (now->lines_.at[i] == 2) { if (t.n) add(&t, " ", 1); add(&t, now->lines_.at + i + 9, n); } }
  broken(t.at, t.n);
}
void sdz_exit(int32_t code) { lost(); if (code == 134) ended(); now->code = code, now->gone = true; longjmp(now->wide ? now->out : now->in, 1); }
void sdz_abort(void) { lost(); ended(); }
