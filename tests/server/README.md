# The language server

`sdafny server` is what an editor talks to. It is Dafny's own server, translated like the rest, with the libraries below it: OmniSharp's server, its container DryIoc, MediatR, and Newtonsoft for JSON. Much of that finds its classes, methods and properties while it runs, so this is also the test for [reflection](../../server/server.blood).

There are six tests, from small to large.

## A small server

[small.cs](small.cs) is a server with OmniSharp's libraries, without Dafny: two handlers, for texts and for what is shown under the mouse. It answers letter for letter as with .NET.

## Dafny's own tests of its server

Dafny has 631 of them (`DafnyLanguageServer.Test`). There the server is a part of the test program. With [the change here](own-process.patch) the tests start the program that the variable `SERVER` names, and talk to it as an editor does. So both servers can be asked the same.

- **574 pass with `dafny server`, and the same 574 with `sdafny server`.** With .NET, five of them sometimes fail, because they expect to see a state on the way that may be over too soon.
- 46 fail with both: 41 of them look into the server from inside or give it a part that only the test has, which needs the server in the same program. Five are about the time that something takes.
- 11 are skipped by Dafny.
- The tests of plugins are left out. They load .NET programs into the server, which sDafny doesn't do.

[expected.tsv](expected.tsv) has what comes out of each.

```
cd DAFNY-SOURCES && git apply SDAFNY/tests/server/own-process.patch
(cd Source/DafnyLanguageServer.Test && rm -r Plugins _plugins && dotnet build -c Release)
PATH=DAFNY-RELEASE/z3/bin:$PATH    # Z3 has to be there as `z3`
tools/target/release/servertests .../DafnyLanguageServer.Test.dll .../xunit.console.dll expected.tsv OUT SERVER
```

## Every message of the protocol

[messages.jsonl](messages.jsonl) has 639 messages to a server: each one that version 3.17 of the [Language Server Protocol](https://microsoft.github.io/language-server-protocol/) has and the four of Dafny's own, with everything in them that can be there, with only what has to be there, with `null` where that is allowed, and with something else than what belongs there. Dafny's server knows only some of them, and some make it fail. All 639 get the same answer from both, and after each of them both still answer an easy question.

```
echo tests/server/try.dfy > one.list
editor --messages tests/server/messages.jsonl --files one.list --out OUT -- dafny server --update-throttling 0 -- sdafny server --update-throttling 0
```

## Somebody types

`editor --type 20` takes names away letter by letter in a file and writes them again, as fast as somebody types or faster, with questions in between, some of which it takes back. After every tenth name the text is what it was. Then both servers have to say again what they said about it at the beginning. They do for 126 of 129 files; for the other three, neither does, and both say the same.

This is also where one sees whether a server keeps what it no longer needs.

## VS Code

[tests/vscode](../vscode/README.md) runs VS Code itself with its extension for Dafny.

## What an editor asks, all over a file

`editor` in [tools](../../tools/README.md) opens a file in two servers, asks each of them everything that Dafny's server knows at places all over the file, changes the file, and asks again: what is shown under the mouse, definitions, uses, names to complete, signatures, renaming, symbols, what can be done about a message, formatting, counterexamples. All answers have to be the same, letter for letter, and so has what the servers say about the file whenever they have come to rest.

`editor` introduces itself with the words of VS Code 1.151, and answers what the server asks as VS Code does. That matters: the server tells an editor only what it says it can do.

A third of Dafny's integration tests, 643 files, gave 69,969 answers.

- 631 files: everything the same.
- 6: not the same twice with Dafny either. In five of them, an iterator has two sets of proofs that write to one place, and the last one counts.
- 5: neither server comes to rest, because proofs reach no end or a question gets no answer.
- 1: on `git-issue-2134.dfy`, Dafny goes around in a circle forever. sDafny runs out of stack.

```
editor --files LIST --out OUT --par 40 --again -- dafny server OPTIONS -- sdafny server OPTIONS
```

With `--update-throttling 0` among the options a server says each state. Otherwise it looks at its state every 100 milliseconds and says nothing if that is what it said last, so how fast it is decides which version of a file stands in the last message. On `triggers/matrix-accesses-are-triggers.dfy` Dafny mostly says that proof results are for version 4, and sDafny sometimes for version 2, with the same results.
