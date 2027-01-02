# .NET's own tests

.NET has thousands of small programs that say themselves whether the runtime keeps to its rules: casts, structs, exceptions in all places, generic types, threads, numbers at their limits. Most are in C#, many are written in IL by hand, because no compiler would make such code. Each one is built twice, and has to do the same with .NET and as a Blood program: the same exit code, and the same text.

This needs .NET's sources at `v8.0.19`, the `ilasm` for that version, a C# compiler, and the files of a Dafny release for the library.

```
cargo build --release
dotnet-tests net RUNTIME-SOURCES/src/tests OUT DOTNET CSC.dll ILASM LIBRARY    compiles them, and records what they do under .NET
dotnet-tests blood OUT TRANSLATOR ../../runtime LIBRARY                       builds them with Blood, and compares
```

For `net`, names behind that are directories below the tests (`JIT/Methodical`, `Loader`). For `blood`, they are how the names of the tests begin (`JIT_Methodical`).

- **Which ones:** those of `src/tests` that need one file, compile here, and end well under .NET. The others are listed in `OUT/left-out.txt` with the reason: 3,277 of 11,370 projects, mostly because they need C libraries of their own or belong to a server.
- **Several hundred in one program:** its first argument says which one runs. `stubs.cs` stands for the library xunit, of which the tests use a few classes.
- **Where it stands:** 6,603 of 8,093 count as the same. Most of them are in all they print. A few are but for stack traces, which sDafny doesn't have yet, and where .NET prints something else each time, only the exit code was compared. Many of the others stop with a message that names what is missing. The rest are mistakes, or Blood refuses their code.
- **`OUT/result.txt`** has every test that isn't the same, by what happened.
- Some print times or addresses. `net` runs all of them twice, and where .NET doesn't do the same twice, only the exit code counts.

## Random programs

[Fuzzlyn](https://github.com/jakobbotsch/Fuzzlyn) writes random C# programs to find mistakes in .NET's own compiler: numbers of all types at their limits, structs, arrays, references, loops, exceptions, and, if one asks for it, `async` methods. Each gives all its values away as it goes, and [random.cs](random.cs) makes one number of them.

```
dotnet Fuzzlyn.dll -n 25 --gen-extensions async --output-source --checksum > FILES/1.cs      as often as you like, and without `--gen-extensions async`
dotnet-tests random FILES OUT DOTNET CSC.dll LIBRARY                                         compiles them, and records what they do under .NET
dotnet-tests blood OUT TRANSLATOR ../../runtime LIBRARY --group=40 --most=100000000
```

Each program is there twice, compiled as a release and for the debugger, because the C# compiler writes other instructions then. It only counts if .NET's compiler gives the same result at its best and without any optimization.

## Programs of our own

[tests/programs](../programs) has a few larger ones, for what Dafny uses of .NET: collections, LINQ, regular expressions, large numbers, decimals, files, processes, threads, tasks.

```
dotnet-tests programs ../programs OUT DOTNET CSC.dll TRANSLATOR ../../runtime LIBRARY
```
