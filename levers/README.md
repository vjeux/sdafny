# Tried for the plan

`z3-4.12.1-shared-beginnings.patch` changes the official Z3 4.12.1 (tag `z3-4.12.1`). It is a measurement and no product: it shows what it saves to read each beginning only once, and that the answers stay the same.

```
git clone --depth 1 --branch z3-4.12.1 https://github.com/Z3Prover/z3 && cd z3
patch -p1 < ../levers/z3-4.12.1-shared-beginnings.patch
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release && ninja -C build z3
```

Questions are recorded with `fakez3` (`FAKEZ3_DIR=QUESTIONS`). `beginnings --questions QUESTIONS --out /tmp/list` puts those with the same beginning next to each other. Then the changed Z3 goes through such a list:

```
FORKZ3_LIST=/tmp/list-0.txt FORKZ3_OUT=/tmp/shared.tsv build/z3 ANY.smt2
```

It wants the name of some file, but doesn't read it. With `FORKZ3_ALONE=1` each question gets a process of its own, to compare. A row of the result has the question, its answer, and what Z3 counted: resources, conflicts, instantiations, and seconds of processor time.

The first version of this went through Z3's library instead of its program. There, 149 of 11,684 questions took another path than with the program, because the library makes some terms in another order. That is why the change is in the program itself.

Z3 has the MIT license, too.
