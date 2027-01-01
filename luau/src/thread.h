#pragma once

#if __STDC_HOSTED__
#define ONE_PER_THREAD thread_local
#else
#define ONE_PER_THREAD
#endif
