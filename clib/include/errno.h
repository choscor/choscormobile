#pragma once

#ifdef __APPLE__
#define choscormobile_errno __error
#else
#define choscormobile_errno __errno_location
#endif

#define ERANGE 34
#define errno (*choscormobile_errno())

extern "C" int* choscormobile_errno();
