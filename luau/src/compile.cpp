#include "luacode.h"

#include "text.h"

#include <stdlib.h>

extern "C" char* choscormobile_compile(Text source, size_t* length)
{
    lua_CompileOptions options = {};
    options.optimizationLevel = 1;
    options.debugLevel = 1;
    return luau_compile(source.start, source.length, &options, length);
}

extern "C" void choscormobile_compile_free(char* bytecode)
{
    free(bytecode);
}
