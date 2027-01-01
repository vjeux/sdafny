// The memory of the heap, and what Blood cannot say about it: large pieces at once, and parts of words. All numbers are
// positions in the heap. The Blood side is in memory.blood.
#define _GNU_SOURCE
#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00 // Windows 10
#endif
// What .NET's C sources get instead, see below: these names stand for others in all files. On a Mac dotnet/macos/names.h does that, without `strerror_r` and `aligned_alloc`: there .NET gives the first one a place for its answer and doesn't use the second one.
#undef malloc
#undef calloc
#undef realloc
#undef free
#undef strdup
#undef realpath
#undef strerror_r
#undef opendir
#undef readdir
#undef closedir
#undef aligned_alloc
#undef malloc_usable_size
#undef malloc_size
#include <stddef.h>
#include <stdint.h>
#include <string.h>

enum { PAGE = 65536 }; // at least a page, on all machines
/// Where the heap begins: the same as `BASE` in heap.blood. No system puts anything there by itself.
#define BASE ((char *) 0x200000000000)
/// The heap: addresses for more than the program uses, and memory for a part of them.
static char *heap;
static size_t whole;
/// An address and a length, as Blood has them in a view of memory. The caller reads it at once.
typedef struct { void *at; size_t n; } View;

#if !defined(_WIN32)
#include <dirent.h>
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <sys/mman.h>
#if defined(__linux__)
#include <sys/prctl.h>
#endif
#include <sys/resource.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

/// A block of addresses. The system gives memory for a part of it when that is used first, and does not compare its size with the
/// memory that there is: without this, Linux refuses blocks as large as the machine's memory if there is no swap space.
static char *block(char *at, size_t bytes, int access) {
  char *p = mmap(at, bytes, access, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
  if (p == MAP_FAILED) return 0;
  if (p != at) { munmap(p, bytes); return 0; }
#ifdef MADV_DONTDUMP
  // When the program ends with a signal, the system can write its memory to a file, and looks at all of these addresses for that: up to a minute. .NET leaves its heap out, too.
  madvise(p, bytes, MADV_DONTDUMP);
#endif
  return p;
}

/// Takes the memory of a part away, but not its addresses.
static void forget(char *p, size_t bytes) {
#if defined(__APPLE__)
  // There, `madvise` leaves the old words where they are. New memory in the same place has zeros.
  mmap(p, bytes, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED, -1, 0);
#else
  madvise(p, bytes, MADV_DONTNEED);
#endif
}

// The heap's array has room for any index that the program can compute, so that no access needs a check, and gets memory only for the part that is used. The program looks at the same memory as numbers with 8, 16, 32 and 64 bits (`byte`, `half`, `mem` and `wide` in runtime/heap.blood).

// The remainders of numbers with a point. The C library has a new version of these two since 2.38, which leaves `errno` alone; the results are the same, because they are always exact. With the old ones the program also runs where the C library is
// older, from 2.34 on.
#if defined(__x86_64__) && defined(__GLIBC__)
__asm__(".symver sd_fmod, fmod@GLIBC_2.2.5\n.symver sd_fmodf, fmodf@GLIBC_2.2.5");
extern double sd_fmod(double, double);
extern float sd_fmodf(float, float);
__attribute__((visibility("hidden"))) double fmod(double a, double b) { return sd_fmod(a, b); }
__attribute__((visibility("hidden"))) float fmodf(float a, float b) { return sd_fmodf(a, b); }
#endif

/// Takes the addresses for the heap, of which the program uses the first `bytes`. Where the system limits addresses (`ulimit -v`), it
/// takes no more than these. Then a wrong index, which only a mistake in the runtime could make, is not sure to stop the program.
int sd_reserve(size_t most, size_t bytes) {
  // Who writes to a program that has ended gets an error and doesn't end, too. .NET does this as well.
  signal(SIGPIPE, SIG_IGN);
  heap = block(BASE, whole = most, PROT_NONE);
  if (!heap) heap = block(BASE, whole = (bytes + PAGE - 1) & -(size_t) PAGE, PROT_NONE);
  return heap ? 0 : -1;
}
/// Gives memory behind the part that the program uses. Both numbers are multiples of a page.
int sd_extend(size_t at, size_t bytes) { return at + bytes <= whole ? mprotect(heap + at, bytes, PROT_READ | PROT_WRITE) : -1; }
/// Takes memory back that the program does not need. If the system refuses, the program has more than it should, and nothing else changes.
void sd_give_back(size_t at, size_t bytes) { forget(heap + at, bytes); }

/// The native stack of threads that start from now on. Blood asks for 8 MiB for each, and it asks this function, which stands in front of the one of the
/// C library.
static size_t stacks;
int pthread_attr_setstacksize(pthread_attr_t *a, size_t n) {
  static int (*real)(pthread_attr_t *, size_t);
  if (!real) real = (int (*)(pthread_attr_t *, size_t)) dlsym(RTLD_NEXT, "pthread_attr_setstacksize");
  n = n < stacks ? stacks : n;
  return real(a, (n + PAGE - 1) & -(size_t) PAGE); // some systems refuse a part of a page
}
void sd_stacks(size_t bytes) { stacks = bytes; }

/// The system itself can write to memory that nobody has touched yet.
void sd_come(size_t at, size_t bytes) { (void) at, (void) bytes; }

/// How many addresses the program may use; 0 if there is no limit.
size_t sd_limit(void) { struct rlimit l; return getrlimit(RLIMIT_AS, &l) || l.rlim_cur == RLIM_INFINITY ? 0 : l.rlim_cur; }

int sd_errno(void) { return errno; }
void sd_errno_set(int e) { errno = e; }

/// Processors that the program may use.
int sd_processors(void) {
#if defined(__linux__)
  cpu_set_t s;
  if (!sched_getaffinity(0, sizeof s, &s)) return CPU_COUNT(&s);
#endif
  long n = sysconf(_SC_NPROCESSORS_ONLN);
  return n > 0 ? (int) n : 1;
}

// Memory for .NET's C sources. The program looks at what they give it, so it has to lie in the heap's block: these functions stand there for the ones of the C library with the same names. Sizes are powers of two, and what is freed is kept for the next one of the same size.
enum { SIZES = 30, HEAD = 16, NATIVE = 1 << 29 };
#define NATIVE_AT (BASE + 0xf6000000ull * 4)
typedef struct Free { struct Free *next; } Free;
static pthread_mutex_t native = PTHREAD_MUTEX_INITIALIZER;
static Free *given[SIZES];
static size_t used, ready;
/// In front of each piece stands its size as a power of two, and behind that how far it is from its beginning.
static size_t *head(void *p) { return (size_t *) ((char *) p - HEAD); }
void *sd_malloc(size_t n) {
  int k = 5;
  while (k < SIZES && (size_t) 1 << k < n + HEAD) k++;
  if (k == SIZES) { errno = ENOMEM; return 0; }
  size_t bytes = (size_t) 1 << k;
  pthread_mutex_lock(&native);
  char *p = (char *) given[k];
  if (p) given[k] = given[k]->next;
  else if (used + bytes <= NATIVE) {
    size_t more = used + bytes <= ready ? 0 : (used + bytes - ready + PAGE * 16 - 1) & -(size_t) (PAGE * 16);
    if (!more || !mprotect(NATIVE_AT + ready, more, PROT_READ | PROT_WRITE)) p = NATIVE_AT + used, used += bytes, ready += more;
  }
  pthread_mutex_unlock(&native);
  if (!p) { errno = ENOMEM; return 0; }
  *(size_t *) p = (size_t) k | HEAD << 8;
  return p + HEAD;
}
size_t sd_malloc_size(void *p) { return p ? ((size_t) 1 << (*head(p) & 255)) - (*head(p) >> 8) : 0; }
void sd_free(void *p) {
  if (!p) return;
  if ((char *) p < NATIVE_AT || (char *) p >= NATIVE_AT + NATIVE) { free(p); return; }
  size_t h = *head(p);
  Free *f = (Free *) ((char *) p - (h >> 8));
  pthread_mutex_lock(&native);
  f->next = given[h & 255];
  given[h & 255] = f;
  pthread_mutex_unlock(&native);
}
void *sd_calloc(size_t n, size_t size) {
  if (size && n > NATIVE / size) { errno = ENOMEM; return 0; }
  void *p = sd_malloc(n * size);
  return p ? memset(p, 0, n * size) : 0;
}
void *sd_realloc(void *p, size_t n) {
  size_t has = sd_malloc_size(p);
  if (p && n <= has) return p;
  void *q = sd_malloc(n);
  if (!q) return 0;
  if (p) memcpy(q, p, has);
  sd_free(p);
  return q;
}
void *sd_aligned_alloc(size_t to, size_t n) {
  if (to <= HEAD) return sd_malloc(n);
  char *p = sd_malloc(n + to);
  if (!p) return 0;
  char *q = (char *) (((size_t) p + to - 1) & -to);
  if (q != p) *head(q) = (*head(p) & 255) | (size_t) (q - p + HEAD) << 8;
  return q;
}
char *sd_strdup(const char *s) { size_t n = strlen(s) + 1; char *p = sd_malloc(n); return p ? memcpy(p, s, n) : 0; }
/// The caller gives no place for the answer, so the C library takes memory for it.
char *sd_realpath(const char *path, char *to) {
  char *r = realpath(path, to);
  if (to || !r) return r;
  char *p = sd_strdup(r);
  free(r);
  return p;
}
char *sd_strerror_r(int e, char *to, size_t n) {
#if defined(__GLIBC__)
  char *r = strerror_r(e, to, n);
  if (r != to && n) { strncpy(to, r, n - 1); to[n - 1] = 0; }
#else
  strerror_r(e, to, n);
#endif
  return to;
}
/// A directory with room for the entry that was read last.
typedef struct { DIR *real; struct dirent entry; } Dir;
DIR *sd_opendir(const char *path) {
  DIR *real = opendir(path);
  Dir *d = real ? sd_malloc(sizeof(Dir)) : 0;
  if (d) d->real = real; else if (real) closedir(real);
  return (DIR *) d;
}
struct dirent *sd_readdir(DIR *dir) {
  Dir *d = (Dir *) dir;
  struct dirent *e = readdir(d->real);
  return e ? memcpy(&d->entry, e, e->d_reclen < sizeof *e ? e->d_reclen : sizeof *e) : 0;
}
int sd_closedir(DIR *dir) { DIR *real = ((Dir *) dir)->real; sd_free(dir); return closedir(real); }

// Calls from the system, one at a time: the kind and two numbers. A thread of the program takes them.
static pthread_mutex_t one_call = PTHREAD_MUTEX_INITIALIZER, calls = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t called = PTHREAD_COND_INITIALIZER, answered = PTHREAD_COND_INITIALIZER;
static int call[3], reply, state; // 0: nothing, 1: there is a call, 2: there is a reply
static int ask(int kind, int a, int b) {
  pthread_mutex_lock(&one_call);
  pthread_mutex_lock(&calls);
  call[0] = kind; call[1] = a; call[2] = b;
  state = 1;
  pthread_cond_signal(&called);
  while (state != 2) pthread_cond_wait(&answered, &calls);
  int r = reply;
  state = 0;
  pthread_mutex_unlock(&calls);
  pthread_mutex_unlock(&one_call);
  return r;
}
void sd_next_call(int *to) {
  pthread_mutex_lock(&calls);
  while (state != 1) pthread_cond_wait(&called, &calls);
  memcpy(to, call, sizeof call);
  state = 3;
  pthread_mutex_unlock(&calls);
}
void sd_answer(int r) {
  pthread_mutex_lock(&calls);
  reply = r;
  state = 2;
  pthread_cond_signal(&answered);
  pthread_mutex_unlock(&calls);
}
static int32_t on_child(int32_t all, int32_t console) { return ask(0, all, console); }
static void on_terminal(void) { ask(1, 0, 0); }
static void on_delayed(void) { ask(2, 0, 0); }
static int32_t on_signal(int32_t code, int32_t signal) { return ask(3, code, signal); }
extern void SystemNative_RegisterForSigChld(int32_t (*)(int32_t, int32_t));
extern void SystemNative_SetTerminalInvalidationHandler(void (*)(void));
extern void SystemNative_SetDelayedSigChildConsoleConfigurationHandler(void (*)(void));
extern void SystemNative_SetPosixSignalHandler(int32_t (*)(int32_t, int32_t));
void sd_listen(int kind) {
  if (kind == 0) SystemNative_RegisterForSigChld(on_child);
  if (kind == 1) SystemNative_SetTerminalInvalidationHandler(on_terminal);
  if (kind == 2) SystemNative_SetDelayedSigChildConsoleConfigurationHandler(on_delayed);
  if (kind == 3) SystemNative_SetPosixSignalHandler(on_signal);
}

/// Gives the first bytes of the heap memory.
int sd_commit(size_t bytes) { return mprotect(heap, bytes, PROT_READ | PROT_WRITE); }
/// From now on nothing can write to the first bytes, where the object with the number 0 would be: a check for null that is missing ends the program and does not go unnoticed.
int sd_shield(void) { return mprotect(heap, 16384, PROT_READ); }

#else
// The version for Windows. .NET's library calls the system by itself there, so there are no C sources of it that need memory of their own.
#include <windows.h>

// Windows counts memory as soon as somebody may use it, and gives no more than there is, together with its page file. So nothing has memory at the start. A thread that touches a place without it gets here (`touched`), and goes on when it has some:
// that is what Linux and macOS do by themselves. Places that nobody may use, because `sd_commit` and `sd_extend` have not named them, stay an error, as there. The system itself does not come here when it writes to such a place, see `sd_come`.
enum { PIECE = 1 << 20, UNIT = 1 << 15 }; // how much comes at once, and the unit of `named`: a block of the collector
static size_t rounded(size_t n, size_t to) { return (n + to - 1) & -to; }
static unsigned char *named; // a bit for each unit of the heap
static int may(size_t at) { return __atomic_load_n(&named[at / UNIT / 8], __ATOMIC_ACQUIRE) >> (at / UNIT % 8) & 1; }
static void say(const char *m) { DWORD w; WriteFile(GetStdHandle(STD_ERROR_HANDLE), m, (DWORD) strlen(m), &w, 0); }
static void lost(void) { say("Out of memory.\n"); TerminateProcess(GetCurrentProcess(), 0xE0434352); }
/// Gives the piece around a place memory. False if nobody may use that place.
static int come(size_t at) {
  if (at >= whole || !may(at)) return 0;
  size_t from, n;
  for (from = at & -(size_t) UNIT; from % PIECE != 0 && may(from - UNIT); from -= UNIT);
  for (n = UNIT; (from + n) % PIECE != 0 && from + n < whole && may(from + n); n += UNIT);
  if (!VirtualAlloc(heap + from, n, MEM_COMMIT, PAGE_READWRITE)) lost();
  return 1;
}
static LONG CALLBACK touched(EXCEPTION_POINTERS *e) {
  const EXCEPTION_RECORD *r = e->ExceptionRecord;
  if (r->ExceptionCode != EXCEPTION_ACCESS_VIOLATION || r->NumberParameters < 2 || r->ExceptionInformation[0] > 1) return EXCEPTION_CONTINUE_SEARCH;
  return come(r->ExceptionInformation[1] - (size_t) heap) ? EXCEPTION_CONTINUE_EXECUTION : EXCEPTION_CONTINUE_SEARCH;
}
/// Gives a part of the heap memory now. Small objects lie in a block of `UNIT` bytes, which gets all of its memory with their first word. A large one only gets it here.
void sd_come(size_t at, size_t bytes) { if (bytes && !VirtualAlloc(heap + at, bytes, MEM_COMMIT, PAGE_READWRITE)) lost(); }

int sd_reserve(size_t most, size_t bytes) {
  // In the place where it is on all systems. Without that the numbers of pointers would be others.
  heap = VirtualAlloc(BASE, whole = most, MEM_RESERVE, PAGE_READWRITE);
  if (!heap) heap = VirtualAlloc(BASE, whole = rounded(bytes, PAGE), MEM_RESERVE, PAGE_READWRITE);
  named = heap ? VirtualAlloc(0, whole / UNIT / 8 + 1, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) : 0;
  return named && AddVectoredExceptionHandler(1, touched) ? 0 : -1;
}
/// Names a part of the heap that may be used from now on.
int sd_extend(size_t at, size_t bytes) {
  if (at + bytes > whole) return -1;
  for (size_t u = at / UNIT, z = rounded(at + bytes, UNIT) / UNIT; u < z; u++) __atomic_fetch_or(&named[u / 8], (unsigned char) (1 << u % 8), __ATOMIC_RELEASE);
  return 0;
}
int sd_commit(size_t bytes) { return sd_extend(0, bytes); }
int sd_shield(void) { DWORD old; return VirtualProtect(heap, 16384, PAGE_READONLY, &old) ? 0 : -1; }
/// The next one who touches it gets new memory, with zeros.
void sd_give_back(size_t at, size_t bytes) { VirtualFree(heap + at, bytes, MEM_DECOMMIT); }
size_t sd_limit(void) { return 0; }

/// The native stack of threads that start from now on: addresses, which get memory when the stack grows. Blood asks this function for 8 MiB for each, because it stands in front of the one of the system.
static size_t stacks;
void sd_stacks(size_t bytes) { stacks = bytes; }
HANDLE started(SECURITY_ATTRIBUTES *a, SIZE_T stack, LPTHREAD_START_ROUTINE f, void *x, DWORD flags, DWORD *id) __asm__("CreateThread");
HANDLE started(SECURITY_ATTRIBUTES *a, SIZE_T stack, LPTHREAD_START_ROUTINE f, void *x, DWORD flags, DWORD *id) {
  return CreateRemoteThread(GetCurrentProcess(), a, stack < stacks ? rounded(stacks, PAGE) : stack, f, x, flags | STACK_SIZE_PARAM_IS_A_RESERVATION, id);
}

/// Here this is the last error of the system, which .NET's library asks for.
int sd_errno(void) { return (int) GetLastError(); }
void sd_errno_set(int e) { SetLastError((DWORD) e); }

/// Blood lets as many of its tasks run at once as there are processors, and only on other systems it sees when one of them waits in a function that it does not know. Here the tasks behind such a one would never begin. Each of our threads is a task,
/// and it is the system that shares the processors among them. So Blood gets a large number: these two stand in front of the functions of the system that it asks.
BOOL groups(HANDLE p, USHORT *n, USHORT *to) __asm__("GetProcessGroupAffinity");
BOOL groups(HANDLE p, USHORT *n, USHORT *to) { (void) p, (void) n, (void) to; return FALSE; }
DWORD tasks(WORD group) __asm__("GetActiveProcessorCount");
DWORD tasks(WORD group) { (void) group; return 4096; }
/// How many there are.
int sd_processors(void) {
  typedef DWORD (WINAPI *Ask)(WORD);
  DWORD_PTR own, all;
  if (GetActiveProcessorGroupCount() == 1 && GetProcessAffinityMask(GetCurrentProcess(), &own, &all)) return __builtin_popcountll(own) > 0 ? __builtin_popcountll(own) : 1;
  Ask ask = (Ask) (void *) GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetActiveProcessorCount");
  DWORD n = ask ? ask(ALL_PROCESSOR_GROUPS) : 1;
  return n > 0 ? (int) n : 1;
}

/// Memory that the collector does not know, in the heap's block: see the version for the other systems. Sizes are powers of two, and what is freed is kept for the next one.
enum { SIZES = 30, HEAD = 16, NATIVE = 1 << 29 };
#define NATIVE_AT ((size_t) 0xf6000000ull * 4)
typedef struct Free { struct Free *next; } Free;
static SRWLOCK native = SRWLOCK_INIT;
static Free *given[SIZES];
static size_t used;
void *sd_malloc(size_t n) {
  int k = 5;
  while (k < SIZES && (size_t) 1 << k < n + HEAD) k++;
  if (k == SIZES) return 0;
  size_t bytes = (size_t) 1 << k;
  AcquireSRWLockExclusive(&native);
  char *p = (char *) given[k];
  if (p) given[k] = given[k]->next;
  else if (used + bytes <= NATIVE && !sd_extend(NATIVE_AT + used, bytes)) sd_come(NATIVE_AT + used, bytes), p = heap + NATIVE_AT + used, used += bytes;
  ReleaseSRWLockExclusive(&native);
  if (!p) return 0;
  *(size_t *) p = (size_t) k;
  return p + HEAD;
}
void sd_free(void *p) {
  if (!p) return;
  Free *f = (Free *) ((char *) p - HEAD);
  size_t k = *(size_t *) f;
  AcquireSRWLockExclusive(&native);
  f->next = given[k];
  given[k] = f;
  ReleaseSRWLockExclusive(&native);
}

/// Calls from the system, as on the other systems. Here there is one kind: Ctrl+C and its like, with a thread of the system for each.
static SRWLOCK one_call = SRWLOCK_INIT, calls = SRWLOCK_INIT;
static CONDITION_VARIABLE called = CONDITION_VARIABLE_INIT, answered = CONDITION_VARIABLE_INIT;
static int call[3], reply, state; // 0: nothing, 1: there is a call, 2: there is a reply
static BOOL WINAPI on_control(DWORD what) {
  AcquireSRWLockExclusive(&one_call);
  AcquireSRWLockExclusive(&calls);
  call[0] = 3; call[1] = (int) what; call[2] = 0;
  state = 1;
  WakeConditionVariable(&called);
  while (state != 2) SleepConditionVariableSRW(&answered, &calls, INFINITE, 0);
  int r = reply;
  state = 0;
  ReleaseSRWLockExclusive(&calls);
  ReleaseSRWLockExclusive(&one_call);
  return r != 0;
}
void sd_next_call(int *to) {
  AcquireSRWLockExclusive(&calls);
  while (state != 1) SleepConditionVariableSRW(&called, &calls, INFINITE, 0);
  int c[3] = {call[0], call[1], call[2]};
  state = 3;
  ReleaseSRWLockExclusive(&calls);
  memcpy(to, c, sizeof c);
}
void sd_answer(int r) {
  AcquireSRWLockExclusive(&calls);
  reply = r;
  state = 2;
  WakeConditionVariable(&answered);
  ReleaseSRWLockExclusive(&calls);
}
/// -1 takes the function away again.
int sd_control(int add) { return SetConsoleCtrlHandler(on_control, add); }
void sd_listen(int kind) { (void) kind; }

int64_t sd_write(int fd, const void *b, size_t n) { DWORD w = 0; return WriteFile(GetStdHandle(fd == 2 ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE), b, (DWORD) n, &w, 0) ? (int64_t) w : -1; }
const void *sd_memchr(const void *b, int c, size_t n) { return memchr(b, c, n); }
int64_t sd_clock(int id) {
  if (!id) { FILETIME t; GetSystemTimePreciseAsFileTime(&t); return ((int64_t) ((uint64_t) t.dwHighDateTime << 32 | t.dwLowDateTime) - 116444736000000000ll) * 100; }
  static int64_t each;
  LARGE_INTEGER c, f;
  if (!each) { QueryPerformanceFrequency(&f); each = f.QuadPart; }
  QueryPerformanceCounter(&c);
  return c.QuadPart / each * 1000000000ll + c.QuadPart % each * 1000000000ll / each;
}
void sd_yield(void) { SwitchToThread(); }
uint64_t sd_physical(void) { MEMORYSTATUSEX m = {.dwLength = sizeof m}; return GlobalMemoryStatusEx(&m) ? m.ullTotalPhys : 1ull << 32; }
void sd_exit(int code) { ExitProcess((UINT) code); }
/// As .NET ends a program there when nobody catches an exception.
void sd_abort(void) { TerminateProcess(GetCurrentProcess(), 0xE0434352); }
#endif

/// A view of the heap, as Blood has it: the address and `n` elements.
const View *sd_view(size_t n) {
  static View v;
  v.at = heap;
  v.n = n;
  return &v;
}

/// Sets words to 0 that no other thread knows.
void sd_clear(size_t at, size_t n) { memset((uint32_t *) heap + at, 0, n * 4); }
/// Copies words of the program into the heap.
void sd_words(size_t to, const uint32_t *from, size_t n) { memcpy((uint32_t *) heap + to, from, n * 4); }
/// Bytes of the heap, by their addresses. The ranges may overlap.
void sd_move(void *to, const void *from, size_t n) { memmove(to, from, n); }
void sd_set(void *to, uint32_t v, size_t n) { memset(to, (int) v, n); }

// .NET promises that a reference is read and written as a whole, whatever other threads do at the same time, and the C library's memmove does not promise that. What this one does is what the processor does for one instruction: it does not tear an element that
// lies at a multiple of its size.
#define MOVE(k) typedef T P(k) __attribute__((vector_size(k), aligned(sizeof(T)), may_alias));
#define ONE(k, at) *(P(k) *) (a + (at)) = *(const P(k) *) (b + (at))
#define COPY(name) \
__attribute__((no_builtin)) void name(void *to, const void *from, size_t n) { \
  T *a = to; const T *b = from; \
  size_t i = 0; \
  if ((size_t) a - (size_t) b >= n * sizeof(T)) { /* what is read does not begin before the target and end in it */ \
    for (; n - i >= 32 / sizeof(T); i += 32 / sizeof(T)) ONE(32, i); \
    if (n - i >= 16 / sizeof(T)) { ONE(16, i); i += 16 / sizeof(T); } \
    if (n - i >= 8 / sizeof(T)) { ONE(8, i); i += 8 / sizeof(T); } \
    for (; i < n; i++) a[i] = b[i]; \
  } else { \
    for (; n >= 32 / sizeof(T); ) { n -= 32 / sizeof(T); ONE(32, n); } \
    if (n >= 16 / sizeof(T)) { n -= 16 / sizeof(T); ONE(16, n); } \
    if (n >= 8 / sizeof(T)) { n -= 8 / sizeof(T); ONE(8, n); } \
    for (; n > 0; ) { n--; a[n] = b[n]; } \
  } \
}

typedef uint32_t T __attribute__((may_alias));
#define P(k) words##k
MOVE(32) MOVE(16) MOVE(8) COPY(sd_words_at)
/// Copies references: `n` counts them. The ranges may overlap.
void sd_move_refs(void *to, const void *from, size_t n) { sd_words_at(to, from, n); }

#if !defined(_WIN32)
/// What the runtime says by itself.
int64_t sd_write(int fd, const void *b, size_t n) { return write(fd, b, n); }
const void *sd_memchr(const void *b, int c, size_t n) { return memchr(b, c, n); }
/// The time of day (0), or since some moment (1), in nanoseconds.
int64_t sd_clock(int id) {
  struct timespec t;
  clock_gettime(id ? CLOCK_MONOTONIC : CLOCK_REALTIME, &t);
  return t.tv_sec * 1000000000ll + t.tv_nsec;
}
/// Lets another thread run on this processor, if one waits for it.
void sd_yield(void) { sched_yield(); }
/// Bytes of the machine's memory.
uint64_t sd_physical(void) { return (uint64_t) sysconf(_SC_PHYS_PAGES) * (uint64_t) sysconf(_SC_PAGESIZE); }
#if defined(__APPLE__)
#include <sys/sysctl.h>
/// The version of macOS, such as 15.1 and 26.0: one of its numbers, 0 for the first one.
int sd_version(int which) {
  char v[64] = ""; size_t n = sizeof v - 1;
  if (sysctlbyname("kern.osproductversion", v, &n, 0, 0)) return 0;
  const char *p = v;
  for (; which > 0; which--) { p = strchr(p, '.'); if (!p) return 0; p++; }
  return atoi(p);
}
#endif
#if defined(__linux__)
/// A build that counts what runs how often (`--pgo generate`) has this. It is called when a program returns from `main`, which this one doesn't do.
__attribute__((weak)) int __llvm_profile_write_file(void);
#endif
void sd_exit(int code) {
#if defined(__linux__)
  if (__llvm_profile_write_file) __llvm_profile_write_file();
#endif
  _exit(code);
}
/// Ends the program as .NET does when nobody catches an exception. Blood would print lines of its own about the signal. And no system has to write the memory to a file, with a large stack for each thread: what went wrong has been printed.
void sd_abort(void) {
  signal(SIGABRT, SIG_DFL);
#if defined(__linux__)
  prctl(PR_SET_DUMPABLE, 0);
#endif
  abort();
}

#endif

// ---------------------------------------------------------------- the processor

// Blood lets Clang use what most processors have: AVX2 for x86-64, and for ARM the atomic instructions and dot products of ARMv8.2. On an older one the program would end with "Illegal instruction" before it says anything. So this runs before all else, and must not use any of that itself.
#if (defined(__linux__) || defined(_WIN32)) && defined(__x86_64__)
__attribute__((constructor(101), target("arch=x86-64"), noinline)) static void old(void) {
  __builtin_cpu_init();
  if (__builtin_cpu_supports("avx2") && __builtin_cpu_supports("bmi2") && __builtin_cpu_supports("fma")) return;
  static const char m[] = "sDafny needs a processor with AVX2 (Intel since 2013, AMD since 2015), and this one does not have it.\n";
#if defined(_WIN32)
  DWORD w;
  WriteFile(GetStdHandle(STD_ERROR_HANDLE), m, sizeof m - 1, &w, 0);
  TerminateProcess(GetCurrentProcess(), 1);
#else
  if (write(2, m, sizeof m - 1)) {}
  _exit(1);
#endif
}
#elif defined(__linux__) && defined(__aarch64__)
#include <sys/auxv.h>
__attribute__((constructor(101), target("arch=armv8-a"), noinline)) static void old(void) {
  unsigned long h = getauxval(AT_HWCAP);
  if ((h & (1UL << 8)) && (h & (1UL << 20))) return; // HWCAP_ATOMICS, HWCAP_ASIMDDP
  static const char m[] = "sDafny needs a processor with ARMv8.2, such as a Raspberry Pi 5 or an AWS Graviton2, and this one is older.\n";
  if (write(2, m, sizeof m - 1)) {}
  _exit(1);
}
#endif
