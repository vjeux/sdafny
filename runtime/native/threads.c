// Threads of the operating system. Each thread of the program is one, with a stack as large as it asks for.
//
// Blood has tasks for such things, but they run on a pool of threads with limits: as many at once as there are processors, at most 256 on a machine with up to 16 of them, and no more than a quarter of what the system allows. It is made for
// tasks that compute. Ours also wait for each other, for the system and for Z3, as .NET's threads do, and with fewer threads than they need, they would wait forever.
#undef _GNU_SOURCE
#define _GNU_SOURCE
#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#else
#include <pthread.h>
#include <unistd.h>
#endif
#include <stdint.h>
#include <stdlib.h>
#include <time.h>

/// What all threads share: a `VM`, see heap.blood. The first thread writes it here before there are others.
static _Alignas(16) char shared[1024];
void *sd_shared(void) { return shared; }
/// What a thread does: see gates.blood.
void sd_thread(uint32_t id);

enum { PAGE = 65536 }; // at least a page, on all machines, and some refuse a part of one
#if defined(_WIN32)
static DWORD WINAPI begin(void *id) { sd_thread((uint32_t) (uintptr_t) id); return 0; }
/// Starts the thread with this number and so many bytes of stack. 0 if the system has none for us.
int32_t sd_fork(uint32_t id, uint64_t stack) {
  HANDLE h = CreateThread(0, (stack + PAGE - 1) & -(uint64_t) PAGE, begin, (void *) (uintptr_t) id, STACK_SIZE_PARAM_IS_A_RESERVATION, 0);
  if (h) CloseHandle(h);
  return h != 0;
}
/// For the first thread, which has nothing to do: another one ends the program.
void sd_rest(void) { for (;;) Sleep(INFINITE); }
#else
static void *begin(void *id) { sd_thread((uint32_t) (uintptr_t) id); return 0; }
int32_t sd_fork(uint32_t id, uint64_t stack) {
  pthread_attr_t a;
  pthread_t t;
  if (pthread_attr_init(&a)) return 0;
  int e = pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED);
  if (!e) e = pthread_attr_setstacksize(&a, (stack + PAGE - 1) & -(uint64_t) PAGE);
  if (!e) e = pthread_create(&t, &a, begin, (void *) (uintptr_t) id);
  pthread_attr_destroy(&a);
  return !e;
}
void sd_resting(void);
void sd_rest(void) { sd_resting(); for (;;) pause(); }
#endif

// Gates: each one counts how often it may be passed, and threads wait until it is more than 0. Blood has semaphores, too, but there every thread that waits wakes up 20 times a second and looks. With the hundred threads that the language server has, that were 2,000 times
// a second as long as an editor is open; .NET's threads sleep.
#if defined(_WIN32)
typedef struct { SRWLOCK lock; CONDITION_VARIABLE open; uint64_t count; } Gate;
#else
typedef struct { pthread_mutex_t lock; pthread_cond_t open; uint64_t count; } Gate;
#endif
static Gate *gates;
void sd_gates(uint32_t n) {
  gates = calloc(n, sizeof(Gate));
  if (!gates) abort();
#if !defined(_WIN32)
  pthread_condattr_t a;
  pthread_condattr_init(&a);
#if !defined(__APPLE__)
  pthread_condattr_setclock(&a, CLOCK_MONOTONIC); // somebody can set the time of day
#endif
  for (uint32_t i = 0; i < n; i++) pthread_mutex_init(&gates[i].lock, 0), pthread_cond_init(&gates[i].open, &a);
  pthread_condattr_destroy(&a);
#endif
}
int64_t sd_clock(int id);
#if defined(_WIN32)
void sd_release(uint32_t i) {
  Gate *g = &gates[i];
  AcquireSRWLockExclusive(&g->lock);
  g->count++;
  ReleaseSRWLockExclusive(&g->lock);
  WakeConditionVariable(&g->open);
}
/// Waits until the gate lets it pass. 0 if the time was over before, which is given in nanoseconds; with 0 there is no limit.
int32_t sd_acquire(uint32_t i, int64_t nanos) {
  Gate *g = &gates[i];
  int64_t until = nanos ? sd_clock(1) + nanos : 0, left = 0;
  AcquireSRWLockExclusive(&g->lock);
  while (!g->count && (!nanos || (left = until - sd_clock(1)) > 0)) SleepConditionVariableSRW(&g->open, &g->lock, nanos ? (DWORD) (left / 1000000 + 1 < INFINITE ? left / 1000000 + 1 : INFINITE - 1) : INFINITE, 0);
  int32_t r = g->count != 0;
  if (r) g->count--;
  ReleaseSRWLockExclusive(&g->lock);
  return r;
}
#else
void sd_release(uint32_t i) {
  Gate *g = &gates[i];
  pthread_mutex_lock(&g->lock);
  g->count++;
  pthread_cond_signal(&g->open);
  pthread_mutex_unlock(&g->lock);
}
/// Waits until the gate lets it pass. 0 if the time was over before, which is given in nanoseconds; with 0 there is no limit.
int32_t sd_acquire(uint32_t i, int64_t nanos) {
  Gate *g = &gates[i];
  int64_t until = nanos ? sd_clock(1) + nanos : 0, left = 0;
  pthread_mutex_lock(&g->lock);
  while (!g->count && (!nanos || (left = until - sd_clock(1)) > 0)) {
    if (!nanos) { pthread_cond_wait(&g->open, &g->lock); continue; }
#if defined(__APPLE__)
    struct timespec t = {left / 1000000000, left % 1000000000};
    pthread_cond_timedwait_relative_np(&g->open, &g->lock, &t);
#else
    struct timespec t = {until / 1000000000, until % 1000000000};
    pthread_cond_timedwait(&g->open, &g->lock, &t);
#endif
  }
  int32_t r = g->count != 0;
  if (r) g->count--;
  pthread_mutex_unlock(&g->lock);
  return r;
}
#endif
