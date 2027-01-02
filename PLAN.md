# Plan

sDafny is [Dafny](https://dafny.org) as one native program, without .NET. First, all of Dafny and Boogie was ported line by line to [Blood](https://blood-lang.org/), in the same way as the TLA+ tools in [sTLA+](https://github.com/vjeux/stlaplus): a translator reads the program as its own compiler understands it and writes the port, so nothing is retyped by hand. Then the parts where the time goes are written anew in Blood, and each of them is held against the port.

Two goals, in this order:

1. **Correct.** The same as Dafny for every program: the same messages, the same exit code, and the same questions to the solver Z3, letter for letter.
2. **Much faster.** Only by steps that can't change an answer, each checked against everything that was recorded from Dafny.

**Where it stands:** every command of Dafny and its language server run without .NET. Step 1 of [the steps](#steps) is done, and so are steps 3 to 6 except for what is named there. The first parts of lever 1 are in, and levers 3 and 7 to 9 work. The program in the middle of 30,846 from the internet takes 0.10 seconds instead of 1.36, with its proofs. Step 7, trying to break it, is under way and comes before the first release. All numbers here were measured, unless they say "goal"; [the end of this page](#how-this-was-measured) says how.

## What is in the first version

- **All commands** of Dafny 4.11.0, the current release (commit `fcb2042d`), with the same command line: `verify`, `resolve`, `build`, `run`, `translate` to eight languages, `test`, `format`, `doc`, `audit`, `generate-tests` and the rest. The command line of Dafny 3 (`dafny FILE.dfy`) works, too.
- **The language server** (`dafny server`), which editors talk to. In it, a large part of .NET's reflection runs: its libraries look for classes, methods and properties by their names.
- **Z3 4.12.1**, the version that comes with Dafny 4.11.0, [as a part of the program](z3/README.md). The official program can be used, too.
- **How much that is:** 147,000 functions from Dafny, Boogie, .NET's library and 40 other libraries. At first only `verify` and `resolve` were planned, which are 786 C# files with 222,000 lines: 134,000 from Dafny and 88,000 from Boogie 3.5.5, the layer between Dafny and Z3.

What is not in it: **`--plugin` and `--solver-plugin`**, because they load .NET programs. They end with a message that says so.

## What "correct" means

Three things have to be the same for every program:

- the exit code,
- everything that is printed,
- the questions to Z3: as many of them, each with the same text.

Z3 stays the same, so with the same questions it gives the same answers. A wrong proof could only be accepted if a question were missing or different, and that shows here. It can be checked without a solver: `fakez3` in [tools](tools/README.md) stands in for Z3, writes down each question, and answers at once. With it no proof fails, so the messages for proofs that fail are compared with the real Z3.

**Dafny is not the same twice.** .NET gives `System.HashCode` a random seed in each process, and Boogie sorts axioms by hashes that come from it where a number of 2^31 or more stands in them. So in two runs of the same programs, 2,490 of 5,151 questions had their lines in another order. With the seed set from outside ([tests/hook](tests/hook)), all 5,151 had the same text, also with one solver instead of eight, and in five language settings of the machine.

sDafny always takes the order that Dafny has with seed 0. Dafny can have that order by chance; here it is the same in each run.

**The order matters.** Of 4,758 proofs whose axioms were shuffled four times, ten failed in at least one order. So "the same lines in some order" is not enough.

**The rule for differences:** each one is a mistake in the port until shown otherwise, and no step below is done while one is unexplained.

## How the port is made

- **[The translator](translator/README.md)** reads the compiled files of Dafny's own release, the same ones that .NET runs. In there, the C# compiler has settled overloads, conversions and the order of evaluation already, so they come from the compiler and not from a reader's memory. The first plan was to read the C# sources with the compiler's library (Roslyn). The compiled files are nearer to what runs: there is no second build that could differ from the release, and libraries whose sources are elsewhere go the same way.
- **It knows an instruction or it stops,** and never guesses. Whatever is missing ends the program with a message that names it.
- **.NET's library** (8.0.19, MIT) is translated in the same way, only what is reached. That keeps the order of a `Dictionary`, the text of a number and the result of a sort as they are in .NET.
- **Readable:** today each class has a file with the names of its methods and fields, and local variables have numbers. The files with debug information that a build of Dafny makes also know the names of variables, and which line of which C# file an instruction comes from. With them, there will be one Blood file for each C# file, in the same order, so that the two can be read side by side.
- **[The runtime](runtime/README.md)** (memory, garbage collector, threads) began as a copy of the one in sTLA+, which was written for Java.
- **Tools:** Blood 0.0.26, with Clang 23.1.8 or newer. Blood 0.0.21 and 0.0.22 can compile one kind of loop wrongly, and Blood warns that Clang 23.1.0 to 23.1.6 can, too.

What C# has and Java doesn't, and how it is done:

- **Structs, and generic code for them:** each instance for a value type becomes a function of its own, as in .NET. Instances for objects share one.
- **`yield` (473 places) and `await` (344):** state machines. The C# compiler has made them already, so everything happens in the same order.
- **Attributes, reflection, and six calls through `dynamic`:** tables that the translator writes.

## Steps

Each step has a test that says when it is done. The third and the fourth can be worked on side by side, because Dafny can print the Boogie program that lies between them.

1. **The reference: done.** Dafny 4.11.0 ran on its own test programs, its standard library and nine public projects, with the stand-in for Z3: 3,294 runs with 55,557 questions. For each, [tests/reference](tests/reference/README.md) has the exit code and the hashes of the printed text and of the questions. Each ran twice, once with eight solvers and once with one, and everything was the same.
2. **C# programs run: nearly done.** The translator, the runtime, and the library. 6,620 of 8,092 of [.NET's own tests](tests/dotnet/README.md) do the same as with .NET, and so do 9,993 of 10,000 [random C# programs](tests/dotnet/README.md#random-programs). For the garbage collector, [a program](tools/README.md) goes through all of the translated code and finds no place that uses an object which could have been freed. [The same page](tests/dotnet/README.md) says what the other tests do. *Done when* [.NET's own tests](tests/dotnet/README.md) do the same as with .NET or are listed with the reason why Dafny doesn't need them, random C# programs do the same, too, and the garbage collector passes with a collection at every few allocations.
3. **Boogie: done** (88,000 lines). Of its own 688 tests, 679 give the same as with .NET in each run: the exit code, the text without times, and the questions. In the other nine, the result depends on timing, with .NET as well. Seven of them print from several threads at once. In one, the text of a question depends on which thread is first: it has an implication `(=> true …)` or not. sDafny mostly asks the one that .NET asks when solvers begin a bit later. The last one has a solver that ends at once: whether Boogie prints a message or waits until the time limit depends on how fast it ends. With one that ends after 0.15 seconds, both wait each time. *Done when* it asks the same questions as the original for each Boogie program that Dafny writes for the reference, and for Boogie's own tests.
4. **Dafny's own part: done** (134,000 lines): parser, resolver, translation to Boogie. What the three options print is the same for [the whole reference and 3,015 programs from the internet](tests/prints/README.md), and so is every error message in the lists of step 7. *Done when* what `--print`, `--rprint` and `--bprint` write is the same for the whole reference, and all error messages are.
5. **`sdafny verify` as a whole: nearly done.** 3,292 of the 3,294 runs are the same. In the other two, Dafny itself crashes, and .NET's call stack is missing in what sDafny prints. With the real Z3, sDafny's own one, it is the same but for proofs that are close to their time limit. That is also so for [all programs from the internet](tests/corpus/README.md#with-the-real-z3). *Done when* the whole reference is the same: exit codes, text and questions, with one processor and with many. Then once more with the real Z3.
6. **The other commands and the language server: done.** [The command lines](tests/commands/README.md) for compiling, running, formatting, audits and documentation write the same files and print the same. [The language server](tests/server/README.md) does the same in all of Dafny's own tests of it, and gives the same answers at places all over Dafny's test programs. *Done when* that is so.
7. **Try to break it: under way.** DafnyBench and Dafny's own tests only reach 69% of the code in Dafny's core, so this step is as large as the others. So far there are 30,846 command lines with [programs from the internet](tests/corpus/README.md), Dafny's tests [with their own options](tests/own-run/README.md), [what Dafny prints of a program](tests/prints/README.md), and 19,991 programs [with small mistakes](tests/mutants/README.md). The same programs also run with [the new type system](tests/new-types/README.md), 32,760 command lines, all with the same result. *Done when*:
   - every call, name and exception in the compiled C# code is counted and found in the Blood code, and losses that are put in on purpose are found: **done**, [1.35 million of them](translator/audit/README.md) are the same;
   - each of the 1,138 places that report an error has a test that reaches it on both sides, or is listed as not reached: **done**, [937 are reached](tests/messages/README.md), and for the others the list says why not;
   - Dafny's own tests are the same with the options that each of them asks for;
   - programs with small mistakes in them, and random programs, give no difference;
   - somebody who did not write a part has read it against the original: **done** for all that is written by hand. Nine reviewers found about 60 differences and showed each with a small program. No proof went through that should not. What a user could meet: Dafny's binary format was refused, 45 modules with 50 functions each were too many, a slice of a text could lose its text to the garbage collector, and the terminal kept other settings after `--stdin`. These and all others that could give a wrong value are corrected, and [tests/programs](tests/programs) has them. What is left is [in the main page](README.md#what-is-different) or needs programs that Dafny is not.

   **The first release comes after this step,** as correct as we can show and not yet tuned.
8. **The parts where the time goes, written anew** (levers 1 to 6), one at a time. *Each is done when* the whole reference is still the same, the new part and the translated one give the same on random programs, and the time is measured. Then the translated one leaves the program and stays as a test.
9. **Z3** (levers 7 to 10): levers 7 to 9 work, see [z3](z3/README.md). All recorded questions have the same answers, and it is [faster than the official Z3](z3/README.md#how-fast-it-is), also on the 309 hardest programs. So it is the one in the releases.
10. **Macs, Linux on ARM, and Windows,** with the same reference. Macs and Windows are for the first release, too, and sDafny runs on both. What was recorded on Linux is the same there, and so is what Dafny's own release for the same system does when both run side by side: see [the other systems](#the-other-systems).

### The other systems

.NET's library is another one for each system. So the translator takes Dafny's release for that system, and what is translated is what runs there with .NET. On GitHub's machines with macOS 15 on both kinds of processors, Windows Server 2025, and Ubuntu 22.04 and 24.04, each time with Z3 inside:

- **What was recorded on Linux:** 1,904 command lines with Dafny's own tests, and 168 sessions with Z3, all of them the same. On Windows that is without looking at the ends of lines and at which stroke stands between directories.
- **Side by side with Dafny's own release for that system:** 329 translations (to Java and Dafny itself, and a few to C++ and JavaScript), 160 files formatted, 48 audits, and 47 pages of documentation. 126 programs are compiled and run in seven languages. They print the same and write the same files. The language server gives the same 1,378 answers.
- **VS Code** with the extension for Dafny [shows the same](tests/vscode/README.md) with both, on each system.

What is not looked at on each system is in the lists for Linux: the 30,846 programs from the internet and the others take days of processor time.

## The levers

### Where the time goes today

Over eight public projects, Dafny and Boogie take 6,615 seconds of processor time and Z3 takes 4,489. That is 60% and 40%, but Dafny's share ranges from 36% to 88% by project.

### The port alone is not enough

- **Small programs get faster at once,** because no .NET has to start and compile Dafny first. For a one-line program, that is 86% of the time.
- **Large ones may not.** In sTLA+, the port alone took 1.3 times as long as Java on long runs, because Java's compiler is good at them. What made it fast came afterwards. Expect the same here: the port makes it correct, the levers make it fast.

### Dafny's own part

**1. From a Boogie program to a question: 72 to 74% of Dafny's own time.** This is the first part to write anew. Most of it (64%) is done again for each question. Boogie

- writes all axioms as text again (27 to 32%),
- goes through the whole program to list the types in it (21 to 23%),
- makes formulas of all declarations again (8%),
- looks which axioms can matter (3 to 6%).

The new part does it like this:

- **Each axiom is made once: done.** From question to question only the numbers in made-up names differ. Without those there is 32 to 229 times less text. So an axiom is kept with gaps for the numbers. The types in the program are listed once, too. Together this took more than half of Dafny's own time away for the standard library, and 40% for AWS.
- **The question is written in one pass: done.** Boogie writes it through two visitors and a stack of writers, and looks each name up again wherever it stands. Now the letters go into one row, and each name and type is looked up once. In turns with the version before, this took 4 to 9% off the time that was left. The order is Boogie's, because each new name takes the next number.
- **Formulas are rows of numbers in arrays,** not objects with lists, arrays and iterators around them. Equal formulas are there once.
- **The memory of a proof goes away at once** when the proof is done. For one large AWS file, Dafny allocates 25 GB, for its standard library 160 GB; collecting that is a third of its processor time there. 17 to 20% of it is text, and 6 to 8% are small functions that are made to look for one attribute.

What comes out is the question itself, so every letter can be compared.

**2. Libraries that are resolved already.** AWS runs Dafny once for each file, and parsing and resolving is 41% of Dafny's own time there: 8.9 seconds of processor time for the file in the middle. In a large file, only about 8% of that is parsing. The result can be written to disk once and loaded, found by the content of all files and options that went into it. It is right if the loaded trees are the same as the ones that are resolved again.

**3. All processors: done** for modules. Dafny translates one module at a time and waits for all proofs of a module before the next one. So in 155 whole projects with 16 solvers, no solver works in half of the time. sDafny [prepares the next modules](dafny/ahead.blood) while the proofs of the last one run, up to four at once, and begins with their proofs as soon as a solver is free. The same projects take 689 seconds instead of 1,117. What one sees comes in the same order as before. It is only done for `verify`, while there are processors that the solvers don't need, and not with options that show more of how Dafny works. Nor is it done where only some modules have nonlinear arithmetic: a solver keeps that setting when it is reset, so what a module can prove depends on [the modules before it](tests/modules/README.md).

**4. Type inference.** When one method of a large file is checked, 41% of Dafny's own time is parsing and resolving. A third of resolving goes into solving type constraints, again and again.

**5. A Boogie program that needs no check.** Boogie resolves and checks each program that Dafny has just made for it. With its other passes that is about 4% for whole files, and 12% when one method is checked. Dafny knows all these names and types when it writes the program. Boogie's check stays as a test.

**6. Slow proofs first.** The next run begins with the proofs that took longest in the last one, so that at the end the other processors don't wait for one. What is printed stays in the same order.

### Z3

**7. Read shared beginnings once: done** for the Z3 inside of sDafny. Each question begins with definitions and axioms, and many begin with the same ones. A changed Z3 4.12.1 ([levers](levers/README.md)) reads and simplifies each beginning once and answers each question in a copy of that process.

- Over nine projects with 34,563 questions, Z3's time went from 4,632 to 3,680 seconds, 21% less. For AWS it was 46% less, for DaisyNFS 1%.
- All answers were the same. For all but 25 questions the search was the same step for step, and those 25 have no answer with either.

**8. Z3 inside of sDafny: works,** see [z3](z3/README.md). The translator for C++ comes from sTLA+, which has ports of Z3 4.14.1 and 5.4.1. Here it runs on 4.12.1, because another version gives other answers: on the 601 proofs of the Ethereum VM, 4.16.0 differs in two and 5.4.1 in three.

- **What goes away.** On 41 typical AWS questions, 89% of Z3's time is over before its search begins. Of that, 22% is reading text, and 18% is starting and ending a process. Half is simplifying the axioms and giving them to the solver, which lever 7 does once.
- **Copies on every system.** The port keeps all of its memory in one block, so a solver that has read a beginning can be copied without the system's help. Windows has none to give.
- **Text is still there.** Boogie writes each question as text, and Z3's parser reads it, now without a pipe between them. To go without it, each term has to be made in the order of Z3's parser, because the search depends on that order. Z3's library already makes them in another order than its program: 149 of 11,684 questions took another path. The text then stays as a test: what is built directly has to be the same as what the parser makes of it.
- **What it costs.** The two ports in sTLA+ take 10 to 25% more time than the originals. This one is a bit faster than its original, because its pointers take 4 bytes.

**9. Build Z3 better: done.** Compiled with a profile of Dafny proofs, Z3 4.12.1 took 9% less time on projects that were not in the profile, with the same search. The Z3 inside of sDafny is built that way. Other steps on its machine code (another order of the functions, BOLT) bring 0 to 3% more and are left out.

**10. Remember proofs.** `dafny verify` keeps nothing between runs. If a question has the same text as one that Z3 has proved before, with the same Z3 and the same options, it is proved.

- Over 14 versions of the Ethereum VM in a row, 99% of the questions had the same text as in the version before (median; the lowest was 69%).
- It is only safe if an answer doesn't depend on what the solver did before. For 15,618 questions, a new process gave the same answer as the process that Dafny had used.
- Only proofs are kept, never failures or timeouts, and only for the same text, all of it. Nothing is kept by a guess about what depends on what.

### Levers that could change an answer

These are not in the plan. If one of them comes, it is an option that is off by default.

- **Only the axioms that a proof has used before.** It proves nothing wrong, because fewer axioms prove less. Those proofs took 1.6 to 6.9 times less time. But 1.5% of them were not found that way, and one could be found that Dafny misses.
- **Another order of the axioms,** or several at once. The best of five orders is only 1.05 to 1.7 times as fast.
- **Another version of Z3.** Each one finds a few proofs that the others don't.

### What it adds up to

What is reached so far, with proofs:

- **30,846 programs from the internet:** 201,000 seconds of processor time instead of 366,000. Where no proof reaches its time limit, 65,500 instead of 167,300, 2.6 times as fast. The one in the middle is 10 times as fast by the clock.
- **Dafny's own part** takes a fifth of its processor time on 3,015 of them. So about 80% of what is left is Z3.

The estimates from the beginning, as processor time for the eight projects, 11,104 seconds with Dafny:

- **Without the work that is done again for each question:** 6,900 seconds, 1.6 times as fast.
- **With shared beginnings and a better build of Z3, too:** about 5,450 seconds, 2.0 times.
- **Goal, with Dafny's own part at a tenth of today's:** about 3,700 seconds, 3.0 times.
- **The next run after a change, with remembered proofs:** about 4,100 seconds, 2.7 times; at the goal 2,300, 4.8 times. More than half of that is one project, Dafny4.4, where Z3 spends 69% of its time on proofs that it doesn't find. Without it, the goal is 10 times.

By the clock it can be more, because the work is spread over all processors. 80 AWS files in one run take 1,047 seconds today with eight solvers. At the goal it would be about 90 seconds on eight processors, if all of them are always busy.

**The tenth is a goal, not a measurement.** Without the repeated work, Dafny's own part is a bit more than a third of today's. The rest has to come from compact data, less memory, and levers 2 to 6. That a tenth is possible shows [bayleaf](https://github.com/ontospace/bayleaf), a verifier for Dafny written anew in Rust: its type checker needs 18 times fewer instructions than Dafny's. It is no port, though, and checks many programs differently.

**What stays is Z3's search.** It has no single slow spot. In DaisyNFS, a tenth of the proofs takes 86% of Z3's time. Levers 8 and 9 can make the same steps quicker, but not fewer. Most of its time it waits for memory, so what can still help is data that lies closer together.

## Risks

- **Blood is young.** Each version changes the language and can have mistakes of its own. So the version is fixed, and a new one only comes in when the whole reference is the same.
- **C# is larger than Java.** Step 2 is where this shows first, before most of the work is done.
- **Parts written by hand can go wrong in their own way,** and nobody can read them side by side with the original. That is why the translated part stays as a test, and why they come after the first release.
- **Time limits depend on the machine.** Of 219 files of two projects, one gave another result in a second run of Dafny, because a proof came close to its limit. Such proofs can go either way with sDafny, too.
- **Dafny goes on.** It had 201 commits in December 2026. A new version means running the translator again and looking at what is new. The parts written by hand have to follow by hand.

## How this was measured

On shared Linux machines with x86-64 processors (AMD EPYC), so most numbers are processor time. The projects are public; [tests/reference](tests/reference/README.md) names them with their commits and has the command lines. The programs are in [tools](tools/README.md).

- The profile of Dafny's standard library is from a nightly version of December 26, 2026; all other numbers for Dafny are from 4.11.0.
- The eight projects are the AWS cryptographic library, DaisyNFS, DafnyMPI, Dafny4.4, `dafny-lang/libraries`, e-voting, HumanEval and the Ethereum VM. The ninth, for lever 7, is DafnyBench.
- The estimates under "What it adds up to" take Dafny's own part and Z3 apart, change one of them by the measured share, and add them up again.
