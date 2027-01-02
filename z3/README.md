# Z3 inside of sDafny

**It gives the same answers as the official Z3 and takes less time,** so it is what the releases of sDafny have. The steps in [the main README](../README.md#build) leave it out, because they are shorter that way; the ones [below](#build) make the same program as a release.

Dafny starts [Z3](https://github.com/Z3Prover/z3) 4.12.1 as a program of its own, writes questions to it and reads its answers. sDafny can have it as a part of the program. It is still Z3: a translator turns its C++ sources into Blood, function by function, and nothing of its search is written anew. So it searches in the same steps, with the same counts for `rlimit`, and gives the same answers.

It answers where Dafny would use the Z3 that lies beside it. If a file is there, or somebody names one with `--solver-path`, sDafny starts that one as before.

## Two builds of one source

- **`small`:** a pointer takes 4 bytes in memory. Z3's data is full of pointers, so it gets smaller, and the processor finds more of it nearby. That makes it faster, but there are only 4 GB.
- **`wide`:** a pointer takes 8 bytes, as in the original.

Each question goes to `small`. If something comes that Boogie does not send by itself, such as an option that a user has set, `wide` answers from then on: such options can write files, and `wide` does all that the original does. And in three cases `small` cannot go on. Then `wide` reads the question from its beginning and says only what has not been said yet:

- its memory is full,
- Z3 asks how much memory it uses. That happens in a few of its strategies. The number would be another one than in the original, and that could change the search,
- Blood ends it, because an index is wrong. That has not come up.

**`wide` begins early.** When `small` has used 512 MB for one question, it looks at the clock: if it goes on like that, will it be full before its time is over? If so, `wide` begins with the same question in another thread, while `small` goes on. If `small` finds an answer first, that one counts, and `wide` ends. If `small` gets full, what `wide` finds counts, and only the time until it began is lost. That happens only while the machine has processors and memory that nobody else needs.

`wide` can use three quarters of the machine's memory. A single table of Z3 can't have more than 4 GB, in the original neither: then Z3 says `unknown` and goes on with the next question. Two of 30,846 programs from the internet come to that.

## What it saves

- **No text goes through a pipe,** and no process starts and ends.
- **A beginning is read once.** Many questions begin with the same options, definitions and axioms. All of Z3's memory is one piece, so a copy of that piece is another Z3 that goes on from there. A beginning is kept only if Z3 has said nothing about it, because a warning has to come each time. All copies together take at most 1 GB, or a 32nd of the machine's memory if that is less.

## How it is checked

- **Whole sessions.** [`sessions`](../tools/README.md) records all that Boogie writes to one Z3, from its start to its end, gives it to this one and to the official one, and compares what they say, letter by letter. That includes how many steps each search has taken. Of 906 sessions with 7,575 questions, 902 are the same. In the other four, a question ends at its time limit, and the official Z3 says something else each time, too.
- **On other ways.** The same 906 sessions once more with all of it in `wide`, with a jump from `small` to `wide` in the middle of each third piece of text, with a `small` that has only 24 MB, and with a `wide` that begins early every time, with a `small` that gets full afterwards and with one that doesn't. Each time, the same 901 or 902 are the same.
- **Sessions with mistakes:** wrong commands and options, brackets too many or too few, commands in the wrong place. Of 3,000, 2,324 are the same and 675 are refused with a message, for the reason [below](#what-is-different-from-the-original). In the last one, the official Z3 is not the same twice.
- **Z3's own regression files.** 1,011 of 1,044 are the same. 28 take the official Z3 more than a minute, 4 are refused, and one uses threads inside of Z3.
- **Against Clang.** `tests/audit.cpp` compares the Blood code with what Clang makes of each source file: 94,000 functions with 547,000 calls, 2,242 `throw`s, 921 handlers and 26,600 texts. Everything is in the Blood code, too, except for calls that do nothing. In `small`, some functions that are kept in a variable need no block of memory of their own, because they are half as large there.
- **Whole programs.** All 30,846 programs from the internet, with proofs: see [the corpus](../tests/corpus/README.md#with-the-real-z3).

## How fast it is

Measured with sDafny on all 30,846 programs from the internet, once with this Z3 and once with the official one:

- **All together** 126,992 seconds by the clock instead of 138,968, 9% less. In the middle it is 0.16 seconds instead of 0.18, on a machine with many others at work.
- **Where no proof reaches its time limit,** 17% less by the clock and 25% less processor time. These are 15,271 of the 15,808 programs for which both are known one by one.
- **The 309 hardest** took 55,975 seconds instead of 62,770.
- **Some are slower:** 387 of the 15,808 by more than half a second and 5%, and 1,091 are faster by as much. On a quiet machine the five worst take as long as with the official one, but for one: 311 seconds instead of 207.
- **When `small` is full,** its work was for nothing, and `wide`, which is 15 to 20% slower, begins anew. That came up in 56 of 29,628 programs. Since `wide` begins early, most of that time is saved.
- **It needs more memory,** because all solvers are in one process and each keeps copies of its beginnings.

[Numbers with many digits](changed/util/mpn.cpp) are multiplied with two digits at a time and written as text about 50 times as fast. The original gets those from a part in assembler.

## What is where

- **`translator/`** reads the syntax tree that Clang makes of a C++ file, with all types resolved and all templates filled in, and writes Blood. It comes from [sTLA+](https://github.com/vjeux/stlaplus/tree/main/cpp), and the page there says how C++ is represented. New here: `pointers 4`.
- **`runtime/`** has memory, exceptions, the C library, and the parts of the C++ library that Z3 uses, also from sTLA+. `mem.blood` is the memory with pointers of 8 bytes, `mem32.blood` the one with 4.
- **`changed/`, `changed-small/`** are the files of Z3 that are not translated as they are. The change and its reason stand in each of them.
- **`library/`** is what `main` does in Z3's program, as functions for another program.
- **`small/`, `wide/`** say how each build is translated and what other programs can call, and have a profile for the compiler.
- **`bridge/`** connects both with sDafny: threads, copies, time limits, and the way from one to the other. It is C, because it needs memory from the system, and locks. `system.h` has what is different on Linux, Macs and Windows.
- **`inside/`** stands for Z3's process in the translated Dafny. Boogie writes to it and reads lines from it as before.
- **`tests/`:** see below.

The Blood code itself is not here: it is 3,300 files with 180 MB, and the steps below write it in less than a minute.

## Build

You need Clang 23 with its headers and libraries (`CLANG` is its directory), Python, and the sources of Z3 4.12.1. `cargo build --release --manifest-path tools/Cargo.toml` makes the program `z3` that does each step. Call it in the main directory of this repository:

```
git clone --depth 1 --branch z3-4.12.1 https://github.com/Z3Prover/z3 Z3
(cd Z3 && python3 scripts/mk_make.py --build=build)
mkdir WORK
tools/target/release/z3 translator CLANG
tools/target/release/z3 write Z3/src WORK
tools/target/release/z3 build WORK small
tools/target/release/z3 build WORK wide
```

Then sDafny is translated with one more directory, `z3/inside`, and gets both libraries before it is compiled:

```
translator/target/release/translator write runtime,boogie,dafny,server,z3/inside out $DAFNY/Dafny.dll $DAFNY
tools/target/release/z3 join WORK out
(cd out && blood build -o ../sdafny)
ln -s $DAFNY/DafnyPrelude.bpl $DAFNY/DafnyRuntime.dll $DAFNY/DafnyLanguageServer.appsettings.json .
```

For another system, `z3 build` and `z3 join` take one more word: `macos-arm64`, `macos-x64` or `windows-x64`. Blood can't make a library with everything in it for those on Linux. So the tool makes a shared one, keeps the pieces that the linker has put together for it, and gives their names an ending, so that the two libraries and the program don't get into each other's way.

To make a profile again, compile each library as a shared one with `--pgo generate`, link `tests/library.c` with both, and give it recorded sessions, each in a process of its own (threads would share the counters, which makes them wrong and very slow). For `wide`, set `LOSE=1`. Then `llvm-profdata merge -sparse`.

## What is different from the original

- **If Z3 crashes,** sDafny ends with it, because both are one program. Dafny keeps running then, but in the case that we made for this it was still waiting for an answer when we stopped it after 90 seconds. None of the 30,846 programs from the internet comes to that. With `--solver-path`, sDafny starts the official one, as Dafny does.
- **The order of functions in `(get-model)`,** from the second question on, because each question begins with a small table of names. Dafny sorts them before it shows a counterexample. Only `--solver-option VERBOSITY=2` prints them as they come.
- **Time limits.** In the original a thread waits until the time is over and then sets a mark. Here one thread does that for all Z3s of the program. Z3 looks at the mark at the same places as before.
- **Threads inside of Z3** (`smt.threads`) work one after the other.
- **The table of all terms** begins with room for 10,240 of them in `small`, not 532,480, and grows. This makes copies small. Z3 only goes through that table in two functions that nobody calls, in one that makes it smaller, and when it ends, so its size changes no answer.
- **Text between two commands** that begins no command, such as `abc` or a closing bracket too many, ends sDafny with the message that it cannot do this yet. Boogie never writes that.
- **Options for Z3's own command line** (`--solver-option:C:-T:5`) end it with such a message, too. All that Dafny itself sets goes through `(set-option …)`, and those options work.
