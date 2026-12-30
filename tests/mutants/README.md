# Programs with small mistakes

19,991 programs, each made from a good one by one or two small mistakes: a word or sign removed, doubled, swapped or replaced by another one, a name changed to another name of the file, another type, a clause removed or added, a bracket too many, a statement moved, an unusual character in a text or a comment. `src/main.rs` makes them; the repository has only the list and what Dafny 4.11.0 says about them. They are there for the errors: 17,753 of them have one, and the others ask Z3 something new.

The programs that they are made from are the ones of [the reference](../reference/README.md) (below PROJECTS) and of [the corpus](../corpus/README.md) (below PROGRAMS): 6,409 files of at most 4,000 bytes that verify without an error.

## Run it

```
cargo build --release
target/release/mutants make lists/mutants.tsv /tmp/mutants --root reference=PROJECTS --root corpus=PROGRAMS

$T/dafbench run --jobs /tmp/mutants/mutants.tsv --base /tmp/mutants --hashes --out /tmp/mutants-out --par 8 --timeout 60 -- \
    dotnet DAFNY/Dafny.dll verify --cores 1 --solver-path $T/fakez3
$T/dafbench check /tmp/mutants-out /tmp/mutants/mutants.tsv /tmp/mutants expected/mutants.tsv
```

`DOTNET_STARTUP_HOOKS`, `HOOK_SEED=0` and `FAKEZ3_VERSION` are as for the reference. `mutants make` writes the programs and the command lines (`verify --allow-warnings FILE`), and says if a program is not the one it was when the list was made.

## Files

- **`lists/mutants.tsv`**: the name of a program, `reference` or `corpus`, the file it is made from, the number that decides what is changed, and the first 16 digits of the SHA-256 of the result. The same number always makes the same mistakes.
- **`expected/mutants.tsv`**: what .NET gives, in the format of the reference. All of it was the same with one solver and with eight.
- **`lists/crashes.tsv`**, **`expected/crashes.tsv`**: 53 more programs, for which Dafny crashes and prints a call stack. A call stack is not always the same, so the hash is that of the text without it (`unstacked`).
- **`lists/no-end.tsv`**: 6 programs for which Dafny didn't end in 30 seconds. There are no expected results for them.

## How they were chosen

`mutants tries` made 103,919 programs: 45 from each of Dafny's own tests (seed 20261230) and 9 from each other file (seed 4711). All of them ran with a build of Dafny that counts which places in its source reported an error. 20,000 were then chosen one after the other: always the one with the most places, messages and pairs of messages that few others have and that were not chosen often yet, and at most 25 from one file. Names, numbers and types in a message don't count as a difference.

Together those 20,000 reach every place that any of the 103,919 reached: 613 of them, errors and warnings and places where a message is handed over for later. They print about 5,600 different messages. Nine of them were taken out again later.
