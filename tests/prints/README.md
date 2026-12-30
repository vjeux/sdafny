# What Dafny prints of a program

Dafny can print a program after it has read it (`--print`), after it has resolved it (`--rprint`), and as the Boogie program that comes out (`--bprint`). Here is what Dafny 4.11.0 prints for the 3,294 runs of [the reference](../reference/README.md) and for the 3,015 command lines of the list `first` of [the corpus](../corpus/README.md): 1 GB of Dafny programs and 5 GB of Boogie programs, kept as hashes. They show where a difference begins, and they also compare what Z3 is never asked about.

All of it ran twice, and everything was the same: the parsed and the resolved programs in both runs, and the Boogie programs with one solver and with eight. The only exceptions are the programs for which Dafny crashes; see below.

## Run it

The programs are the ones of the reference (below PROJECTS) and of the corpus (below PROGRAMS). `DOTNET_STARTUP_HOOKS`, `HOOK_SEED=0` and `FAKEZ3_VERSION` are as for the reference.

```
(cd bprint && cargo build --release)
B=$PWD/bprint/target/release/bprint
cat ../reference/jobs/*.tsv > /tmp/reference.tsv

# the parsed program; the same with --rprint and expected/rprint-... for the resolved one
$T/dafbench run --jobs jobs/resolve-reference.tsv --base PROJECTS --hashes --out /tmp/print --par 8 -- \
    dotnet DAFNY/Dafny.dll resolve --print -
$T/dafbench check /tmp/print jobs/resolve-reference.tsv PROJECTS expected/print-reference.tsv

# the Boogie programs
$T/dafbench run --jobs /tmp/reference.tsv --base PROJECTS --hashes --out /tmp/bprint --par 8 --timeout 900 -- \
    $B dotnet DAFNY/Dafny.dll verify --cores 8 --solver-path $T/fakez3
$T/dafbench check /tmp/bprint /tmp/reference.tsv PROJECTS expected/bprint-reference.tsv
```

For `first`: `jobs/resolve-first.tsv`, `../corpus/jobs/first.tsv`, PROGRAMS and `expected/...-first.tsv`.

- **`jobs/resolve-*.tsv`** are the command lines of the reference and of `first` without the options that `resolve` does not have (time and resource limits, `--isolate-assertions` and a few more).
- **`bprint`** is a small program that runs Dafny with `--bprint` and a file in an empty directory, and then shows the files that Dafny has made. `--bprint -` doesn't do for this: if a program has more than one module, Dafny writes files named `-_Module` into the current directory instead.
- What `expected` hashes is all that is printed: Dafny's messages, the program, and for `bprint` the line `==> NAME` before each file.
- Boogie programs name the place of each statement with the full path of the file. `dafbench` cuts off what comes before the project. Projects have to lie directly below PROJECTS or PROGRAMS for that.

## When Dafny crashes

Their text has a call stack, and a call stack is not always the same. So `expected/*-varies.tsv` have the hash of the text without it (`unstacked`), and `dafbench check` leaves it out, too.

- `--print` crashes for four of Dafny's own tests: `git-issue-852.dfy`, `git-issue-1180a.dfy`, `git-issue-1180b.dfy` and `git-issue-1963c.dfy`. Each of them has a `newtype` without a base type, and the text ends there. Without `--print`, and with `--rprint`, they don't crash.
- `Pearls/CelebrityCliques.dfy` of Dafny4.4 crashes with each of the three, and `Pattern Matching.dfy` of DafnyBench with `--bprint`, as they do without printing.
