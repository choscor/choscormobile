#pragma once

#include <stdarg.h>
#include <stddef.h>

struct FILE;

#define stdout static_cast<FILE*>(nullptr)

inline size_t fwrite(const void*, size_t, size_t count, FILE*)
{
    return count;
}

inline int fputc(int letter, FILE*)
{
    return letter;
}

extern "C"
{
int snprintf(char* room, size_t size, const char* format, ...) __attribute__((format(printf, 3, 4)));
int vsnprintf(char* room, size_t size, const char* format, va_list values);
}
