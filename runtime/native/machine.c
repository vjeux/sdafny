// What the machine has for this program: processors and memory. Dafny takes as many solvers as half of the processors, so the number has to be the one that .NET finds. In a container that may only use a part of the machine, the system still counts all of it,
// and the limits stand somewhere else: in files on Linux (cgroups), and in a job on Windows. This does what .NET 8.0.19 does, see GetCurrentProcessCpuCount in src/coreclr/utilcode/util.cpp, src/coreclr/pal/src/misc/cgroup.cpp and sysinfo.cpp,
// and GetRestrictedPhysicalMemoryLimit in src/coreclr/gc/unix/cgroup.cpp and src/coreclr/gc/windows/gcenv.windows.cpp.
//
// At the end: what Blood gets to hear about the processors.
#define _GNU_SOURCE
#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#endif
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/// The number that somebody has set for .NET, or 0.
static int told(void) {
  const char *v = getenv("DOTNET_PROCESSOR_COUNT");
  if (!v || !*v) v = getenv("COMPlus_PROCESSOR_COUNT");
  if (!v) return 0;
  char *end;
  errno = 0;
  unsigned long long n = strtoull(v, &end, 10);
  return errno || end == v || n > 0xffff ? 0 : (int) n;
}

static int processors(void);
static uint64_t memory(void);
static int had;
static uint64_t bytes;
/// Before the program begins, because nobody else runs then.
__attribute__((constructor)) static void look(void) { had = told(); if (!had) had = processors(); bytes = memory(); }
int sd_processors(void) { return had; }
/// Bytes of memory that the program may use.
uint64_t sd_physical(void) { return bytes; }

#if defined(_WIN32)
typedef BOOL (WINAPI *Groups)(HANDLE, PUSHORT, PUSHORT);
typedef DWORD (WINAPI *Count)(WORD);
/// The functions of the system itself: see the end of this file.
static void *ask(const char *name) { return (void *) GetProcAddress(GetModuleHandleW(L"kernel32.dll"), name); }
static int all(void) { Count f = (Count) ask("GetActiveProcessorCount"); return f ? (int) f(ALL_PROCESSOR_GROUPS) : 1; }

static int processors(void) {
  int n;
  // A program may use several groups of up to 64 processors, unless somebody has said on which ones it has to run.
  USHORT groups = 0;
  Groups f = (Groups) ask("GetProcessGroupAffinity");
  if (!f || f(GetCurrentProcess(), &groups, 0) || GetLastError() != ERROR_INSUFFICIENT_BUFFER) groups = 1;
  int total = all();
  if (groups > 1 && GetActiveProcessorGroupCount() > 1) n = total;
  else {
    DWORD_PTR own, system;
    n = GetProcessAffinityMask(GetCurrentProcess(), &own, &system) ? __builtin_popcountll(own) : 1;
    if (!n) n = 64;
  }
  JOBOBJECT_CPU_RATE_CONTROL_INFORMATION r;
  if (QueryInformationJobObject(0, JobObjectCpuRateControlInformation, &r, sizeof r, 0)) {
    const DWORD hard = JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP, range = JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_MIN_MAX_RATE;
    DWORD most = (r.ControlFlags & hard) == hard ? r.CpuRate : (r.ControlFlags & range) == range ? r.CpuRate >> 16 : 0; // there the same place has two numbers, and the second one is the most
    if (most && most < 10000) { int k = (int) ((most * (DWORD) total + 9999) / 10000); if (k < n) n = k; }
  }
  return n;
}
static uint64_t memory(void) {
  MEMORYSTATUSEX m = {.dwLength = sizeof m};
  uint64_t n = GlobalMemoryStatusEx(&m) ? m.ullTotalPhys : 1ull << 32;
  BOOL in = FALSE;
  JOBOBJECT_EXTENDED_LIMIT_INFORMATION l;
  if (!IsProcessInJob(GetCurrentProcess(), 0, &in) || !in || !QueryInformationJobObject(0, JobObjectExtendedLimitInformation, &l, sizeof l, 0)) return n;
  DWORD f = l.BasicLimitInformation.LimitFlags;
  if ((f & JOB_OBJECT_LIMIT_JOB_MEMORY) && l.JobMemoryLimit < n) n = l.JobMemoryLimit;
  if ((f & JOB_OBJECT_LIMIT_PROCESS_MEMORY) && l.ProcessMemoryLimit < n) n = l.ProcessMemoryLimit;
  if ((f & JOB_OBJECT_LIMIT_WORKINGSET) && l.BasicLimitInformation.MaximumWorkingSetSize < n) n = l.BasicLimitInformation.MaximumWorkingSetSize;
  return n;
}
#else
#include <unistd.h>
static uint64_t installed(void) { return (uint64_t) sysconf(_SC_PHYS_PAGES) * (uint64_t) sysconf(_SC_PAGESIZE); }

#if defined(__linux__)
#include <sched.h>
#include <sys/resource.h>
#include <sys/statfs.h>

enum { LONG = 1 << 16 }; // no line of these files is longer
/// Which kind of cgroups the system has, or 0. The first one has a directory for each thing that can have a limit, and the second one has one for all.
static int kind(void) {
  struct statfs s;
  if (statfs("/sys/fs/cgroup", &s)) return 0;
  return s.f_type == 0x01021994 ? 1 : s.f_type == 0x63677270 ? 2 : 0;
}
/// Whether the name stands in a list with commas.
static int in(char *list, const char *name) {
  char *rest;
  for (char *w = strtok_r(list, ",", &rest); w; w = strtok_r(0, ",", &rest)) if (!strcmp(w, name)) return 1;
  return 0;
}
/// The directory with the limits of this program for `cpu` or `memory`. False if there is none.
static int place(int kind, const char *name, char *to) {
  static char line[LONG], a[LONG], b[LONG], mount[LONG], root[LONG], own[LONG];
  int found = 0;
  FILE *f = fopen("/proc/self/mountinfo", "r");
  if (!f) return 0;
  while (fgets(line, sizeof line, f)) {
    const char *s = strstr(line, " - ");
    if (!s || sscanf(s, " - %s %*s %s", a, b) != 2) break;
    // The last one counts.
    if (!strncmp(a, "cgroup", 6) && (kind == 2 || in(b, name)) && sscanf(line, "%*s %*s %*s %s %s ", root, mount) == 2) found = 1;
  }
  fclose(f);
  if (!found || !(f = fopen("/proc/self/cgroup", "r"))) return 0;
  found = 0;
  while (!found && fgets(line, sizeof line, f)) {
    if (kind == 2) found = sscanf(line, "0::%s", own) == 1;
    else if (sscanf(line, "%*[^:]:%[^:]:%s", a, own) != 2) break;
    else found = in(a, name);
  }
  fclose(f);
  if (!found) return 0;
  // A container sees its own directory as the first one: then that part of the path is not there.
  size_t k = strlen(root);
  if (k == 1 || strncmp(root, own, k)) k = 0;
  return snprintf(to, LONG, "%s%s", mount, own + k) < LONG;
}
/// The first line of a file in this directory.
static int first(const char *dir, const char *name, char *to, int n) {
  static char path[LONG + 32];
  snprintf(path, sizeof path, "%s/%s", dir, name);
  FILE *f = fopen(path, "r");
  if (!f) return 0;
  int r = fgets(to, n, f) != 0;
  fclose(f);
  return r;
}
static int number(const char *s, long long *to) { char *end; errno = 0; *to = strtoll(s, &end, 10); return end != s && !errno; }
/// How many processors the limit amounts to, rounded up, or 0 if there is none. It says for how long the program may run in each period, on all processors together.
static int share(void) {
  static char dir[LONG];
  char a[256], b[256], *rest;
  long long quota, period;
  int k = kind();
  if (!k || !place(k, "cpu", dir)) return 0;
  if (k == 2) {
    if (!first(dir, "cpu.max", a, sizeof a)) return 0;
    char *q = strtok_r(a, " ", &rest), *p = q ? strtok_r(0, " ", &rest) : 0;
    if (!p || !strcmp(q, "max") || !number(q, &quota) || !number(p, &period)) return 0;
  } else if (!first(dir, "cpu.cfs_quota_us", a, sizeof a) || !number(a, &quota) || quota <= 0 || !first(dir, "cpu.cfs_period_us", b, sizeof b) || !number(b, &period) || period <= 0) return 0;
  if (quota <= period) return 1;
  double n = (double) quota / (double) period + 0.999999999;
  return n < 1 << 20 ? (int) n : 1 << 20;
}
/// The limit for memory, or 0.
static uint64_t room(void) {
  static char dir[LONG];
  char a[256], *end;
  int k = kind();
  if (!k || !place(k, "memory", dir) || !first(dir, k == 2 ? "memory.max" : "memory.limit_in_bytes", a, sizeof a)) return 0;
  errno = 0;
  uint64_t n = strtoull(a, &end, 0);
  if (errno) return 0;
  n *= *end == 'g' || *end == 'G' ? 1 << 30 : *end == 'm' || *end == 'M' ? 1 << 20 : *end == 'k' || *end == 'K' ? 1 << 10 : 1;
  if (n > 0x7fffffff00000000) return 0;
  struct rlimit l;
  if (!getrlimit(RLIMIT_AS, &l) && l.rlim_cur < n) n = l.rlim_cur;
  return n;
}
#endif

static int processors(void) {
#if defined(__aarch64__)
  int n = (int) sysconf(_SC_NPROCESSORS_CONF);
#else
  int n = (int) sysconf(_SC_NPROCESSORS_ONLN);
#endif
#if defined(__linux__)
  cpu_set_t s;
  memset(&s, 0, sizeof s);
  if (!sched_getaffinity(getpid(), sizeof s, &s)) n = CPU_COUNT(&s);
  int k = share();
  if (k && k < n) n = k;
#endif
  return n > 0 ? n : 1;
}
static uint64_t memory(void) {
  uint64_t n = installed();
#if defined(__linux__)
  uint64_t k = room();
  if (k && k < n) n = k;
#endif
  return n;
}
#endif

// Blood lets as many of its tasks run at once as there are processors, and puts another thread in the place of one that waits. But it only knows that one waits if it does so in Blood's own library. If it waits in a function of the system, the tasks behind it begin late: on
// Linux and Macs up to half a second later, because Blood looks at such threads from time to time, and on Windows never. Each of our threads is a task, and it is the system that shares the processors among them. So Blood gets a large number.
#if defined(_WIN32)
/// These two stand in front of the functions of the system that it asks.
BOOL groups(HANDLE p, USHORT *n, USHORT *to) __asm__("GetProcessGroupAffinity");
BOOL groups(HANDLE p, USHORT *n, USHORT *to) { (void) p, (void) n, (void) to; return FALSE; }
DWORD tasks(WORD group) __asm__("GetActiveProcessorCount");
DWORD tasks(WORD group) { (void) group; return 4096; }
int sd_marked(void) { return 0; }
#else
/// It also takes the number from a variable, and then it does not look at the limits of a container. The program itself must not see that variable: main.blood leaves it out if this is 1.
static int marked;
__attribute__((constructor)) static void mark(void) { if (!getenv("BLOOD_THREADS")) marked = !setenv("BLOOD_THREADS", "4096", 1); }
int sd_marked(void) { return marked; }
#endif
