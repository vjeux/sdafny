# sDafny

The [Dafny](https://dafny.org) verifier as one native program, without .NET. Everything of Dafny and Boogie that `dafny verify` needs is being ported to [Blood](https://blood-lang.org/) line by line, in the same way as the TLA+ tools in [sTLA+](https://github.com/vjeux/stlaplus). Then the parts where the time goes are written anew.

**There is nothing to use yet.** C# programs run as Blood programs now, and so does Boogie, the layer between Dafny and Z3: Boogie's own 688 tests print the same as with .NET, and all of their 6,596 questions to Z3 are the same, letter for letter. Dafny's own part does not run yet.

- **[PLAN.md](PLAN.md)** says what will be ported and what not, how we make sure that it is correct, in which steps it goes, and what will make it fast.
- **[tests/reference](tests/reference/README.md)** has the programs on which sDafny has to do the same as Dafny 4.11.0, and what Dafny does with them.
- **[tools](tools/README.md)** has the programs that measure and compare.
- **[translator](translator/README.md)** turns a .NET program into a Blood program.
- **[dafny](dafny/names.blood)** names what Dafny and Boogie load by a name in a text, which no translator can see.
- **[runtime](runtime/README.md)** is what such a program needs besides: memory with a garbage collector, threads, and what .NET's library leaves to its runtime.
- **[tests/dotnet](tests/dotnet/README.md)** runs .NET's own tests with both and compares.
- **[levers](levers/README.md)** has the change to Z3 that was tried for the plan.

## License

MIT, like Dafny, Boogie, Z3 and .NET's library. See [LICENSE](LICENSE), and [licenses](licenses) for those of the projects that this comes from.
