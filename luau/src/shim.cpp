#include "lua.h"
#include "lualib.h"

#include "text.h"
#include "thread.h"

#include <setjmp.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

using Print = void (*)(void* context, const char* text, size_t length);
using Move = void* (*)(void* block, size_t old_size, size_t new_size);

struct Engine
{
    lua_State* state;
    size_t memory_used;
    size_t memory_limit;
    uint64_t steps_left;
    Move move;
    Print print;
    void* context;
};

namespace
{

ONE_PER_THREAD jmp_buf* way_out = nullptr;

constexpr const char* kModules = "choscormobile.modules";
constexpr const char* kResults = "choscormobile.results";

struct Library
{
    const char* name;
    lua_CFunction open;
};

constexpr const char* kRemoved[] = {"getfenv", "setfenv", "newproxy", "gcinfo", "collectgarbage"};

constexpr Library kLibraries[] = {
    {"", luaopen_base},
    {LUA_COLIBNAME, luaopen_coroutine},
    {LUA_TABLIBNAME, luaopen_table},
    {LUA_STRLIBNAME, luaopen_string},
    {LUA_MATHLIBNAME, luaopen_math},
    {LUA_DBLIBNAME, luaopen_debug},
    {LUA_UTF8LIBNAME, luaopen_utf8},
    {LUA_BITLIBNAME, luaopen_bit32},
    {LUA_BUFFERLIBNAME, luaopen_buffer},
    {LUA_VECLIBNAME, luaopen_vector},
};

struct AddRequest
{
    Text name;
    Text bytecode;
};

struct CallRequest
{
    Text module;
    Text entry;
    Text argument;
};

Engine& engine_of(lua_State* state)
{
    return *static_cast<Engine*>(lua_callbacks(state)->userdata);
}

void* allocate(void* context, void* block, size_t old_size, size_t new_size)
{
    Engine& engine = *static_cast<Engine*>(context);
    const size_t others = engine.memory_used - old_size;
    if (new_size == 0)
    {
        engine.move(block, old_size, 0);
        engine.memory_used = others;
        return nullptr;
    }
    if (new_size > old_size && (others > engine.memory_limit || new_size > engine.memory_limit - others))
        return nullptr;
    void* moved = engine.move(block, old_size, new_size);
    if (moved)
        engine.memory_used = others + new_size;
    return moved;
}

void count_step(lua_State* state, int collecting)
{
    if (collecting >= 0)
        return;
    Engine& engine = engine_of(state);
    if (engine.steps_left == 0)
    {
        lua_rawcheckstack(state, 2);
        luaL_error(state, "the app was busy for too long");
    }
    engine.steps_left--;
}

int print(lua_State* state)
{
    const int count = lua_gettop(state);
    luaL_Strbuf line;
    luaL_buffinit(state, &line);
    for (int index = 1; index <= count; index++)
    {
        if (index > 1)
            luaL_addchar(&line, ' ');
        luaL_tolstring(state, index, nullptr);
        luaL_addvalue(&line);
    }
    luaL_pushresult(&line);
    size_t length = 0;
    const char* text = lua_tolstring(state, -1, &length);
    Engine& engine = engine_of(state);
    engine.print(engine.context, text, length);
    return 0;
}

void resolve(lua_State* state)
{
    const char* wanted = luaL_checkstring(state, 1);
    if (wanted[0] != '.')
        return;
    lua_Debug caller = {};
    lua_getinfo(state, 1, "s", &caller);
    const char* from = caller.source ? caller.source : "";
    if (*from == '=')
        ++from;
    const char* cut = strrchr(from, '/');
    size_t length = cut ? size_t(cut - from) : strlen(from);
    char path[256];
    const char* rest = wanted;
    bool fits = length < sizeof(path);
    if (fits)
        memcpy(path, from, length);
    while (fits && *rest)
    {
        size_t step = strcspn(rest, "/");
        if (step == 2 && rest[0] == '.' && rest[1] == '.')
        {
            while (length > 0 && path[length - 1] != '/')
                --length;
            if (length == 0)
                luaL_error(state, "'%s' is outside the app", wanted);
            --length;
        }
        else if (!(step == 1 && rest[0] == '.'))
        {
            fits = length + step + 1 < sizeof(path);
            if (fits)
            {
                path[length++] = '/';
                memcpy(path + length, rest, step);
                length += step;
            }
        }
        rest += step;
        if (*rest == '/')
            ++rest;
    }
    if (!fits)
        luaL_error(state, "the module name is too long");
    lua_pushlstring(state, path, length);
    lua_replace(state, 1);
}

int require(lua_State* state)
{
    resolve(state);
    const char* name = luaL_checkstring(state, 1);
    lua_settop(state, 1);
    lua_getfield(state, LUA_REGISTRYINDEX, kResults);
    lua_pushvalue(state, 1);
    lua_rawget(state, 2);
    if (lua_isboolean(state, -1))
        luaL_error(state, "module '%s' needs itself to load", name);
    if (!lua_isnil(state, -1))
        return 1;
    lua_pop(state, 1);

    lua_getfield(state, LUA_REGISTRYINDEX, kModules);
    lua_pushvalue(state, 1);
    lua_rawget(state, -2);
    if (!lua_isfunction(state, -1))
        luaL_error(state, "there is no module '%s'", name);
    lua_pushvalue(state, 1);
    lua_pushboolean(state, 1);
    lua_rawset(state, 2);
    lua_call(state, 0, 1);
    if (!lua_istable(state, -1) && !lua_isfunction(state, -1))
        luaL_error(state, "module '%s' must return a table or a function", name);
    lua_pushvalue(state, 1);
    lua_pushvalue(state, -2);
    lua_rawset(state, 2);
    return 1;
}

int prepare(lua_State* state)
{
    for (const Library& library : kLibraries)
    {
        lua_pushcfunction(state, library.open, nullptr);
        lua_pushstring(state, library.name);
        lua_call(state, 1, 0);
    }
    lua_pushcfunction(state, print, "print");
    lua_setglobal(state, "print");
    lua_pushcfunction(state, require, "require");
    lua_setglobal(state, "require");
    for (const char* name : kRemoved)
    {
        lua_pushnil(state);
        lua_setglobal(state, name);
    }
    lua_newtable(state);
    lua_setfield(state, LUA_REGISTRYINDEX, kModules);
    lua_newtable(state);
    lua_setfield(state, LUA_REGISTRYINDEX, kResults);
    luaL_sandbox(state);
    return 0;
}

int add(lua_State* state)
{
    const AddRequest& request = *static_cast<const AddRequest*>(lua_tolightuserdata(state, 1));
    lua_getfield(state, LUA_REGISTRYINDEX, kModules);
    lua_pushlstring(state, request.name.start, request.name.length);
    lua_State* thread = lua_newthread(state);
    luaL_sandboxthread(thread);
    lua_pushfstring(state, "=%s", lua_tostring(state, 3));
    if (luau_load(thread, lua_tostring(state, -1), request.bytecode.start, request.bytecode.length, 0) != 0)
    {
        lua_xmove(thread, state, 1);
        lua_error(state);
    }
    lua_settop(state, 3);
    lua_xmove(thread, state, 1);
    lua_rawset(state, 2);
    return 0;
}

int call(lua_State* state)
{
    const CallRequest& request = *static_cast<const CallRequest*>(lua_tolightuserdata(state, 1));
    lua_getglobal(state, "require");
    lua_pushlstring(state, request.module.start, request.module.length);
    lua_call(state, 1, 1);
    luaL_checktype(state, -1, LUA_TTABLE);
    lua_pushlstring(state, request.entry.start, request.entry.length);
    lua_rawget(state, -2);
    lua_pushlstring(state, request.argument.start, request.argument.length);
    lua_call(state, 1, 1);
    if (!lua_isstring(state, -1))
        luaL_error(state, "the entry must return text");
    return 1;
}

bool run(Engine& engine, lua_CFunction function, void* request, uint64_t steps, Text* output)
{
    lua_State* state = engine.state;
    engine.steps_left = steps;
    lua_settop(state, 0);
    lua_pushcfunction(state, function, nullptr);
    lua_pushlightuserdata(state, request);
    const bool succeeded = lua_pcall(state, 1, 1, 0) == 0;
    *output = {"", 0};
    if (lua_type(state, -1) == LUA_TSTRING)
        output->start = lua_tolstring(state, -1, &output->length);
    return succeeded;
}

}

extern "C" bool choscormobile_attempt(void (*work)(void*), void* context)
{
    jmp_buf place;
    way_out = &place;
    const bool succeeded = setjmp(place) == 0;
    if (succeeded)
        work(context);
    way_out = nullptr;
    return succeeded;
}

extern "C" [[noreturn]] void choscormobile_give_up()
{
    if (!way_out)
        abort();
    longjmp(*way_out, 1);
}

extern "C" void choscormobile_engine_free(Engine* engine)
{
    if (engine->state)
        lua_close(engine->state);
    engine->move(engine, sizeof(Engine), 0);
}

extern "C" Engine* choscormobile_engine_new(size_t memory_limit, Move move, Print print_line, void* context)
{
    Engine* engine = static_cast<Engine*>(move(nullptr, 0, sizeof(Engine)));
    if (!engine)
        return nullptr;
    *engine = {nullptr, 0, memory_limit, UINT64_MAX, move, print_line, context};
    engine->state = lua_newstate(allocate, engine);
    if (engine->state)
    {
        lua_callbacks(engine->state)->userdata = engine;
        if (lua_cpcall(engine->state, prepare, nullptr) == 0)
        {
            lua_callbacks(engine->state)->interrupt = count_step;
            return engine;
        }
    }
    choscormobile_engine_free(engine);
    return nullptr;
}

extern "C" bool choscormobile_engine_load(Engine* engine, Text name, Text bytecode, Text* output)
{
    AddRequest request = {name, bytecode};
    return run(*engine, add, &request, UINT64_MAX, output);
}

extern "C" bool choscormobile_engine_call(Engine* engine, Text module, Text entry, Text argument, uint64_t steps, Text* output)
{
    CallRequest request = {module, entry, argument};
    return run(*engine, call, &request, steps, output);
}

extern "C" void choscormobile_engine_collect(Engine* engine)
{
    lua_gc(engine->state, LUA_GCCOLLECT, 0);
}

extern "C" size_t choscormobile_engine_memory(const Engine* engine)
{
    return engine->memory_used;
}
