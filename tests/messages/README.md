# Which error messages are tested

Dafny 4.11.0 has 1,138 places in its core that report an error. 937 of them are reached by a program in one of the test lists here, and for the other 201, `places.tsv` says why not.

- **Errors:** the reference, the corpus, Dafny's own tests with their own options (`own-run`) and the programs with small mistakes (`mutants`) reach 823. The small programs here and the ones for [the new type system](../new-types/README.md) reach 114 more.
- **Warnings:** 72 of 81.
- **Messages that are handed over for later,** mostly to the type inference: all 218. That counts when the message is made. It is printed only if a type doesn't fit. For 186 of them the text was seen; the others are put together elsewhere, or were not seen.

The programs here are written for the places that no other list reaches, and for the messages of the new type system.

## Run it

```
$T/dafbench run --jobs jobs/messages.tsv --base programs --hashes --out /tmp/messages --par 8 --timeout 60 -- \
    dotnet DAFNY/Dafny.dll verify --cores 1 --solver-path $T/fakez3
$T/dafbench check /tmp/messages jobs/messages.tsv programs expected/messages.tsv
```

The same with the other lists. `DOTNET_STARTUP_HOOKS`, `HOOK_SEED=0` and `FAKEZ3_VERSION` are as for the reference. All of it was the same with one solver and with eight.

- **`messages`** (484 command lines): the programs with the options that they need, most of them with none.
- **`messages-refresh`** (404): the same programs with `--type-system-refresh`.
- **`messages-general`** (459): the same with `--type-system-refresh --general-traits datatype --general-newtypes`.
- **`messages-files`** (23): libraries (`.doo`) and project files with mistakes. The `.doo` files are small zip files, made by hand.
- **`crashes`** (28): programs for which Dafny crashes. The names end in `-refresh` and `-general` for the other options. `expected` has the hash of the text without the call stack (`unstacked`).

A name that ends in `-less2`, `-less3` and so on is the program without the lines that had an error before: an error in one phase of Dafny hides the errors of the next.

## The places

`places.tsv` has the number of the place, its kind (`error`, `warning` or `later`), the file in `Source/DafnyCore`, the line and the method, the lists that reach it, a program that does, the texts in the source, and for places that are not reached why not.

- **What a place is:** a call of a method that reports, in a method that doesn't. `count-places` says which methods those are, finds the calls in `DafnyCore.dll`, and makes a copy of it that notes which of them are reached. An earlier count of 1,164 was made another way.
- **The reasons come from reading the source,** and they have been wrong before: random programs reached some places that looked unreachable. So the parser got 90 million random programs, and the parser and the resolver 130 million, 50 million of which had no syntax error. What they found is in `messages`, and none of them reached what is left. That is no proof.
- **50 of the 201 errors** can only come from other commands (`translate`, `build`, `run`, `test`, `audit`) or from the old command line, and 28 are in a class that Dafny never uses.

To count again: get the source of Dafny 4.11.0, build `Source/DafnyCore` with `dotnet build -c Release`, and then

```
dotnet run --project count-places -- SOURCE/Binaries/net8.0/DafnyCore.dll COPY.dll places.tsv SOURCE/Source/ DAFNY
```

DAFNY is the directory of the released Dafny. `COPY.dll` replaces `DafnyCore.dll` in a copy of that directory. `dafbench run --hashes` with that copy leaves the numbers of the places that a program reaches in `questions/PROGRAM.cover`.
