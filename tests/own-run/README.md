# Dafny's own tests with the options that they ask for

Dafny 4.11.0's integration tests say in `// RUN:` lines how each of them is to be run. Here are those lines as command lines, and what Dafny does with them. They belong next to [the reference](../reference/README.md), whose `own-tests.tsv` has the same files, but always with `verify --allow-warnings`. The programs are the ones of the reference: `dafny` v4.11.0 below PROJECTS.

- 3,547 RUN lines in 1,890 files gave 2,870 command lines with 22,288 questions. 302 more lines give the same command line as another one. The other lines are in `left-out.tsv`, with the reason. Most of them compare files (`%diff`) or start the compiled program.
- Each ran with one solver and with eight, and twice more on a fresh copy of the tests. Exit codes, texts and questions were the same each time, except for the lists with `varies` in their names.

## The lists, and how to run them

Dafny writes some files next to the tests, so use a copy of the project. (In our runs it made no difference whether they were there already.)

```
export DOTNET_STARTUP_HOOKS=... HOOK_SEED=0 FAKEZ3_VERSION=4.12.1    # as for the reference
run() { $T/dafbench run --jobs jobs/$1.tsv --base PROJECTS --hashes --out /tmp/$1 --par 8 -- dotnet DAFNY/Dafny.dll "${@:2}"
        $T/dafbench check /tmp/$1 jobs/$1.tsv PROJECTS expected/$1.tsv; }

run run-verify   verify --cores 8 --solver-path $T/fakez3
run run-resolve  resolve
run run-old      /vcsCores:8 /proverOpt:PROVER_PATH=$T/fakez3
run run-plain
```

- **`run-verify`**: 2,693 command lines for `dafny verify`.
- **`run-resolve`**: 90 for `dafny resolve`.
- **`run-old`**: 59 with the command line of Dafny 3, which has no command in front. Each row has all of it, except for the solver and the number of solvers. These come first, because Dafny looks at the first word to see which kind of command line it is.
- **`run-plain`**: 11 that end before anything is verified: help texts, and words that Dafny doesn't know. They need nothing in front.
- **`run-verify-varies`**, **`run-resolve-varies`**, **`run-old-varies`**: 12, 2 and 3 whose text is not the same twice, or not on every machine. Ten have times in them: `expected` has a hash of the text without those (`timeless`), and `dafbench check` leaves them out, too. Four number the parts of a proof in the order in which threads come to them, and in two that crash, two threads print at the same moment, so that the first line is not always the same. There, `expected` says `varies`, and only the exit code and the questions count. One is a help text that names half of the machine's processors. With `/restartProver` the questions of one have an empty line more or less, depending on whether a solver has answered another question before; so its questions say `varies`.

**How far sDafny is:** 2,866 of these 2,870 are the same. Two of `run-verify` and one of `run-old` need the compiler, which it doesn't have. In `FunctionHidingRefactoring.dfy` of `run-verify` it prints hints in the order in which the threads come to them. Dafny does that too once .NET has compiled its code: with eight copies of the program in one file, seven of them came out mixed in each of six runs.

The names say where a command line comes from: `run/dafny0/Array.dfy#1.refresh` is for the RUN line in line 1 of that file.

## How the lines were read

- `%verify`, `%resolve`, `%dafny`, `%args` and so on stand for options that the tests' own program adds (`LitTests.cs`, `DafnyCliTests.cs`). They are written out here.
- `%testDafnyForEachResolver` gives two command lines, `.legacy` and `.refresh`, as the program for it does. That program also has the parsed, the resolved and the Boogie program written to files; this is left out here.
- `%testDafnyForEachCompiler`, `%run`, `%build`, `%translate`, `run`, `build`, `translate` and `test` became `verify`, with those of their options that `verify` knows. Files that are not Dafny's and arguments of the program are left out. What `%testDafnyForEachCompiler` verifies before it compiles is here, too.
- In old command lines, `/compile:N` became `/compile:0`, and it was added where it was missing.
- The number of solvers and the solver are left out everywhere, because `dafbench` gives them.
- Where a program is printed to a file, it is printed to the screen (`-`), so that it is compared. For old command lines, `/env:0` was added then, because Dafny would otherwise print the whole command line. `--bprint -` only goes to the screen if there is one module. If there are more, Dafny makes files with names like `-_Module`.
