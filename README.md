# sDafny

[Dafny](https://dafny.org) as one native program, without .NET: the verifier, the compilers to other languages, the formatter, and the language server for your editor. All of Dafny 4.11.0 and Boogie is translated to [Blood](https://blood-lang.org/) line by line, in the same way as the TLA+ tools in [sTLA+](https://github.com/vjeux/stlaplus). The parts where the time goes are being written anew.

**Where it stands:** every command works, on Linux, on Macs with both kinds of processors, and on Windows. There is no release yet. [The plan](PLAN.md#steps) says what is still to do for it.

- **The same as Dafny.** We compare exit codes, all printed text, and every question to the solver Z3, letter for letter.
  - Of 30,846 command lines with [programs from the internet](tests/corpus/README.md), 30,845 are the same, but for the call stacks of 79 crashes. In the other one, Dafny runs out of stack, and sDafny verifies it.
  - Of [3,294 runs](tests/reference/README.md) of Dafny's own tests and public projects, 3,292 are the same. In the other two, Dafny itself crashes, and sDafny prints the message without .NET's call stack.
  - Also the same: 19,991 [programs with small mistakes](tests/mutants/README.md), 32,760 command lines with [the new type system](tests/new-types/README.md), and 1,398 that are there for [the error messages](tests/messages/README.md).
  - [The other commands](tests/commands/README.md) print the same and write the same files: 1,929 files formatted, audited and documented, 3,952 translations to eight languages, and 2,275 programs built and run.
  - [The language server](tests/server/README.md) passes the same 574 of Dafny's own tests of it as Dafny does.
  - All of this was on Linux. On Macs and Windows, [a part of it](PLAN.md#the-other-systems) is the same, too, also side by side with Dafny's own releases for them.
- **Faster.** With real proofs, on all 30,846 programs from the internet:
  - The one in the middle takes 0.10 seconds instead of 1.36, and three quarters of them are at least 6 times as fast. 104 are slower.
  - The harder the proofs, the less a run gains, because Z3 has to search as long as before. Programs that take Dafny less than 2 seconds are 10 times as fast, those with 2 to 5 seconds 4 times, and those with more than 20 seconds 1.3 to 1.6 times. All of them together are 1.8 times as fast, and 2.6 times without those where a proof reaches its time limit.
  - Of 155 whole projects with 16 solvers, the one in the middle takes 2.2 seconds instead of 8.
  - These numbers are with [Z3 as a part of sDafny](z3/README.md). With the official Z3 beside it, small programs take 0.02 seconds longer, and all together a few percent more. [More about this](tests/corpus/README.md#with-the-real-z3).
  - In an editor, the file in the middle of 643 is verified 0.17 seconds after the server starts, instead of 1.86, and a question is answered in 1.3 milliseconds instead of 3.9.
- **More memory.** On small programs it is up to twice as much as with .NET, on large ones about four times, not counting the processes of Z3 that Dafny starts. When the machine or the container has little left, sDafny makes do with less: for a large project, 5 GB instead of 13, and a third more time.
- **One difference on purpose:** Dafny fills a table with its results in one thread while others read it, without a lock. If that goes wrong, `verify` waits forever. It happened to sDafny once in more than 240,000 test runs, so sDafny takes [the missing lock](dafny/results.blood). With a pause of a second while the table grows, none of six runs ended within 200 seconds. With the lock, all six did.

## Build

You need Rust, Blood 0.0.26, Clang 23.1.8 or newer (`BLOOD_CC` says where it is), and the release of Dafny 4.11.0. sDafny is made from the files of that release, and uses its Z3, its prelude and its standard libraries.

```
DAFNY=/path/to/dafny
cargo build --release --manifest-path translator/Cargo.toml
translator/target/release/translator write runtime,boogie,dafny,server out $DAFNY/Dafny.dll $DAFNY
(cd out && blood build -o ../sdafny)
ln -s $DAFNY/z3 $DAFNY/DafnyPrelude.bpl $DAFNY/*.doo $DAFNY/DafnyRuntime.dll $DAFNY/DafnyLanguageServer.appsettings.json .
./sdafny verify FILE.dfy
```

Blood takes about five minutes on a large machine and 40 GB of memory.

The commands and options are those of Dafny, and the command line of Dafny 3 works as well (`sdafny /compile:0 FILE.dfy`). To run a program, you need the compiler of the language that it is translated to, as with Dafny: for C# that is .NET's SDK.

**What is missing** ends with a message that says so: plugins (`--plugin`, `--solver-plugin`), because they are .NET programs. And where Dafny itself crashes, sDafny prints the same message without .NET's call stack.

## What is where

- **[PLAN.md](PLAN.md)** says what is ported and what not, how we make sure that it is correct, in which steps it goes, and what makes it fast.
- **[translator](translator/README.md)** turns a .NET program into a Blood program.
- **[runtime](runtime/README.md)** is what such a program needs besides: memory with a garbage collector, threads, and what .NET's library leaves to its runtime.
- **[boogie](boogie/axioms.blood)**, **[dafny](dafny/types.blood)** and **[server](server/server.blood)** have the parts that are written by hand, and name what Dafny, Boogie and the libraries of the language server load by a name in a text, which no translator can see.
- **[tests/reference](tests/reference/README.md)** has the programs on which sDafny has to do the same as Dafny 4.11.0, and what Dafny does with them.
- **[tests/corpus](tests/corpus/README.md)** has the same for 30,846 command lines with programs from 2,390 places on the internet, **[tests/own-run](tests/own-run/README.md)** for Dafny's own tests with the options that each of them asks for, **[tests/prints](tests/prints/README.md)** for what Dafny prints of a program, **[tests/mutants](tests/mutants/README.md)** for 19,991 programs with small mistakes, **[tests/messages](tests/messages/README.md)** for the error messages, and **[tests/new-types](tests/new-types/README.md)** for the new type system.
- **[tests/commands](tests/commands/README.md)** has the command lines for everything but `verify` and `resolve`, and **[tests/server](tests/server/README.md)** the tests of the language server.
- **[tests/dotnet](tests/dotnet/README.md)** runs .NET's own tests with both and compares.
- **[tools](tools/README.md)** has the programs that measure and compare.
- **[z3](z3/README.md)** makes Z3 a part of the program, with the same answers. The steps above still leave it out, because some hard proofs take longer with it than with the official Z3.
- **[levers](levers/README.md)** has the change to Z3 that was tried for the plan.

## License

MIT, like Dafny, Boogie, Z3 and .NET's library. See [LICENSE](LICENSE). The program also has parts of other projects in it, such as the libraries of the language server, some of them under the Apache License 2.0. [licenses](licenses) has all of their licences, and they come with each release.
