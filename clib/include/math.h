#pragma once

#define HUGE_VAL __builtin_huge_val()
#define INFINITY __builtin_inff()
#define NAN __builtin_nanf("")
#define isnan(value) __builtin_isnan(value)
#define isinf(value) __builtin_isinf(value)
#define signbit(value) __builtin_signbit(value)
#define isfinite(value) __builtin_isfinite(value)

extern "C"
{
double acos(double value);
double asin(double value);
double atan(double value);
double atan2(double y, double x);
double ceil(double value);
double cos(double value);
double cosh(double value);
double exp(double value);
double fabs(double value);
double floor(double value);
double fmod(double value, double divisor);
double frexp(double value, int* exponent);
double ldexp(double value, int exponent);
double log(double value);
double log10(double value);
double log2(double value);
double modf(double value, double* whole);
double pow(double base, double exponent);
double round(double value);
double sin(double value);
double sinh(double value);
double sqrt(double value);
double tan(double value);
double tanh(double value);
double trunc(double value);
float ceilf(float value);
float fabsf(float value);
float floorf(float value);
float fmodf(float value, float divisor);
float roundf(float value);
float sqrtf(float value);
}
