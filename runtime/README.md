# The runtime

What .NET gives a program and Blood doesn't: memory with a garbage collector, threads, locks, and what .NET's library leaves to its own runtime. It began as a copy of the runtime of [sTLA+](https://github.com/vjeux/stlaplus/tree/v1.18.0/runtime), where it runs Java programs (`../licenses/sTLA+.txt` has the license, MIT as well).

It doesn't build by itself: it names things that the [translator](../translator/README.md) writes for each program, such as the table of all classes.

**Memory**

- `heap.blood`: all objects, static fields and frames lie in one block of memory. A reference is the number of the 32-bit word where an object begins, so it takes half the room of one in .NET. The block always begins at the same address, so a pointer in the program is a real one, and the system's functions can follow it.
- `gc.blood`, `handles.blood`: the collector. It marks, never moves an object, and works with many threads while the program stands still. What a function still needs has to be in its frame; [`roots`](../tools/README.md) checks that for all of a program, and `SDAFNY_STRESS=n` tries it out by collecting at every n-th allocation.
- `objects.blood`, `texts.blood`, `raise.blood`: arrays, boxes, delegates, strings, and the exceptions of the runtime.
- `finals.blood`: finalizers, which a thread of their own calls after a collection.
- `thread.blood`, `start.blood`: threads, locks, and how the program starts and ends.

**`net/`: the part of .NET's runtime behind its library.** Each function says in front of it which method of .NET it stands for (`/// .NET: System.Array.Clear(…)`), and the comments name the C++ file that it was written after where there is one.

- The library itself is not in here. The translator takes it from the files of the release.
- `culture.blood` has the answers that ICU 74 gives for English. .NET asks that library of the system, and a program without it would not start.
- What isn't there yet: stack traces, classes made while the program runs, most of reflection. `gaps.blood` names larger parts.

**`native/`: the system.** `memory.c` has what Blood can't say: large pieces of memory, clocks, threads that wait. `threads.c` starts threads, and `machine.c` finds out how many processors and how much memory the program may use, with the rules of .NET, also in a container. `dotnet/` has the C part of .NET's own library for Linux and Macs, unchanged (MIT, see `dotnet/LICENSE.TXT`): files, processes, the terminal. On Windows, .NET's library calls the system itself, and so does the program.

**Linux, Macs and Windows:** .NET's library is another one for each, so the translator takes the files of Dafny's release for the system that the program is for, and sees in them which one that is. A file `NAME.linux.blood`, `.macos.` or `.windows.` only goes into a program for that system, `.unix.` into those for the first two, and the same is so for directories with these names.
