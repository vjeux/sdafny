# Z3 inside of sDafny

**Not finished.** The tests of the newest version are still running. The steps in [the main README](../README.md) leave this part out, so sDafny still starts the official Z3.

Dafny starts [Z3](https://github.com/Z3Prover/z3) 4.12.1 as a program of its own, writes questions to it and reads its answers. sDafny can have it as a part of the program. It is still Z3: a translator turns its C++ sources into Blood, function by function, and nothing of its search is written anew. So it searches in the same steps, with the same counts for `rlimit`, and gives the same answers.

It answers where Dafny would use the Z3 that lies beside it. If a file is there, or somebody names one with `--solver-path`, sDafny starts that one as before.

## Two builds of one source

- **`small`:** a pointer takes 4 bytes in memory. Z3's data is full of pointers, so it gets smaller, and the processor finds more of it nearby. That makes it faster, but there are only 4 GB.
- **`wide`:** a pointer takes 8 bytes, as in the original.

Each question goes to `small`. If something comes that Boogie does not send by itself, such as an option that a user has set, `wide` answers from then on: such options can write files, and `wide` does all that the original does. And in three cases `small` cannot go on. Then `wide` reads the question from its beginning and says only what has not been said yet:

- its memory is full,
- Z3 asks how much memory it uses. That happens in a few of its strategies. The number would be another one than in the original, and that could change the search,
- Blood ends it, because an index is wrong. That has not come up.

## What it saves

- **No text goes through a pipe,** and no process starts and ends.
- **A beginning is read once.** Many questions begin with the same options, definitions and axioms. All of Z3's memory is one piece, so a copy of that piece is another Z3 that goes on from there. A beginning is kept only if Z3 has said nothing about it, because a warning has to come each time. All copies together take at most 1 GB, or a 32nd of the machine's memory if that is less.

## What is where

- **`translator/`** reads the syntax tree that Clang makes of a C++ file, with all types resolved and all templates filled in, and writes Blood. It comes from [sTLA+](https://github.com/vjeux/stlaplus/tree/main/cpp), and the page there says how C++ is represented. New here: `pointers 4`.
- **`runtime/`** has memory, exceptions, the C library, and the parts of the C++ library that Z3 uses, also from sTLA+. `mem.blood` is the memory with pointers of 8 bytes, `mem32.blood` the one with 4.
- **`changed/`, `changed-small/`** are the files of Z3 that are not translated as they are. The change and its reason stand in each of them.
- **`library/`** is what `main` does in Z3's program, as functions for another program.
- **`small/`, `wide/`** say how each build is translated and what other programs can call, and have a profile for the compiler.
- **`bridge/`** connects both with sDafny: threads, copies, time limits, and the way from one to the other. It is C, because it needs memory from the system, and locks.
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
translator/target/release/translator write runtime,boogie,dafny,z3/inside out $DAFNY/Dafny.dll $DAFNY
tools/target/release/z3 join WORK out
(cd out && blood build -o ../sdafny)
ln -s $DAFNY/DafnyPrelude.bpl $DAFNY/*.doo .
```

To make a profile again, compile each library as a shared one with `--pgo generate`, link `tests/library.c` with both, and give it recorded sessions, each in a process of its own (threads would share the counters, which makes them wrong and very slow). For `wide`, set `LOSE=1`. Then `llvm-profdata merge -sparse`.

## What is different from the original

- **Time limits.** In the original a thread waits until the time is over and then sets a mark. Here one thread does that for all Z3s of the program. Z3 looks at the mark at the same places as before.
- **Threads inside of Z3** (`smt.threads`) work one after the other.
- **The table of all terms** begins with room for 10,240 of them in `small`, not 532,480, and grows. This makes copies small. Z3 only goes through that table in two functions that nobody calls, in one that makes it smaller, and when it ends, so its size changes no answer.
- **Text between two commands** that begins no command, such as `abc` or a closing bracket too many, ends sDafny with the message that it cannot do this yet. Boogie never writes that.
- **Options for Z3's own command line** (`--solver-option:C:-T:5`) end it with such a message, too. All that Dafny itself sets goes through `(set-option …)`, and those options work.
