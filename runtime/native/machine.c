// What the machine has for this program: processors and memory. Dafny takes as many solvers as half of the processors, so the number has to be the one that .NET finds. In a container that may only use a part of the machine, the system still counts all of it,
// and the limits stand somewhere else: in files on Linux (cgroups), and in a job on Windows. This does what .NET 8.0.19 does, see GetCurrentProcessCpuCount in src/coreclr/utilcode/util.cpp, src/coreclr/pal/src/misc/cgroup.cpp and sysinfo.cpp,
// and GetRestrictedPhysicalMemoryLimit in src/coreclr/gc/unix/cgroup.cpp and src/coreclr/gc/windows/gcenv.windows.cpp.
#undef _GNU_SOURCE
#define _GNU_SOURCE
#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#endif
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/// A decimal number behind spaces and a sign, as `strtoll` reads it. What stands behind it goes to `end`. False if there is none, or if it is too large.
/// This is by hand, and so is the reading below, because with new headers of the C library `strtoll` and `sscanf` become functions that systems from before 2023 don't have.
static int number(const char *s, int64_t *to, const char **end) {
  while (*s == ' ' || (*s >= '\t' && *s <= '\r')) s++;
  int minus = *s == '-', some = 0;
  if (minus || *s == '+') s++;
  int64_t n = 0;
  for (; *s >= '0' && *s <= '9'; s++, some = 1) if (__builtin_mul_overflow(n, 10, &n) || __builtin_add_overflow(n, *s - '0', &n)) return 0;
  *to = minus ? -n : n;
  if (end) *end = s;
  return some;
}
/// The number that somebody has set for .NET, or 0.
static int told(void) {
  const char *v = getenv("DOTNET_PROCESSOR_COUNT");
  if (!v || !*v) v = getenv("COMPlus_PROCESSOR_COUNT");
  int64_t n;
  return v && number(v, &n, 0) && n > 0 && n <= 0xffff ? (int) n : 0;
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
/// Bytes that the program could still get without taking them from others. Very many if the system does not say that.
uint64_t sd_available(void) {
  MEMORYSTATUSEX m = {.dwLength = sizeof m};
  if (!GlobalMemoryStatusEx(&m)) return UINT64_MAX;
  return m.ullAvailPhys < m.ullAvailPageFile ? m.ullAvailPhys : m.ullAvailPageFile;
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
/// The next word of a line, or 0.
static char *word(char **rest) { return strtok_r(0, " \t\n", rest); }
/// Whether the name stands in a list with commas.
static int in(char *list, const char *name) {
  char *rest;
  for (char *w = strtok_r(list, ",", &rest); w; w = strtok_r(0, ",", &rest)) if (!strcmp(w, name)) return 1;
  return 0;
}
/// The directory with the limits of this program for `cpu` or `memory`. False if there is none.
static int place(int kind, const char *name, char *to) {
  static char line[LONG], mount[LONG], root[LONG], own[LONG];
  int found = 0;
  FILE *f = fopen("/proc/self/mountinfo", "r");
  if (!f) return 0;
  while (fgets(line, sizeof line, f)) {
    // ID PARENT DEVICE ROOT MOUNT … - TYPE SOURCE OPTIONS
    char *s = strstr(line, " - "), *w = line, *type, *options;
    if (!s) break;
    *s = 0, s += 3;
    type = word(&s), word(&s), options = word(&s);
    if (!type || !options) break;
    if (strncmp(type, "cgroup", 6) || (kind == 1 && !in(options, name))) continue;
    word(&w), word(&w), word(&w);
    char *r = word(&w), *m = word(&w);
    // The last one counts.
    if (r && m) strcpy(root, r), strcpy(mount, m), found = 1;
  }
  fclose(f);
  if (!found || !(f = fopen("/proc/self/cgroup", "r"))) return 0;
  found = 0;
  while (!found && fgets(line, sizeof line, f)) {
    // ID:LIST:PATH, and for the second kind 0::PATH
    char *list = strchr(line, ':'), *path = list ? strchr(list + 1, ':') : 0;
    if (!path) break;
    *list++ = 0, *path++ = 0;
    if (kind == 1 && !*list) break;
    found = kind == 2 ? !*list && !strcmp(line, "0") : in(list, name);
    char *w = word(&path);
    if (found) { if (!w) return fclose(f), 0; strcpy(own, w); }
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
/// How many processors the limit amounts to, rounded up, or 0 if there is none. It says for how long the program may run in each period, on all processors together.
static int share(void) {
  static char dir[LONG];
  char a[256], b[256], *rest;
  int64_t quota, period;
  int k = kind();
  if (!k || !place(k, "cpu", dir)) return 0;
  if (k == 2) {
    if (!first(dir, "cpu.max", a, sizeof a)) return 0;
    char *q = strtok_r(a, " ", &rest), *p = q ? strtok_r(0, " ", &rest) : 0;
    if (!p || !strcmp(q, "max") || !number(q, &quota, 0) || !number(p, &period, 0)) return 0;
  } else if (!first(dir, "cpu.cfs_quota_us", a, sizeof a) || !number(a, &quota, 0) || quota <= 0 || !first(dir, "cpu.cfs_period_us", b, sizeof b) || !number(b, &period, 0) || period <= 0) return 0;
  if (quota <= period) return 1;
  double n = (double) quota / (double) period + 0.999999999;
  return n < 1 << 20 ? (int) n : 1 << 20;
}
/// Files that say how much memory a container uses, if it has a limit, and how long its programs wait for memory. `old`: the first kind of cgroups, with other names.
static char inUse[LONG + 32], parts[LONG + 32], waits[LONG + 32];
static int old;
/// The limit for memory, or 0.
static uint64_t room(void) {
  static char dir[LONG];
  char a[256];
  const char *end;
  int64_t n;
  int k = kind();
  old = k == 1;
  if (!k || !place(k, "memory", dir)) return 0;
  if (!old) snprintf(waits, sizeof waits, "%s/memory.pressure", dir);
  if (!first(dir, k == 2 ? "memory.max" : "memory.limit_in_bytes", a, sizeof a)) return 0;
  // `max`, or a number that no machine has: there is no limit.
  if (!number(a, &n, &end) || n <= 0) return 0;
  n *= *end == 'g' || *end == 'G' ? 1 << 30 : *end == 'm' || *end == 'M' ? 1 << 20 : *end == 'k' || *end == 'K' ? 1 << 10 : 1;
  if (n > 0x7fffffff00000000) return 0;
  snprintf(inUse, sizeof inUse, "%s/%s", dir, old ? "memory.usage_in_bytes" : "memory.current");
  snprintf(parts, sizeof parts, "%s/memory.stat", dir);
  struct rlimit l;
  if (!getrlimit(RLIMIT_AS, &l) && l.rlim_cur < (uint64_t) n) return l.rlim_cur;
  return (uint64_t) n;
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
  if (k && k < n) n = k; else *inUse = 0;
#endif
  return n;
}
#if defined(__linux__)
/// The number behind a name at the beginning of a line, or 0.
static uint64_t entry(const char *path, const char *name) {
  char line[256];
  int64_t n = 0;
  size_t k = strlen(name);
  FILE *f = fopen(path, "r");
  if (!f) return 0;
  while (fgets(line, sizeof line, f)) if (!strncmp(line, name, k)) { if (!number(line + k, &n, 0)) n = 0; break; }
  fclose(f);
  return n > 0 ? (uint64_t) n : 0;
}
/// Bytes that the program could still get without taking them from others.
uint64_t sd_available(void) {
  // A container around this one can have a limit that is not to be seen here. But the system says how much of the last ten seconds some program here had to wait for memory: 5 % or more means that there is none.
  if (*waits && entry(waits, "some avg10=") >= 5) return 0;
  uint64_t n = entry("/proc/meminfo", "MemAvailable:") << 10;
  if (!n) n = UINT64_MAX;
  if (!*inUse) return n;
  // What the container uses includes copies of files that the system can drop.
  uint64_t used = entry(inUse, ""), spare = entry(parts, old ? "total_inactive_file " : "inactive_file ");
  uint64_t taken = used > spare ? used - spare : 0, rest = bytes > taken ? bytes - taken : 0;
  return rest < n ? rest : n;
}
#else
#include <mach/mach.h>
#include <sys/sysctl.h>
uint64_t sd_available(void) {
  static host_t host;
  if (!host) host = mach_host_self();
  // 1 is normal, and with more the system asks all programs to use less.
  int level = 1;
  size_t size = sizeof level;
  if (!sysctlbyname("kern.memorystatus_vm_pressure_level", &level, &size, 0, 0) && level > 1) return 0;
  vm_statistics64_data_t s;
  mach_msg_type_number_t n = HOST_VM_INFO64_COUNT;
  if (host_statistics64(host, HOST_VM_INFO64, (host_info64_t) &s, &n) != KERN_SUCCESS) return UINT64_MAX;
  return ((uint64_t) s.free_count + s.inactive_count + s.purgeable_count) * vm_kernel_page_size;
}
#endif
#endif
