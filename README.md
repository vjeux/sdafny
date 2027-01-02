# sDafny

[Dafny](https://dafny.org) as one native program, without .NET: the verifier, the compilers to other languages, the formatter, and the language server for your editor. All of Dafny 4.11.0, Boogie and Z3 is translated to [Blood](https://blood-lang.org/) line by line, in the same way as the TLA+ tools in [sTLA+](https://github.com/vjeux/stlaplus). On top of that, the parts where the time goes are written anew, piece by piece.

- **The same answers as Dafny.** Exit codes, all that is printed, the files that it writes, and every question to the solver are compared with Dafny, letter for letter, on tens of thousands of programs. [How](#how-it-is-checked)
- **Faster.** On 30,846 programs from the internet, the one in the middle takes 0.10 seconds instead of 1.36, and all together take 1.8 times less time. Whole projects are verified 4 times as fast. [More about speed](#speed)
- **In your editor, too.** The Dafny extension for VS Code works with it as it is, and no longer needs .NET. [How](#in-vs-code)
- **Nothing to install besides.** Z3 is a part of the program.

## Install

For a **Mac** with Apple Silicon and macOS 15 or newer:

```
curl -L https://github.com/vjeux/sdafny/releases/latest/download/sdafny-macos-arm64.tar.gz | tar xz
./sdafny/sdafny verify MyFile.dfy
```

For a Mac with an Intel processor it is `sdafny-macos-x86_64.tar.gz`.

For **Linux** on x86-64 it is `sdafny-linux-x86_64.tar.gz`. It needs the GNU C library 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9) and a processor with AVX2 (nearly all since 2013). The program reserves 120 GB of addresses, not memory, so `ulimit -v` must not be lower.

For **Windows** on x86-64, type this into PowerShell or the command prompt:

```
curl.exe -LO https://github.com/vjeux/sdafny/releases/latest/download/sdafny-windows-x86_64.zip
tar -xf sdafny-windows-x86_64.zip
.\sdafny\sdafny verify MyFile.dfy
```

It needs a processor with AVX2, and was tested on Windows Server 2025. The program has no signature. So if you download it with a browser, Windows warns you when you start it, and Windows 11 can refuse it if "Smart App Control" is on.

If you download the file for the Mac with a browser instead of `curl`, macOS says that it can't check who made it. `xattr -dr com.apple.quarantine sdafny` tells it that you know.

The program finds the files beside it, so keep the directory together. A link to `sdafny/sdafny` from a directory in your path works.

## Use

```
sdafny verify MyFile.dfy
sdafny run MyFile.dfy
sdafny build --target py MyFile.dfy
sdafny format MyFile.dfy
```

The commands and options are [those of Dafny](https://dafny.org/dafny/DafnyRef/DafnyRef#sec-dafny-commands), and the command line of Dafny 3 works as well (`sdafny /compile:0 MyFile.dfy`). Scripts that call `dafny` can call this one.

To run a program you need the compiler of the language that it is translated to, as with Dafny: Python, Node.js (with `npm install bignumber.js`), Go, Java, Rust or a C++ compiler. For C#, which Dafny takes if you don't say anything else, that is .NET's SDK.

### In VS Code

The [Dafny extension](https://marketplace.visualstudio.com/items?itemName=dafny-lang.ide-vscode) runs with it when you put this into your settings, with the whole path:

```json
"dafny.version": "custom",
"dafny.cliPath": "/path/to/sdafny/sdafny",
"dafny.dotnetExecutablePath": "/path/to/sdafny/sdafny"
```

On Windows the program is `sdafny.exe`, and each `\` stands there twice. The last line is for computers without .NET: the extension asks for that first, and sDafny answers. This was [tried](tests/vscode/README.md) with version 3.5.4 of the extension on Linux, macOS and Windows.

### What is different

- **Plugins** don't work (`--plugin`, `--solver-plugin`), because they are .NET programs. sDafny ends with a message that says so.
- **Where Dafny crashes,** sDafny prints the same message without .NET's call stack.
- **It can need more memory:** on small programs up to twice as much as with .NET, on large ones about four times, not counting the processes of Z3 that Dafny starts. When the computer or the container has little left, it makes do with less: for a large project, 5 GB instead of 13, and a third more time.
- **Times are written as in English,** as `0.5`. With `--progress Batch` and `/trace`, Dafny takes the system's language, so a German one gets `0,5`.
- **`.doo` files** have the same files in them, but are packed a little differently. Both programs read both.
- **One bug of Dafny is gone:** it fills a table with its results in one thread while others read it, without a lock. If that goes wrong, `verify` waits forever. sDafny takes [the missing lock](dafny/results.blood).

If something else differs from Dafny 4.11.0, please [open an issue](https://github.com/vjeux/sdafny/issues).

## Speed

All of this is with real proofs, both programs on the same machine with the same number of solvers.

- **30,846 programs from the internet:** the one in the middle takes 0.10 seconds instead of 1.36. Three quarters are at least 6 times as fast, and 104 are slower. All together take 121,850 seconds instead of 222,305, 1.8 times as fast.
- **Hard proofs gain less,** because Z3 has to search as long as before. Programs that take Dafny less than 2 seconds are 10 times as fast, those with 2 to 5 seconds 4 times, and those with more than 20 seconds 1.3 to 1.6 times. Without the 695 where a proof reaches its time limit, all together are 2.6 times as fast.
- **155 whole projects** with 16 solvers take 689 seconds instead of 2,762, 4 times as fast, and the one in the middle 2.2 seconds instead of 8. Here sDafny also [prepares the next modules](dafny/ahead.blood) while proofs are running.
- **What companies have published** (AWS, Microsoft, VMware, Consensys, JetBrains and others), 1,630 programs: 7 times as fast in the middle, 2.1 times all together.
- **In an editor,** the file in the middle of 643 is verified 0.17 seconds after the server starts, instead of 1.86, and a question is answered in 1.3 milliseconds instead of 3.9.
- **Other commands** on Dafny's own test files: `format` 651 seconds and 69, `audit` 388 and 20, `doc` 1,597 and 77, translations 2,950 and 243.

[The page about the programs](tests/corpus/README.md#with-the-real-z3) has the details, and [the plan](PLAN.md#the-levers) says where the time goes and what can still come.

## How it is checked

- Of 30,846 command lines with [programs from the internet](tests/corpus/README.md), 30,845 are the same: the exit code, the text, and every question to Z3. In the other one, Dafny runs out of stack and crashes. sDafny has more of it and goes on until the proof reaches its time limit, as Dafny does with a larger stack.
- With real proofs, [what Z3 answers](tests/corpus/README.md#with-the-real-z3) is the same but for proofs that end close to their time limit. [The Z3 inside](z3/README.md) takes the same steps as the official one, and was compared with it on recorded sessions, too.
- Of [3,294 runs](tests/reference/README.md) of Dafny's own tests and public projects, 3,292 are the same. In the other two, Dafny itself crashes.
- Also the same: 19,991 [programs with small mistakes](tests/mutants/README.md), 32,760 command lines with [the new type system](tests/new-types/README.md), and 1,398 that are there for [the error messages](tests/messages/README.md).
- [The other commands](tests/commands/README.md) print the same and write the same files: 1,929 files formatted, audited and documented, 3,952 translations to eight languages, and 2,275 programs built and run. So do 6,431 command lines with each option of each command.
- [Each function was compared](translator/audit/README.md) with the compiled C# code that it was made from: 1.35 million calls, texts, numbers, fields and exceptions, with a reader of its own. What is written by hand was read against the originals by somebody else.
- [The language server](tests/server/README.md) passes the same 574 of Dafny's own tests of it as Dafny does, and gives the same answers to an editor all over Dafny's test files.
- All of this was on Linux. On Macs and Windows, [a part of it](PLAN.md#the-other-systems) is the same, too, also side by side with Dafny's own releases for them.

## Build

You need Rust, Blood 0.0.26, Clang 23.1.8 or newer (`BLOOD_CC` says where it is), and the release of Dafny 4.11.0. sDafny is made from the files of that release.

```
DAFNY=/path/to/dafny
cargo build --release --manifest-path translator/Cargo.toml
translator/target/release/translator write runtime,boogie,dafny,server out $DAFNY/Dafny.dll $DAFNY
(cd out && blood build -o ../sdafny)
ln -s $DAFNY/z3 $DAFNY/DafnyPrelude.bpl $DAFNY/DafnyRuntime.dll $DAFNY/DafnyLanguageServer.appsettings.json .
./sdafny verify FILE.dfy
```

Blood takes about five minutes on a large machine and 40 GB of memory. This program starts Dafny's Z3. To have Z3 inside, as in the releases, there are [a few more steps](z3/README.md#build).

## What is where

- **[PLAN.md](PLAN.md)** says what is ported and what not, how we make sure that it is correct, in which steps it goes, and what makes it fast.
- **[translator](translator/README.md)** turns a .NET program into a Blood program.
- **[runtime](runtime/README.md)** is what such a program needs besides: memory with a garbage collector, threads, and what .NET's library leaves to its runtime.
- **[boogie](boogie/axioms.blood)**, **[dafny](dafny/types.blood)** and **[server](server/server.blood)** have the parts that are written by hand, and name what Dafny, Boogie and the libraries of the language server load by a name in a text, which no translator can see.
- **[z3](z3/README.md)** makes Z3 a part of the program.
- **[tests/reference](tests/reference/README.md)** has the programs on which sDafny has to do the same as Dafny 4.11.0, and what Dafny does with them.
- **[tests/corpus](tests/corpus/README.md)** has the same for 30,846 command lines with programs from 2,390 places on the internet, **[tests/own-run](tests/own-run/README.md)** for Dafny's own tests with the options that each of them asks for, **[tests/prints](tests/prints/README.md)** for what Dafny prints of a program, **[tests/mutants](tests/mutants/README.md)** for 19,991 programs with small mistakes, **[tests/messages](tests/messages/README.md)** for the error messages, and **[tests/new-types](tests/new-types/README.md)** for the new type system.
- **[tests/commands](tests/commands/README.md)** has the command lines for everything but `verify` and `resolve`, **[tests/server](tests/server/README.md)** the tests of the language server, **[tests/vscode](tests/vscode/README.md)** the one with VS Code, and **[tests/terminal](tests/terminal/README.md)** the one in a terminal.
- **[tests/dotnet](tests/dotnet/README.md)** runs .NET's own tests with both and compares.
- **[tools](tools/README.md)** has the programs that measure and compare.
- **[levers](levers/README.md)** has the change to Z3 that was tried for the plan.

## License

MIT, like Dafny, Boogie, Z3 and .NET's library. See [LICENSE](LICENSE). The program also has parts of other projects in it, such as the libraries of the language server, some of them under the Apache License 2.0. [licenses](licenses) has all of their licences, and they come with each release.
