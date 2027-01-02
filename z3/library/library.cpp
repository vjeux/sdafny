// Z3 for sDafny: the program that reads commands from its standard input (shell/main.cpp with `-smt2 -in`, shell/smtlib_frontend.cpp), in pieces. Each piece has whole commands. Between two pieces
// nothing is on the stack, so then all that this Z3 knows can be copied, and both go on from there. See bridge.c for the program around it.
#include "cmd_context/cmd_context.h"
#include "cmd_context/extra_cmds/dbg_cmds.h"
#include "cmd_context/extra_cmds/polynomial_cmds.h"
#include "cmd_context/extra_cmds/proof_cmds.h"
#include "cmd_context/extra_cmds/subpaving_cmds.h"
#include "muz/fp/dl_cmds.h"
#include "opt/opt_cmds.h"
#include "parsers/smt2/smt2parser.h"
#include "smt/smt2_extra_cmds.h"
#include "smt/smt_solver.h"
#include "solver/solver.h"
#include "util/env_params.h"
#include "util/memory_manager.h"
#include <iostream>
#include <istream>

namespace {
/// Reads from a piece of memory.
class piece : public std::istream {
    char const * m_at = nullptr;
    char const * m_end = nullptr;
protected:
    int look() override { return m_at < m_end ? static_cast<unsigned char>(*m_at) : -1; }
    void skip() override { ++m_at; }
    bool back() override { --m_at; return true; }
    size_t get_bytes(char * to, size_t n) override {
        if (n > static_cast<size_t>(m_end - m_at)) n = m_end - m_at;
        memcpy(to, m_at, n);
        m_at += n;
        return n;
    }
public:
    void set(char const * at, size_t n) { clear(); m_at = at; m_end = at + n; }
};
}

static cmd_context * g_context = nullptr;
static smt2::parser * g_parser = nullptr;
static piece * g_piece = nullptr;
static bool g_result = true;

extern "C" {

/// What the program does before it reads anything.
void sdz_begin() {
    memory::initialize(0);
    memory::exit_when_out_of_memory(true, "(error \"out of memory\")");
    env_params::updt_params();
    g_piece = new piece;
    g_context = alloc(cmd_context);
    cmd_context & ctx = *g_context;
    ctx.set_solver_factory(mk_smt_strategic_solver_factory());
    install_dl_cmds(ctx);
    install_dbg_cmds(ctx);
    install_polynomial_cmds(ctx);
    install_subpaving_cmds(ctx);
    install_opt_cmds(ctx);
    install_smt2_extra_cmds(ctx);
    install_proof_cmds(ctx);
}

/// Does what these `n` bytes say, whole commands of which the first one stands in line `line`. Gives back 0, or one more than the program would give back if this has ended it.
int sdz_run(char const * at, size_t n, int line) {
    // The parser is there before the first piece comes, so that this one has its line, too.
    if (!g_parser) { g_piece->set(at, 0); parse_smt2_commands_with_parser(g_parser, *g_context, *g_piece, false); }
    smt2::set_line(g_parser, line);
    g_piece->set(at, n);
    g_result = parse_smt2_commands_with_parser(g_parser, *g_context, *g_piece, false) && g_result;
    std::cout.flush();
    return smt2::is_over(g_parser) ? g_result ? 1 : 2 : 0;
}

/// What `(get-info :rlimit)` says.
unsigned long long sdz_steps() { return g_context->m().limit().count(); }

/// What the program does when nothing comes any more: the parser and the context go. That writes the last lines of files that an option has opened, such as `trace`.
void sdz_finish() {
    if (g_parser) smt2::free_parser(g_parser);
    g_parser = nullptr;
    dealloc(g_context);
    g_context = nullptr;
}

/// An exception that nobody has caught ends the program.
void sdz_escaped() {
    std::cout.flush();
    try {
        throw;
    }
    catch (z3_exception & ex) {
        std::cerr << "ERROR: " << ex.msg() << "\n";
        _Exit(ex.has_error_code() ? ex.error_code() : ERR_INTERNAL_FATAL);
    }
    catch (...) {
        std::cerr << "ERROR: exception\n";
        _Exit(ERR_INTERNAL_FATAL);
    }
}

}
