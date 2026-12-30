# The new type system

`dafny verify` uses the old type inference unless `--type-system-refresh` is given, so nearly all other lists test the old one only. Here the same programs run with the new one, 32,760 command lines. Of the 203 places in the new resolver that report an error, the other lists reach 138, and with these it is 185.

- **`reference`** (3,284): [the reference](../reference/README.md) with `--type-system-refresh`.
- **`reference-general`** (3,252): the same with `--type-system-refresh --general-traits datatype --general-newtypes`.
- **`first`**, **`first-general`** (2,947 each): the list `first` of [the corpus](../corpus/README.md), in the same two ways.
- **`mutants`** (10,001): [programs with small mistakes](../mutants/README.md), others than there, with `--type-system-refresh`.
- **`mutants-general`** (10,000): the same with all three options.

All of it was the same with one solver and with eight.

- **Each list has a second one,** `...-crashes`, with the programs for which Dafny crashes: 9, 41, 2, 2, 137 and 138. `expected` has the hash of their text without the call stack (`unstacked`). Three of them are marked `varies`, because their first two lines came in another order in one of two runs. That can happen to every one of these. It did to a fourth one later, `k00051` in `mutants-general-crashes`.
- **Not here:** command lines that have `--type-system-refresh` already, and Dafny's standard library. With `--type-system-refresh`, Dafny did not finish that in ten minutes, on a busy machine.
- **The programs with small mistakes** were chosen as in `mutants`, from 61,396 of the same tries, with all three options.

## Run it

```
../mutants/target/release/mutants make lists/mutants.tsv /tmp/new --root reference=PROJECTS --root corpus=PROGRAMS
../mutants/target/release/mutants make lists/mutants-crashes.tsv /tmp/new --root reference=PROJECTS --root corpus=PROGRAMS

$T/dafbench run --jobs jobs/mutants.tsv --base /tmp/new --hashes --out /tmp/new-out --par 8 --timeout 600 -- \
    dotnet DAFNY/Dafny.dll verify --cores 1 --solver-path $T/fakez3
$T/dafbench check /tmp/new-out jobs/mutants.tsv /tmp/new expected/mutants.tsv
```

For `reference` the programs are below PROJECTS, for `first` below PROGRAMS. The rest is as for the reference.
