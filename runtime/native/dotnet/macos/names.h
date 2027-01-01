// What these functions answer has to lie in the block that the program knows, see ../../memory.c. All C sources of the runtime begin with this file. The headers come first: they give some of these functions other names for the linker.
#pragma once
#include <dirent.h>
#include <malloc/malloc.h>
#include <stdlib.h>
#include <string.h>
void *sd_malloc(size_t n);
void *sd_calloc(size_t n, size_t size);
void *sd_realloc(void *p, size_t n);
void sd_free(void *p);
size_t sd_malloc_size(void *p);
char *sd_strdup(const char *s);
char *sd_realpath(const char *path, char *to);
DIR *sd_opendir(const char *path);
struct dirent *sd_readdir(DIR *dir);
int sd_closedir(DIR *dir);
#define malloc sd_malloc
#define calloc sd_calloc
#define realloc sd_realloc
#define free sd_free
#define malloc_size sd_malloc_size
#define strdup sd_strdup
#define realpath sd_realpath
#define opendir sd_opendir
#define readdir sd_readdir
#define closedir sd_closedir
