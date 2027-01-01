#include "Luau/BytecodeBuilder.h"
#include "Luau/Compiler.h"
#include "Luau/Parser.h"
#include "Luau/StringUtils.h"

#include "text.h"
#include "thread.h"

#include <stdlib.h>
#include <string.h>

#ifdef __APPLE__
#define SYMBOL_PREFIX "_"
#else
#define SYMBOL_PREFIX ""
#endif

LUAU_FASTINT(LuauRecursionLimit)

struct Workshop;

extern "C"
{
bool choscormobile_attempt(void (*work)(void*), void* context);
[[noreturn]] void choscormobile_give_up();
void* choscormobile_workshop_take(Workshop* workshop, size_t size);
void choscormobile_workshop_return(Workshop* workshop, void* block);

extern const char choscormobile_parse_error[] __asm__(SYMBOL_PREFIX "_ZTIN4Luau10ParseErrorE");
extern const char choscormobile_compile_error[] __asm__(SYMBOL_PREFIX "_ZTIN4Luau12CompileErrorE");
}

namespace
{

constexpr int kDeepestNesting = 250;

struct Request
{
    Text source;
    Text* output;
};

ONE_PER_THREAD Workshop* open_workshop = nullptr;
ONE_PER_THREAD Text* open_output = nullptr;

void hand_over(const std::string& bytecode)
{
    char* copy = static_cast<char*>(operator new(bytecode.size()));
    memcpy(copy, bytecode.data(), bytecode.size());
    *open_output = {copy, bytecode.size()};
}

template<typename Error>
void explain(const void* error)
{
    const Error& mistake = *static_cast<const Error*>(error);
    const int line = mistake.getLocation().begin.line + 1;
    hand_over(Luau::BytecodeBuilder::getError(Luau::format(":%d: %s", line, mistake.what())));
}

void compile(void* context)
{
    const Request& request = *static_cast<Request*>(context);
    FInt::LuauRecursionLimit.value = kDeepestNesting;
    Luau::CompileOptions options;
    options.optimizationLevel = 1;
    options.debugLevel = 1;
    hand_over(Luau::compile(std::string(request.source.start, request.source.length), options));
}

}

void* operator new(size_t size)
{
    void* block = choscormobile_workshop_take(open_workshop, size);
    if (!block)
        choscormobile_give_up();
    return block;
}

void operator delete(void* block) noexcept
{
    choscormobile_workshop_return(open_workshop, block);
}

void operator delete(void* block, size_t) noexcept
{
    choscormobile_workshop_return(open_workshop, block);
}

extern "C"
{

void* _ZTVN10__cxxabiv117__class_type_infoE[3];
void* _ZTVN10__cxxabiv120__si_class_type_infoE[3];

void* __cxa_allocate_exception(size_t size) noexcept
{
    return operator new(size);
}

[[noreturn]] void __cxa_throw(void* error, void* type, void (*)(void*))
{
    if (type == choscormobile_parse_error)
        explain<Luau::ParseError>(error);
    else if (type == choscormobile_compile_error)
        explain<Luau::CompileError>(error);
    choscormobile_give_up();
}

[[noreturn]] void __cxa_pure_virtual()
{
    abort();
}

void choscormobile_compile(Workshop* workshop, Text source, Text* output)
{
    Request request = {source, output};
    open_workshop = workshop;
    open_output = output;
    choscormobile_attempt(compile, &request);
    open_workshop = nullptr;
    open_output = nullptr;
}

}
