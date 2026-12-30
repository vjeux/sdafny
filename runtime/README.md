# The runtime

What .NET gives a C# program and Blood doesn't: memory with a garbage collector, exceptions, threads, locks, files. This is an unchanged copy of `runtime/` from [sTLA+ 1.18.0](https://github.com/vjeux/stlaplus/tree/v1.18.0/runtime) (commit 59696bca), where it runs Java programs. It has nothing of TLA+ in it.

**It doesn't build by itself yet.** 116 places in it name things that the translator writes for the program, such as the list of all classes, or that belong to Java's library.

- `heap.blood`: objects lie in one array of 32-bit words, and a reference is the index of an object's first word.
- `gc.blood`: the collector. It marks and never moves an object. `gc_tests.blood` tries it on small heaps, with every program of five steps and many long random ones. Inside of sTLA+, all 23 of its tests pass with Blood 0.0.26.
- `thread.blood`, `atomic.blood`: threads, locks, waiting.
- `sys.blood`, `native/`: files, processes and the calls of Linux, macOS and Windows.

What has to change for C#:

- **Structs:** a value of several words can lie in a local variable, in a field or in an array, and it can have references in it that the collector has to find.
- **`ref` and `out` parameters:** an address of a variable, a field or a place in an array.
- **Generic types:** `List<int>` and `List<string>` are two types at run time.
- **Exceptions:** `catch ... when`, and the texts of .NET's own exceptions.
- **`await`:** .NET's pool of threads and its order.

`../licenses/sTLA+.txt` has the license, MIT as well.
