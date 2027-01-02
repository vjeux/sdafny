# The corpus

Dafny programs by many people, from all over the public internet: large projects, homework, papers, benchmarks, old code, and code with mistakes. What Dafny 4.11.0 does with them is written down here, and sDafny has to do the same.

- 2,390 sources, 34,609 different programs with 7.9 million lines, collected on December 30, 2026
- 30,846 command lines with 1,055,371 questions to Z3

The programs themselves are not in this repository, because they belong to their authors. `sources.tsv` says where they are, and the program here gets them.

## Get the programs

You need Rust, `git` and `curl`.

```
cargo build --release
target/release/corpus fetch PROGRAMS --jobs 8
target/release/corpus check PROGRAMS
```

This takes about ten minutes. `fetch` only gets what is missing or different, so it can be called again. At the end it compares each file with the SHA-256 in `files.tsv`. Nothing that was downloaded is ever run. To get one source only, add `--only NAME`. Files that have disappeared from the internet are reported and don't stop the others.

The file system has to tell upper from lower case, because some projects need that.

## Run it

As for [the reference](../reference/README.md), with `--base PROGRAMS`:

```
$T/dafbench run --jobs jobs/first.tsv --base PROGRAMS --hashes --out /tmp/first --par 8 --timeout 300 -- \
    dotnet DAFNY/Dafny.dll verify --cores 8 --solver-path $T/fakez3
$T/dafbench check /tmp/first jobs/first.tsv PROGRAMS expected/first.tsv
```

## The lists of command lines

Each command line is in one list only.

- **`first`**: 3,015 command lines, chosen for variety: start with this one. About 1,800 authors have one each; the others were added for language features, options and messages that few files have. In 2,255 of them Dafny finds no mistake before it asks Z3.
- **`people`**: 15,499 without such mistakes, from 1,491 sources. 303 of all command lines are whole projects with a `dfyconfig.toml`.
- **`people-errors`**: 6,737 in which Dafny finds mistakes in the syntax or the types, or a file that is missing in the project, too.
- **`generated`** and **`generated-errors`**: 2,334 and 784 from sets that a program or a language model made.
- **`pages`** and **`pages-errors`**: 1,158 and 829 blocks of code from Dafny's documentation, a tutorial and Rosetta Code. Many are only pieces of programs.
- **`slow`**: 309 that took more than 100 seconds, up to 35 minutes, on a busy machine. Give them `--timeout 3600`. They ask more than half of all questions. Most are from one course project and its copies.
- **`crashes`**: 80 in which Dafny prints a call stack. 39 of them end with exit code -6.
- **`order-varies`**: 101 whose warnings are printed in the order in which proofs end.

The texts of `crashes` and `order-varies` are not the same twice. `expected` has a hash of them without call stacks (`unstacked`), or with the lines in the order of the alphabet (`sorted`), and `dafbench check` does the same with the text that it looks at.

**Where the options come from.** From the file's own `// RUN:` line, from the project's `dfyconfig.toml`, or else from how the project's Makefile, scripts, CI or README call Dafny, with old options written the new way. Each also has `--allow-warnings`, except for projects. If Dafny found mistakes that way, the file was tried with the syntax of Dafny 3 (`--function-syntax 3 --quantifier-syntax 3 --unicode-char:false`), with the standard libraries, with the new type system, and without the project's options. The first one without mistakes was taken, or the one with the fewest. A project that Dafny can't read as a whole is in the lists as a whole and also file by file.

**How they were checked.** Each ran with one solver and with eight, on Linux with .NET 8.0.19. Then all but the crashes, `order-varies` and `slow` ran a third time, on files that the program here had just downloaded into an empty directory. Exit codes, texts and questions were the same each time, except as said below.

## With the real Z3

The lists say what Dafny asks, not what Z3 answers. So each of the 30,846 command lines also ran with proofs, once with Dafny and the official Z3 and once with sDafny and [the Z3 inside of it](../../z3/README.md), with two solvers for each, and with an end after 600 seconds.

**Is it the same?** 30,559 have the same exit code and the same text. The other 287:

- 203 have to do with time. In 70, only the seconds in "timed out after 30 seconds" differ. In 100, a proof is close to its limit: sDafny finds more of them in 70 and Dafny in 29, and in one, each finds another. In 32, one of the two, or both, are not done after 600 seconds: Dafny alone in 28, sDafny alone in 2. In the last one, Dafny found three errors in this run and two in three others, and sDafny found two.
- 82 are crashes of Dafny. 81 have the same exit code and message, without the call stack. In the other one, Dafny runs out of stack.
- 2 were refused by sDafny at that time, because Z3 made a table of more than 4 GB. Now they end like Dafny.

**How fast is it?** The clock, with 23 command lines at once on 46 processors:

- In the middle 0.10 seconds instead of 1.36. A quarter is more than 14 times as fast, a quarter less than 6 times. 104 are slower, by more than half a second and 5%.
- All together 121,850 seconds instead of 222,305, 1.8 times as fast. Without the 695 where a proof reaches its limit, 42,267 instead of 110,793, 2.6 times. About 80% of the time that is left is Z3's.
- By the time that Dafny takes: up to 2 seconds 10.5 times as fast, 2 to 5 seconds 4.1 times, 5 to 20 seconds 2.2 times, 20 to 100 seconds 1.3 times, and more than 100 seconds 1.6 times.

**With the official Z3 beside sDafny** instead of the one inside, all together took 138,968 seconds and not 126,992, in another run where both were compared: see [there](../../z3/README.md#how-fast-it-is). On the list `first`, Dafny's own part, everything but Z3, takes 1,496 seconds of processor time instead of 7,848.

**By who has published them:** 1,630 of the programs are from companies. They take 4,315 seconds instead of 9,146, and in the middle 0.13 instead of 1.25. Without the 28 where a proof reaches its limit it is 1,469 instead of 5,549.

- AWS: 339 programs, 1,240 seconds instead of 4,384.
- VMware: 478, 216 instead of 651.
- JetBrains: 25, 31 instead of 82.
- Microsoft: 630, 1,543 instead of 2,516.
- Consensys: 154, 655 instead of 882.

**Whole projects:** 155 with a `dfyconfig.toml`, with 16 solvers for each and eight projects at once. All have the same exit code and text. They take 689 seconds instead of 2,762, and in the middle 2.2 instead of 8.0.

## The lists of files

- **`sources.tsv`**: one source per row: its name (the directory it is put in), what kind it is, address, commit or checksum, license, number of files, and how it was found. The license is what a file like `LICENSE` or the README says; a program read it, no person did.
- **`files.tsv`**: one file per row: SHA-256, bytes, lines, source, path, and a note. No note means that no other file here is like it. Otherwise it says `copy of`, `same code as` (only comments and spaces are different), `near` (about 85% or more of the runs of five tokens are the same), `included`, or `project file`. Files with a note are only here because others need them; they have no command line of their own.
- **`capped.tsv`**: sources from which only some files were taken.
- **`left-out.tsv`**: command lines that are not in the lists, and why.
- **`unreachable.tsv`**: what is on the internet but could not be got.

The kinds of sources:

- `git`: files of one commit.
- `git-blocks` and `web-blocks`: programs inside of pages. `Types.md#3.dfy` is the third block of Dafny code in `Types.md`.
- `wiki`: the same, from one version of a page of Rosetta Code.
- `web`: files on a web site. Nothing fixes their version, only the checksums in `files.tsv`.
- `archive`: a `.zip` or `.tar.gz`, with its SHA-256.
- `rows` and `repository-rows`: programs in the rows of a table on Hugging Face. The second kind is for repositories that are gone, and has their files under their old names.
- `software-heritage`: a directory in the archive of Software Heritage, for what can't be had elsewhere. It is packed when somebody asks for it.

## How they were found

- GitHub: all repositories with the language Dafny; those with "dafny" in their name, description or README; those of about 100 other searches (names of courses, "formal verification", ...); repositories with a commit message that says "dafny" or "dfy"; repositories with "dafny" in their name in GitHub's public events; a search in the code; and links on course pages. For each of these 26,900 repositories, the list of files said whether there are any `.dfy` files: 3,117 have some.
- GitHub's gists, GitLab, SourceHut, Bitbucket, Hugging Face, Software Heritage, Rosetta Code, about 90 course sites and personal pages, and Dafny's own documentation.
- As a check: a dataset from July 2026 names 966 repositories with Dafny files. All but 22 were found, too; those are gone from GitHub or have no Dafny files any more. They are here from the dataset.

A fork is only here if it has files that no other source has.

## What is not in it

- **Copies.** Of 1.04 million `.dfy` files, 236,000 are different from each other and from our reference. The files that are like another one have no command line.
- **Most of what a program made.** Benchmarks of mutations and answers of language models are more than 80% of those 236,000. From each of 74 sources (such sets, and the copies of one course project), only 50 to 111 programs were taken, and from others about 300, except for a few large projects. Of fourteen sources with more than 1,500 different files, only 1,500 were looked at.
- **Other branches and old versions** of the repositories.
- **Projects that load a plugin** or another program into Dafny.
- **What could not be reached.** Zenodo, Figshare and Codeberg refused the network that this was collected from: about 200 records with "Dafny" in their description were not looked into. The search in GitHub's code gives at most 1,000 of its hits per question, so it is not complete.

## Worth knowing

- **A call stack is not the same twice.** When Dafny crashes, the lines `at Microsoft.Dafny.Compilation...` depend on which thread was first. In all other respects these runs were the same.
- **`--warn-contradictory-assumptions` and `--warn-redundant-assumptions`** print in the order in which proofs end.
- **Dafny doesn't tell upper from lower case in the name of a file.** With `Maximum.dfy` it also reads `maximum.dfy` next to it, on Linux too.
- **Dafny does not end** on some programs of three lines without `--type-system-refresh`, for example `type S = b: B | true` with `newtype B = a: A | true` and `newtype A = b | P(b)`. The four that were found are in `people-errors` with that option.
- **Old programs:** of 10,600 files that Dafny could not read, 1,970 could be read with the syntax of Dafny 3.
