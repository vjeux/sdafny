# Translator

It isn't written yet. `survey` is its first piece: it reads the sources of Dafny and Boogie with the C# compiler's own library (Roslyn), and counts the kinds of operations, the features of the language, and the members of other libraries in them.

It needs .NET 10, for the Roslyn in its SDK; the release 4.11.0 of Dafny, for the assemblies; and Dafny's sources of the same version, with the parser that Coco/R makes from `Dafny.atg`:

```
(cd DAFNY-SOURCES && dotnet tool restore && cd Source/DafnyCore && dotnet tool run coco Dafny.atg -namespace Microsoft.Dafny -frames Coco)
cd translator/survey && dotnet build -c Release -o out
dotnet out/survey.dll DafnyCore DAFNY-RELEASE no -x /Backends/ -x /GeneratedFromDafny/ DAFNY-SOURCES/Source/DafnyCore
```
