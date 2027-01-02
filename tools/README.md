# Tools

Programs that measure Dafny and compare two verifiers. They are written in Rust, need no other packages, and run on Linux: `cargo build --release`. `trial`, `written`, `editor` and `vscode` run on Macs and Windows, too.

- **`dafbench`** runs a list of command lines and writes down what each one cost and answered. It keeps the time of the verifier apart from the time of Z3. `dafbench check` holds a run against [the reference](../tests/reference/README.md) and the other lists beside it, and `dafbench same` compares two runs byte by byte.
- **`written`** runs commands that write files (`translate`, `build`, `format`, `doc`) with two programs and compares the files, the exit codes and what is printed: see [tests/commands](../tests/commands/README.md).
- **`editor`** opens files in two language servers, asks both everything that an editor can ask, and compares the answers. With `--type` it types, too. **`servertests`** runs Dafny's own tests of its server with another one: see [tests/server](../tests/server/README.md).
- **`terminal`** starts two programs in a terminal of their own and compares all that they write there, with the colors: see [tests/terminal](../tests/terminal/README.md).
- **`vscode`** starts VS Code with its extension for Dafny, once with sDafny and once with Dafny, and compares what it shows: see [tests/vscode](../tests/vscode/README.md).
- **`fakez3`** stands in for Z3. It says `unsat` to every question at once, and can write down each question (`FAKEZ3_DIR`) or its hash (`FAKEZ3_HASHES`), and which options each one sets (`FAKEZ3_OPTIONS`), because Z3 keeps those when it is reset. So it shows what Dafny itself costs, and what it asks.
- **`askz3`** gives recorded questions to one or more solvers and compares their answers, their searches and their times. With `--shuffle K` it asks each question again with its axioms in K other orders.
- **`resets`** checks whether an answer depends on what the solver did before.
- **`cores`** asks each question again with only the axioms that its proof has used.
- **`pieces`** counts how much of the text for Z3 is new and how much was sent before.
- **`beginnings`** puts questions with the same beginning next to each other, for [the changed Z3](../levers/README.md).
- **`sessions`** checks [the Z3 inside of sDafny](../z3/README.md) against the official program, with all that Boogie writes to one Z3 from its start to its end. It records such sessions, and can put mistakes into them.
- **`z3`** makes the two libraries for that Z3, for Linux, Macs and Windows.
- **`release`** puts the archive for users together: the program, what it reads from its own directory, and the licences. The same files give the same archive.
- **`trial`** tries a program on another system. It runs command lines there and compares their exit codes and texts with what was written down before. It is one file without anything else, so a machine that only has `rustc` can build it. [A workflow](../.github/workflows/release-check.yml) does that on GitHub's machines, when somebody starts it.
- **`roots`** reads a whole translated program, with the parts written by hand, and looks for functions that use an object which the garbage collector may have freed. It has to find none. Its tests have the mistakes of this kind that the translator once made.
- **`perfphase`** sums up the stacks of `perf script`: which part of the program, what kind of work, whose code. The files in `phases/` say which functions belong to which part.

The comment at the top of each file in `src/` says how to use it.

`../tests/hook` is a small C# library for .NET's `DOTNET_STARTUP_HOOKS`. It gives .NET's hashes a fixed seed, so that two runs of Dafny can be compared, and can say which types the memory went to.
