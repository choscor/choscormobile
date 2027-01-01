#pragma once

#include <stddef.h>

extern "C"
{
void abort(void) __attribute__((noreturn));
void free(void* block);
void* malloc(size_t size);
void* realloc(void* block, size_t size);
double strtod(const char* text, char** end);
unsigned long strtoul(const char* text, char** end, int base);
unsigned long long strtoull(const char* text, char** end, int base);
}

inline int atoi(const char* text)
{
    return static_cast<int>(strtoul(text, nullptr, 10));
}

inline int abs(int value)
{
    return __builtin_abs(value);
}
