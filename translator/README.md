# Translator

It turns a .NET program into a Blood program. It reads the compiled files, the same ones that .NET runs, and writes Blood that does the same without .NET.

**Why the compiled files and not the C# sources:** in the language of these files (IL, defined by the standard ECMA-335) the C# compiler has settled everything already: which overload is called, which conversions happen and when, how `yield`, `await`, `foreach`, `lock` and records work. So the port can't read C# in another way than the original was built. And the libraries, .NET's own ones too, go the same way: from the files that Dafny's release has.

**It knows an instruction or it stops.** What it can't translate yet, or what the runtime doesn't have, becomes a call that ends the program with a message: "sDafny cannot do this yet: …", exit code 70. The translator lists all of these at the end.

It is written in Rust and uses no other library.

```
cd translator && cargo build --release
target/release/translator write ../runtime,MORE-DIRECTORIES OUT PROGRAM.dll DIRECTORY-WITH-ITS-LIBRARIES...
cd OUT && blood build -o prog
```

`why` says who needs a method, and `count` how large a program is. `tests` puts many small programs into one, see [tests/dotnet](../tests/dotnet/README.md).

## How it works

In the order in which a program goes through:

| File | |
|---|---|
| `meta.rs`, `il.rs` | read the files: tables, signatures, instructions |
| `types.rs` | types, methods and fields as the .NET runtime sees them: generic types with their arguments, which method a virtual call runs, what fits what |
| `layout.rs` | where fields lie. A struct without references looks exactly as in .NET, because some code there reads it through addresses |
| `reach.rs` | what the program can get to from `Main`. Only that is translated |
| `build.rs`, `ir.rs` | a method as blocks of simple statements, with variables in the place of .NET's stack |
| `natives.rs` | what is written by hand. The functions in `runtime/`, `boogie/`, `dafny/` and `z3/inside/` name the methods that they stand for. Comments beside them say what else they need: fields and classes that they name, methods that they call, and places for data of their own |
| `program.rs` | what methods have to know of each other: numbers of classes, static fields, what a method needs and whether it can fail |
| `live.rs`, `polls.rs` | which references the garbage collector has to be told of, and which loops have to look whether it waits |
| `flow.rs` | blocks as loops, conditions and `match`, because Blood has no `goto` |
| `emit.rs`, `ops.rs`, `write.rs`, `names.rs`, `texts.rs` | write it down |

- **Generic code:** each instance for value types becomes a function of its own. Instances for classes share one, which gets the exact types from its caller where it asks for them. .NET does the same.
- **`ref` and `out`:** where a variable is only lent to a method that is called, it becomes a `mut` parameter in Blood. Else the variable lies in the frame, where it has an address.
- **Exceptions** are Blood's own (`fails`). The runtime's ones, like the one for null, need no object until somebody catches them. One thing is not as in .NET: that asks all conditions of handlers (`catch … when`) first and runs the `finally` blocks in between afterwards, and if nobody catches, none at all. Here they run on the way up, and the condition comes behind them. The program has 30 such conditions, and none of them reads what a `finally` changes.

[`audit`](audit/README.md) compares each function with the IL that it was made from, with a reader of its own.

`survey` is older than the translator: it counts the kinds of operations in the C# sources of Dafny and Boogie, with the C# compiler's own library. It needs .NET 10, the release 4.11.0 of Dafny, and Dafny's sources of the same version, with the parser that Coco/R makes from `Dafny.atg`:

```
(cd DAFNY-SOURCES && dotnet tool restore && cd Source/DafnyCore && dotnet tool run coco Dafny.atg -namespace Microsoft.Dafny -frames Coco)
cd translator/survey && dotnet build -c Release -o out
dotnet out/survey.dll DafnyCore DAFNY-RELEASE no -x /Backends/ -x /GeneratedFromDafny/ DAFNY-SOURCES/Source/DafnyCore
```
