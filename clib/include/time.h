#pragma once

#define CLOCKS_PER_SEC 1000000L

typedef long clock_t;
typedef long time_t;

extern "C"
{
clock_t clock(void);
time_t time(time_t* result);
}
