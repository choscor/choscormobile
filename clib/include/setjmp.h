#pragma once

typedef unsigned long jmp_buf[22];

extern "C"
{
int setjmp(jmp_buf place) __attribute__((returns_twice));
void longjmp(jmp_buf place, int result) __attribute__((noreturn));
}
