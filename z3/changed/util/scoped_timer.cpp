/*++
Copyright (c) 2011 Microsoft Corporation

Module Name:

    scoped_timer.cpp

Author:

    Leonardo de Moura (leonardo) 2011-04-26.

--*/

// Changed for the port. In the original a thread waits until the time of a timer is over, and then calls its handler. In the port only the program around this Z3 has threads. This file tells it when the first timer ends, and it sets a mark at
// that time. Z3 asks for the mark wherever it asks its `reslimit` whether it may go on (rlimit.h), and calls the handler there. The handler of the original does nothing but set the number for which Z3 asks at the same places, so Z3 stops at the same one.

#include "util/scoped_timer.h"
#include "util/rlimit.h"
#include "util/gparams.h"
#include <chrono>
#include <climits>

struct scoped_timer_state {
    event_handler *                       eh;
    std::chrono::steady_clock::time_point end;
    bool                                  over;
    scoped_timer_state *                  next;
};

// The program around this one can end it at any time: here it does.
extern "C" void sdz_look();
// The mark shall be set at this time, in nanoseconds of the steady clock. 0: no timer runs.
extern "C" void sdz_alarm(long long at);
// The timers that run, the youngest one first. If there is a time limit, the last one belongs to the whole command. Without one it belongs to a tactic that tries something for some seconds, and then the command goes on.
static scoped_timer_state * g_running = nullptr;
// Its time is over.
static bool g_over = false;
// How many steps this Z3 has taken, see library.cpp. And the command ends, if the program around this one agrees: then this does not come back.
extern "C" unsigned long long sdz_steps();
extern "C" void sdz_stop(unsigned long long steps);

static bool has_limit() {
    unsigned ms = gparams::get_ref().get_uint("timeout", 0);
    return ms != 0 && ms != UINT_MAX;
}

static void set_alarm() {
    scoped_timer_state * first = nullptr;
    for (scoped_timer_state * s = g_running; s; s = s->next)
        if (!s->over && (!first || s->end < first->end))
            first = s;
    sdz_alarm(first ? std::chrono::duration_cast<std::chrono::nanoseconds>(first->end.time_since_epoch()).count() : 0);
}

void look_at_timers() {
    sdz_look();
    auto now = std::chrono::steady_clock::now();
    for (scoped_timer_state * s = g_running; s; s = s->next) {
        if (!s->over && now >= s->end) {
            s->over = true;
            s->eh->operator()(TIMEOUT_EH_CALLER);
        }
        if (s->over && !s->next && has_limit())
            g_over = true;
    }
    set_alarm();
}

// For steps that take long and never ask whether they may go on: those with long numbers, see mpn.cpp. In the original the handler is called at this time, too, but the step goes on to its end.
void look_at_time() {
    if (sdz_late())
        look_at_timers();
    if (g_over)
        sdz_stop(sdz_steps());
}

scoped_timer::scoped_timer(unsigned ms, event_handler * eh) {
    if (ms == 0 || ms == UINT_MAX)
        return;
    s = new scoped_timer_state;
    init_state(ms, eh);
}

scoped_timer::~scoped_timer() {
    if (!s)
        return;
    scoped_timer_state ** p = &g_running;
    while (*p != s)
        p = &(*p)->next;
    *p = s->next;
    delete s;
    if (!g_running)
        g_over = false;
    set_alarm();
}

void scoped_timer::initialize() {
}

void scoped_timer::finalize() {
}

void scoped_timer::init_state(unsigned ms, event_handler * eh) {
    s->eh = eh;
    s->end = std::chrono::steady_clock::now() + std::chrono::milliseconds(ms);
    s->over = false;
    s->next = g_running;
    g_running = s;
    set_alarm();
}
