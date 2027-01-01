# Modules ahead of their turn

sDafny prepares the next modules of a program while the proofs of the last one run, see [dafny/ahead.blood](../../dafny/ahead.blood). Dafny does not, so this is where the two could differ: in the order of what they print, in which messages come when a module has errors, and in names that Dafny counts over all modules.

These are 84 command lines: 7 programs with up to 15 modules, each with 12 sets of options, such as 1, 2, 4 or 8 solvers, `--isolate-assertions`, `--json-output` and `--resource-limit`. Some of the options switch this off. `expected` has what Dafny 4.11.0 printed for each, with [the hook](../hook) that gives its hashes a fixed seed. Two runs of Dafny gave the same.

- `maps`, `fuel`, `exports`, `hide`: what one module writes for another one, such as functions for map comprehensions, `{:fuel}`, exported names, and `hide` and `reveal`
- `many`: 12 modules with loops, and proofs that fail
- `wide`: modules with 120 lemmas each, and one that is empty
- `proj`: a project with several files

```
tools/target/release/trial run tests/modules ./sdafny OUT
```

All 84 are the same.
