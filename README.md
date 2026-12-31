# sDafny

The [Dafny](https://dafny.org) verifier as one native program, without .NET. Everything of Dafny 4.11.0 and Boogie that `dafny verify` needs is translated to [Blood](https://blood-lang.org/) line by line, in the same way as the TLA+ tools in [sTLA+](https://github.com/vjeux/stlaplus). The parts where the time goes are being written anew.

**Where it stands:** `verify` and `resolve` work, on Linux with an x86-64 processor. There is no release yet, because the step of [the plan](PLAN.md#steps) that tries to break it comes first.

- **The same as Dafny:** of [3,294 runs](tests/reference/README.md), 3,292 have the same exit code, the same text, and the same questions to the solver Z3, letter for letter. In the other two, Dafny itself crashes, and sDafny prints the message without .NET's call stack. Of 30,846 command lines with [programs from the internet](tests/corpus/README.md), 30,845 are the same, but for the call stacks of 79 crashes. In the other one, Dafny runs out of stack, and sDafny verifies it. All of 19,991 [programs with small mistakes](tests/mutants/README.md) are the same, too, and so are 32,760 command lines with [the new type system](tests/new-types/README.md) and 1,398 that are there for [the error messages](tests/messages/README.md).
- **Faster, without Z3's own time:** over these runs it takes a third of Dafny's processor time. The run in the middle of DafnyBench takes 0.15 seconds instead of 1.3, and Dafny's standard library 113 instead of 262. All of these were measured with a stand-in for Z3 that answers at once. Z3 itself is the same program and takes as long as before, so the harder the proofs are, the less a whole run gains.
- **More memory:** about five times as much on large programs.
- **One difference on purpose:** Dafny fills a table with its results in one thread while others read it, without a lock. If that goes wrong, `verify` waits forever. It happened to sDafny once in more than 240,000 test runs, so sDafny takes [the missing lock](dafny/results.blood). With a pause of a second while the table grows, none of six runs ended within 200 seconds. With the lock, all six did.

## Build

You need Rust, Blood 0.0.26, Clang 23.1.8 or newer (`BLOOD_CC` says where it is), and the release of Dafny 4.11.0. sDafny is made from the files of that release, and uses its Z3, its prelude and its standard libraries.

```
DAFNY=/path/to/dafny
cargo build --release --manifest-path translator/Cargo.toml
translator/target/release/translator write runtime,boogie,dafny out $DAFNY/Dafny.dll $DAFNY
(cd out && blood build -o ../sdafny)
ln -s $DAFNY/z3 $DAFNY/DafnyPrelude.bpl $DAFNY/*.doo .
./sdafny verify FILE.dfy
```

The options are those of Dafny. What is missing ends with a message that says so: compiling (`build`, `run`, `translate`, `test`), the language server, and the other commands. The command line of Dafny 3 works as well if it doesn't compile (`sdafny /compile:0 FILE.dfy`).

## What is where

- **[PLAN.md](PLAN.md)** says what is ported and what not, how we make sure that it is correct, in which steps it goes, and what makes it fast.
- **[translator](translator/README.md)** turns a .NET program into a Blood program.
- **[runtime](runtime/README.md)** is what such a program needs besides: memory with a garbage collector, threads, and what .NET's library leaves to its runtime.
- **[boogie](boogie/axioms.blood)** and **[dafny](dafny/types.blood)** have the parts that are written by hand, and name what Dafny and Boogie load by a name in a text, which no translator can see.
- **[tests/reference](tests/reference/README.md)** has the programs on which sDafny has to do the same as Dafny 4.11.0, and what Dafny does with them.
- **[tests/corpus](tests/corpus/README.md)** has the same for 30,846 command lines with programs from 2,390 places on the internet, **[tests/own-run](tests/own-run/README.md)** for Dafny's own tests with the options that each of them asks for, **[tests/prints](tests/prints/README.md)** for what Dafny prints of a program, **[tests/mutants](tests/mutants/README.md)** for 19,991 programs with small mistakes, **[tests/messages](tests/messages/README.md)** for the error messages, and **[tests/new-types](tests/new-types/README.md)** for the new type system.
- **[tests/dotnet](tests/dotnet/README.md)** runs .NET's own tests with both and compares.
- **[tools](tools/README.md)** has the programs that measure and compare.
- **[z3](z3/README.md)** makes Z3 a part of the program. It is not finished, and the steps above leave it out.
- **[levers](levers/README.md)** has the change to Z3 that was tried for the plan.

## License

MIT, like Dafny, Boogie, Z3 and .NET's library. See [LICENSE](LICENSE), and [licenses](licenses) for those of the projects that this comes from.
