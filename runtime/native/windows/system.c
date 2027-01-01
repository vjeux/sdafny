// What .NET's library gets on Windows instead of some functions of the system: the program can only read and write memory in its own block, so what they give it has to lie there. See ../memory.c for `sd_malloc`.
#define WIN32_LEAN_AND_MEAN
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <stdint.h>
#include <string.h>

void *sd_malloc(size_t n);
void sd_free(void *p);

void *sd_LocalAlloc(uint32_t flags, size_t n) { void *p = sd_malloc(n); if (!p) SetLastError(ERROR_NOT_ENOUGH_MEMORY); else if (flags & LMEM_ZEROINIT) memset(p, 0, n); return p; }
void *sd_LocalFree(void *p) { sd_free(p); return 0; }
void *sd_CoTaskMemAlloc(size_t n) { return sd_malloc(n); }
void sd_CoTaskMemFree(void *p) { sd_free(p); }

/// A copy of all variables.
wchar_t *sd_GetEnvironmentStringsW(void) {
  wchar_t *e = GetEnvironmentStringsW(), *p = 0;
  if (!e) return 0;
  size_t n = 0;
  while (e[n]) n += wcslen(e + n) + 1;
  if ((p = sd_malloc((n + 1) * sizeof *p))) memcpy(p, e, (n + 1) * sizeof *p);
  FreeEnvironmentStringsW(e);
  return p;
}
int32_t sd_FreeEnvironmentStringsW(wchar_t *p) { sd_free(p); return 1; }

/// The text of an error. Where the system shall find the memory for it, it comes from here.
int32_t sd_FormatMessageW(uint32_t flags, void *source, uint32_t id, uint32_t language, void *to, uint32_t n, void *arguments) {
  if (!(flags & FORMAT_MESSAGE_ALLOCATE_BUFFER)) return (int32_t) FormatMessageW(flags, source, id, language, to, n, arguments);
  wchar_t *own = 0, *p = 0;
  DWORD k = FormatMessageW(flags, source, id, language, (wchar_t *) &own, n, arguments);
  if (k && (p = sd_malloc((k + 1) * sizeof *p))) memcpy(p, own, (k + 1) * sizeof *p);
  LocalFree(own);
  *(wchar_t **) to = p;
  return p ? (int32_t) k : 0;
}

/// The program speaks English, as on the other systems: see runtime/net/culture.blood. So it finds no other language here.
int32_t sd_GetUserPreferredUILanguages(uint32_t flags, uint32_t *count, wchar_t *to, uint32_t *n) { (void) flags, (void) to; *count = *n = 0; return 0; }

/// Waits for one of these, or for all of them. The answer is that of the system.
int32_t sd_wait(const int64_t *list, uint32_t n, uint32_t all, int32_t ms) {
  HANDLE h[MAXIMUM_WAIT_OBJECTS];
  if (n > MAXIMUM_WAIT_OBJECTS) return -1;
  for (uint32_t i = 0; i < n; i++) h[i] = (HANDLE) list[i];
  return (int32_t) WaitForMultipleObjectsEx(n, h, all != 0, ms < 0 ? INFINITE : (DWORD) ms, FALSE);
}
int32_t sd_signal(int64_t h, int64_t other, int32_t ms) { return (int32_t) SignalObjectAndWait((HANDLE) h, (HANDLE) other, ms < 0 ? INFINITE : (DWORD) ms, FALSE); }

/// The time in units of 100 nanoseconds since the year 1, as .NET has it. What the system counts can have leap seconds in it, so the date and the time of day come from the system, too. In a leap second .NET stays at the end of the one before.
int64_t sd_utc(void) {
  enum { SECOND = 10000000 };
  FILETIME f;
  SYSTEMTIME s;
  GetSystemTimePreciseAsFileTime(&f);
  int64_t t = (int64_t) f.dwHighDateTime << 32 | f.dwLowDateTime;
  if (!FileTimeToSystemTime(&f, &s)) return t + 504911232000000000;
  // Days since the year 1, with the year beginning in March.
  int64_t y = s.wMonth > 2 ? s.wYear : s.wYear - 1, m = s.wMonth > 2 ? s.wMonth - 3 : s.wMonth + 9, d = y * 365 + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + s.wDay - 307;
  int64_t minute = (d * 1440 + s.wHour * 60 + s.wMinute) * 60 * SECOND;
  return s.wSecond > 59 ? minute + 60ll * SECOND - 1 : minute + (int64_t) s.wSecond * SECOND + s.wMilliseconds * 10000 + t % 10000;
}
/// Where files for a short time go. Since Windows 11 there is a better function for it.
uint32_t sd_temp(uint32_t n, wchar_t *to) {
  typedef DWORD (WINAPI *Ask)(DWORD, LPWSTR);
  Ask ask = (Ask) (void *) GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetTempPath2W");
  return ask ? ask(n, to) : GetTempPathW(n, to);
}
/// The processor that the system runs on, with .NET's numbers: 0 for x86, 1 for x64, 3 for ARM with 64 bits. This program can run on the last one, too, where the system translates it.
int32_t sd_processor(void) {
  USHORT own = 0, real = 0;
  if (!IsWow64Process2(GetCurrentProcess(), &own, &real)) return 1;
  return real == IMAGE_FILE_MACHINE_ARM64 ? 3 : real == IMAGE_FILE_MACHINE_I386 ? 0 : 1;
}
