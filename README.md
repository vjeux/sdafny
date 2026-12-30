# sDafny

The [Dafny](https://dafny.org) verifier as one native program, without .NET. Every C# file of Dafny and Boogie that `dafny verify` needs will be ported to [Blood](https://blood-lang.org/) line by line, in the same way as the TLA+ tools in [sTLA+](https://github.com/vjeux/stlaplus). Then the parts where the time goes are written anew.

**There is nothing to use yet.** So far, this repository has the plan and what the port will be held against.

- **[PLAN.md](PLAN.md)** says what will be ported and what not, how we make sure that it is correct, in which steps it goes, and what will make it fast.
- **[tests/reference](tests/reference/README.md)** has the programs on which sDafny has to do the same as Dafny 4.11.0, and what Dafny does with them.
- **[tools](tools/README.md)** has the programs that measure and compare.
- **[translator/survey](translator/survey)** counts what the C# sources of Dafny and Boogie are made of.
- **[runtime](runtime/README.md)** is a copy of sTLA+'s, to be adapted to C#.
- **[levers](levers/README.md)** has the change to Z3 that was tried for the plan.

## License

MIT, like Dafny, Boogie, Z3 and .NET's library. See [LICENSE](LICENSE), and [licenses](licenses) for those of the projects that this comes from.
