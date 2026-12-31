#include <stdint.h>
#include <stddef.h>
typedef struct Solver Solver;
int32_t sdz_new(void);
int32_t sdz_say(int32_t, const uint16_t *, uint64_t);
void sdz_wait(int32_t);
int32_t sdz_broken(void);
void sdz_end(int32_t, int64_t);
int32_t sdz_step(int32_t);
uint64_t sdz_line(int32_t, uint16_t *);
int32_t sdz_code(int32_t);
void sdz_free(int32_t);
void sdz_counts(size_t *);
