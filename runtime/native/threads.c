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
void sd_rest(void) { for (;;) pause(); }
#endif
