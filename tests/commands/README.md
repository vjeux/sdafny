# The other commands

`verify` and `resolve` have [lists of their own](../reference/README.md). Here are command lines for the rest: compiling to other languages, running and testing programs, formatting, audits and documentation. All of them work on Dafny's own integration tests (v4.11.0, `Source/IntegrationTests/TestFiles/LitTests/LitTest`).

`written` in [tools](../../tools/README.md) runs each command with both programs, one after the other, in a fresh copy of the directory. It compares the exit code, what is printed, and every file that is new, changed or gone.

```
written --jobs jobs/format.tsv --base DAFNY-SOURCES/Source/IntegrationTests/TestFiles/LitTests/LitTest \
        --work WORK --out OUT --par 40 --again -- DAFNY-RELEASE/dafny -- sdafny
```

`HOOK_SEED=0` with [the hook](../hook) makes .NET's hashes the same each time. `--again` runs Dafny once more where the two differ: what Dafny itself doesn't do the same twice counts as `twice`.

- **`format`** (1,929 files): all the same. 651 seconds with Dafny, 69 with sDafny.
- **`audit`** (1,929): all the same. 388 and 20 seconds.
- **`doc`** (1,929): 1,922 the same. Two never end with either program. In the other five, a file has two declarations of the same name in one module, and which of them a link leads to changes from run to run with Dafny, too. 1,597 and 77 seconds.
- **`translate`** (3,952): each program that one of Dafny's tests compiles, to C#, JavaScript, Go, Java, Python, C++, Rust and Dafny itself. 2,950 and 243 seconds.
- **`run`** (2,275): the same programs built and started, with the compilers of those languages. 5,919 and 3,432 seconds, most of it in the other compilers. That needs `node` with `bignumber.js`, `go`, `java`, `python3`, `g++`, `cargo` and .NET's SDK.
- **`lines`** (702): every `RUN` line of the tests with one of these commands, with all of its options.

What differs in the last three and is not Dafny's own chance: the call stacks of .NET, where a test makes the compiler crash.
