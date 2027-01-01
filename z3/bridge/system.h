// What the bridge needs from the system: memory, files, threads and the clock. Linux and Macs have it all under nearly the same names. Windows has other functions, and here they get the same ones.
//
// `reserve` gives addresses, and zeros stand there. Memory comes when somebody touches them. `unreserve` takes them back. `empty` takes the memory of a part away, but not its addresses: who looks there again finds zeros. `forbid` makes a part an error for
// everybody, and where `LOST_GUARDS` is 1, `empty` undoes that. No signal of the program comes to the threads that `thread` starts. `waitUntil` waits for the condition, or for this moment of `nanos`.
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

static _Noreturn void stop(const char *why);

#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <fcntl.h>
#include <io.h>
#include <sys/stat.h>
// `longjmp` would go through all functions in between, and look for what they want to do at their end. Blood's functions do not say what the system needs for that.
#undef setjmp
#define setjmp(b) _setjmp(b, 0)

typedef SRWLOCK Lock;
typedef CONDITION_VARIABLE Cond;
#define UNLOCKED SRWLOCK_INIT
static void newLock(Lock *l) { InitializeSRWLock(l); }
static void newCond(Cond *c) { InitializeConditionVariable(c); }
static void lock(Lock *l) { AcquireSRWLockExclusive(l); }
static void unlock(Lock *l) { ReleaseSRWLockExclusive(l); }
static void waitFor(Cond *c, Lock *l) { SleepConditionVariableSRW(c, l, INFINITE, 0); }
static void wake(Cond *c) { WakeConditionVariable(c); }
static void wakeAll(Cond *c) { WakeAllConditionVariable(c); }

static int64_t nanos(void) {
  static int64_t each;
  LARGE_INTEGER c, f;
  if (!each) { QueryPerformanceFrequency(&f); each = f.QuadPart; }
  QueryPerformanceCounter(&c);
  return c.QuadPart / each * 1000000000ll + c.QuadPart % each * 1000000000ll / each;
}
static void waitUntil(Cond *c, Lock *l, int64_t t) { int64_t n = t - nanos(); if (n > 0) SleepConditionVariableSRW(c, l, n / 1000000 < 1 << 30 ? (DWORD) (n / 1000000 + 1) : 1 << 30, 0); }

static uint64_t physical(void) { MEMORYSTATUSEX m = {.dwLength = sizeof m}; return GlobalMemoryStatusEx(&m) ? m.ullTotalPhys : 1ull << 32; }
static long processors(void) { SYSTEM_INFO s; GetSystemInfo(&s); return (long) s.dwNumberOfProcessors; }

// Windows counts memory as soon as somebody may use it, and gives no more than there is, together with its page file. So these addresses have none at first. A thread that touches a place gets to `touched`, which gives the piece around it memory.
// That is for places which `areas` names. One with the address 0 is free. Whoever looks for a place while others come and go only has to find those that are there all the time.
enum { PIECE = 1 << 20, AREAS = 1 << 14 };
static struct Area { size_t at, size; } areas[AREAS];
static LONG CALLBACK touched(EXCEPTION_POINTERS *e) {
  const EXCEPTION_RECORD *r = e->ExceptionRecord;
  if (r->ExceptionCode != EXCEPTION_ACCESS_VIOLATION || r->NumberParameters < 2 || r->ExceptionInformation[0] > 1) return EXCEPTION_CONTINUE_SEARCH;
  size_t a = r->ExceptionInformation[1];
  for (int i = 0; i < AREAS; i++) {
    size_t at = __atomic_load_n(&areas[i].at, __ATOMIC_ACQUIRE), size = areas[i].size;
    if (!at || a - at >= size) continue;
    MEMORY_BASIC_INFORMATION m;
    // A place that nobody may touch has memory, but of its own kind: see `forbid`.
    if (!VirtualQuery((void *) a, &m, sizeof m) || (m.State == MEM_COMMIT && m.Protect == PAGE_NOACCESS)) return EXCEPTION_CONTINUE_SEARCH;
    size_t from = at + (a - at) / PIECE * PIECE, end = from + PIECE < at + size ? from + PIECE : at + size;
    while (from < end) {
      if (!VirtualQuery((void *) from, &m, sizeof m)) return EXCEPTION_CONTINUE_SEARCH;
      size_t to = (size_t) m.BaseAddress + m.RegionSize < end ? (size_t) m.BaseAddress + m.RegionSize : end;
      if (m.State == MEM_RESERVE && !VirtualAlloc((void *) from, to - from, MEM_COMMIT, PAGE_READWRITE)) {
        static const char why[] = "Z3: the system gives no memory\n";
        DWORD w;
        WriteFile(GetStdHandle(STD_ERROR_HANDLE), why, sizeof why - 1, &w, 0);
        TerminateProcess(GetCurrentProcess(), 134);
      }
      from = to;
    }
    return EXCEPTION_CONTINUE_EXECUTION;
  }
  return EXCEPTION_CONTINUE_SEARCH;
}
static void *reserve(size_t n) {
  static Lock coming = UNLOCKED;
  static bool here;
  void *p = VirtualAlloc(0, n, MEM_RESERVE, PAGE_READWRITE);
  if (!p) return 0;
  lock(&coming);
  if (!here) here = AddVectoredExceptionHandler(1, touched) != 0;
  int i = 0;
  while (i < AREAS && areas[i].at) i++;
  if (i < AREAS) { areas[i].size = n; __atomic_store_n(&areas[i].at, (size_t) p, __ATOMIC_RELEASE); }
  unlock(&coming);
  if (i < AREAS && here) return p;
  VirtualFree(p, 0, MEM_RELEASE);
  return 0;
}
static void unreserve(void *p, size_t n) {
  (void) n;
  for (int i = 0; i < AREAS; i++) if (areas[i].at == (size_t) p) __atomic_store_n(&areas[i].at, 0, __ATOMIC_RELEASE);
  VirtualFree(p, 0, MEM_RELEASE);
}
static void drop(void *p, size_t n) { if (!VirtualFree(p, n, MEM_DECOMMIT)) stop("the system does not take memory back"); }
static void forbid(void *p, size_t n) { VirtualAlloc(p, n, MEM_COMMIT, PAGE_NOACCESS); }
enum { LOST_GUARDS = 1 };
static size_t page(void) { return 4096; }

#define THREAD DWORD WINAPI
static bool thread(THREAD (*f)(void *), void *x, size_t stack) { HANDLE h = CreateRemoteThread(GetCurrentProcess(), 0, stack, f, x, STACK_SIZE_PARAM_IS_A_RESERVATION, 0); if (h) CloseHandle(h); return h != 0; }

/// The end of a pipe that nobody reads.
static int64_t unreadPipe(void) { HANDLE r, w; if (!CreatePipe(&r, &w, 0, 0)) return -1; CloseHandle(r); return (int64_t) w; }
/// A name that Z3 has as UTF-8. All numbers are those of Linux.
static int openFile(const char *path, int f, unsigned mode) {
  (void) mode;
  wchar_t w[4096];
  if (!MultiByteToWideChar(CP_UTF8, 0, path, -1, w, 4096)) return -1;
  return _wopen(w, (f & 3) | (f & 0x40 ? _O_CREAT : 0) | (f & 0x80 ? _O_EXCL : 0) | (f & 0x200 ? _O_TRUNC : 0) | (f & 0x400 ? _O_APPEND : 0) | _O_BINARY, _S_IREAD | _S_IWRITE);
}
static int64_t toFile(int fd, const void *b, size_t n) { return _write(fd, b, n > 1 << 30 ? 1 << 30 : (unsigned) n); }
/// The system itself does not come to `touched`, so the memory has to be there before.
static int64_t fromFile(int fd, void *b, size_t n) {
  if (n > 1 << 30) n = 1 << 30;
  for (volatile char *p = b; p < (char *) b + n; p += 4096) (void) *p;
  if (n) (void) ((volatile char *) b)[n - 1];
  return _read(fd, b, (unsigned) n);
}
/// Nanoseconds: the time of day (0), since some moment (1), or of the processor for this program (2).
static int64_t clockOf(int id) {
  if (id == 1) return nanos();
  FILETIME a, b, k, u;
#define TICKS(t) ((int64_t) ((uint64_t) t.dwHighDateTime << 32 | t.dwLowDateTime))
  if (id == 2) { GetProcessTimes(GetCurrentProcess(), &a, &b, &k, &u); return (TICKS(k) + TICKS(u)) * 100; }
  GetSystemTimePreciseAsFileTime(&a);
  return (TICKS(a) - 116444736000000000ll) * 100;
}
static const char *search(const char *s, size_t n, const char *what, size_t k) { for (; n >= k; s++, n--) if (*s == *what && !memcmp(s, what, k)) return s; return 0; }
#else
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

typedef pthread_mutex_t Lock;
typedef pthread_cond_t Cond;
#define UNLOCKED PTHREAD_MUTEX_INITIALIZER
static void newLock(Lock *l) { pthread_mutex_init(l, 0); }
static void newCond(Cond *c) {
  pthread_condattr_t a; pthread_condattr_init(&a);
#if !defined(__APPLE__)
  pthread_condattr_setclock(&a, CLOCK_MONOTONIC);
#endif
  pthread_cond_init(c, &a);
}
static void lock(Lock *l) { pthread_mutex_lock(l); }
static void unlock(Lock *l) { pthread_mutex_unlock(l); }
static void waitFor(Cond *c, Lock *l) { pthread_cond_wait(c, l); }
static void wake(Cond *c) { pthread_cond_signal(c); }
static void wakeAll(Cond *c) { pthread_cond_broadcast(c); }

static int64_t nanos(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000000000ll + t.tv_nsec; }
static void waitUntil(Cond *c, Lock *l, int64_t t) {
#if defined(__APPLE__)
  // Its conditions only know the time of day, or how long to wait.
  int64_t n = t - nanos(); if (n <= 0) return;
  struct timespec s = {n / 1000000000, n % 1000000000};
  pthread_cond_timedwait_relative_np(c, l, &s);
#else
  struct timespec s = {t / 1000000000, t % 1000000000};
  pthread_cond_timedwait(c, l, &s);
#endif
}

static uint64_t physical(void) { return (uint64_t) sysconf(_SC_PHYS_PAGES) * (uint64_t) sysconf(_SC_PAGESIZE); }
static long processors(void) { return sysconf(_SC_NPROCESSORS_ONLN); }

static void *reserve(size_t n) {
  void *p = mmap(0, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
  if (p == MAP_FAILED) return 0;
#ifdef MADV_DONTDUMP
  // When the program ends with a signal, the system can write its memory to a file, and looks at all of these addresses for that.
  madvise(p, n, MADV_DONTDUMP);
#endif
  return p;
}
static void unreserve(void *p, size_t n) { munmap(p, n); }
static void drop(void *p, size_t n) {
#if defined(__APPLE__)
  // There `madvise` leaves the old words where they are. New memory in the same place has zeros.
  if (mmap(p, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED, -1, 0) == MAP_FAILED) stop("the system gives no memory");
#else
  madvise(p, n, MADV_DONTNEED);
#endif
}
static void forbid(void *p, size_t n) { mprotect(p, n, PROT_NONE); }
static size_t page(void) { return (size_t) sysconf(_SC_PAGESIZE); }
#if defined(__APPLE__)
enum { LOST_GUARDS = 1 };
#else
enum { LOST_GUARDS = 0 };
#endif

#define THREAD void *
static bool thread(THREAD (*f)(void *), void *x, size_t stack) {
  pthread_attr_t a; pthread_attr_init(&a); pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED); pthread_attr_setstacksize(&a, stack);
  sigset_t all, had; sigfillset(&all); pthread_sigmask(SIG_SETMASK, &all, &had);
  pthread_t p; bool runs = !pthread_create(&p, &a, f, x);
  pthread_sigmask(SIG_SETMASK, &had, 0); pthread_attr_destroy(&a);
  return runs;
}

static int64_t unreadPipe(void) {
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
static int openFile(const char *path, int f, unsigned mode) { return open(path, (f & 3) | (f & 0x40 ? O_CREAT : 0) | (f & 0x80 ? O_EXCL : 0) | (f & 0x200 ? O_TRUNC : 0) | (f & 0x400 ? O_APPEND : 0), (mode_t) mode); }
static int64_t toFile(int fd, const void *b, size_t n) { return write(fd, b, n); }
static int64_t fromFile(int fd, void *b, size_t n) { return read(fd, b, n); }
static int64_t clockOf(int id) { struct timespec t; if (clock_gettime(id == 1 ? CLOCK_MONOTONIC : id == 2 ? CLOCK_PROCESS_CPUTIME_ID : CLOCK_REALTIME, &t)) return 0; return t.tv_sec * 1000000000ll + t.tv_nsec; }
static const char *search(const char *s, size_t n, const char *what, size_t k) { return memmem(s, n, what, k); }
#endif

static void empty(uint8_t *p, size_t n) {
  const size_t k = page();
  uint8_t *from = (uint8_t *) (((size_t) p + k - 1) & -k), *to = (uint8_t *) (((size_t) p + n) & -k);
  if (from >= to) { memset(p, 0, n); return; }
  memset(p, 0, (size_t) (from - p)), memset(to, 0, (size_t) (p + n - to));
  drop(from, (size_t) (to - from));
}
