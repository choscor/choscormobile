#pragma once

#include <stddef.h>

extern "C"
{
void* memchr(const void* block, int value, size_t size);
int memcmp(const void* one, const void* other, size_t size);
void* memcpy(void* to, const void* from, size_t size);
void* memmove(void* to, const void* from, size_t size);
void* memset(void* block, int value, size_t size);
char* strcat(char* to, const char* from);
char* strchr(const char* text, int letter);
int strcmp(const char* one, const char* other);
char* strcpy(char* to, const char* from);
size_t strcspn(const char* text, const char* letters);
size_t strlen(const char* text);
char* strncat(char* to, const char* from, size_t size);
int strncmp(const char* one, const char* other, size_t size);
char* strncpy(char* to, const char* from, size_t size);
char* strpbrk(const char* text, const char* letters);
char* strrchr(const char* text, int letter);
size_t strspn(const char* text, const char* letters);
}
