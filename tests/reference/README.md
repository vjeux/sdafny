# The reference

What Dafny 4.11.0 does with 3,294 command lines. sDafny has to do the same.

- `jobs/*.tsv`: one command line per row: a name, the directory to start in, and the arguments behind `dafny verify`.
- `expected/*.tsv`: for each of them the exit code, the SHA-256 of what was printed, the number of questions to Z3, and one SHA-256 for the texts of all of them, whatever order they were asked in.

Nine of the eleven lists ran twice, once with eight solvers and once with one. Both runs were the same in everything: exit codes, printed text, and all 37,478 questions. The standard library (`stdlib.tsv`) and AWS (`mpl.tsv`) ran only once so far.

## The programs

Each project lies in a directory of its own below one common directory:

- `evm.tsv`: [evm-dafny](https://github.com/Consensys-Incorporated/evm-dafny) e2e52e8 in `evm-dafny`, with [DafnyCrypto](https://github.com/Consensys/DafnyCrypto) b7e811d in its `libs/DafnyCrypto` (a newer commit than the project itself names)
- `mpl.tsv`: [aws-cryptographic-material-providers-library](https://github.com/aws/aws-cryptographic-material-providers-library) e22395a, with its submodules `libraries` and `smithy-dafny`
- `daisy.tsv`: [daisy-nfsd](https://github.com/mit-pdos/daisy-nfsd) 68530c3
- `libraries.tsv`: [libraries](https://github.com/dafny-lang/libraries) b486ff7
- `dafny44.tsv`: [Dafny4.4](https://github.com/hath995/Dafny4.4) 685ae2c
- `evoting.tsv`: [e-voting](https://github.com/uuverifiers/e-voting) 4101b7f
- `humaneval.tsv`: [HumanEval-Dafny](https://github.com/JetBrains-Research/HumanEval-Dafny) 69c950c
- `mpi.tsv`: [DafnyMPI](https://github.com/Dargones/DafnyMPI) 36f4e61
- `dafnybench.tsv`: [DafnyBench](https://github.com/sun-wendy/DafnyBench) 0cd28fe
- `stdlib.tsv` and `own-tests.tsv`: [dafny](https://github.com/dafny-lang/dafny) v4.11.0 in `dafny`: its standard library, and the test programs of its integration tests

## Run it

You need .NET 8, the release 4.11.0 of Dafny, Rust for the tools, and the projects.

```
(cd tools && cargo build --release)
(cd tests/hook && dotnet build -c Release -o out)
export DOTNET_STARTUP_HOOKS=$PWD/tests/hook/out/hook.dll HOOK_SEED=0 FAKEZ3_VERSION=4.12.1
T=$PWD/tools/target/release
$T/dafbench run --jobs tests/reference/jobs/daisy.tsv --base PROJECTS --hashes --out /tmp/daisy --par 4 -- \
    dotnet DAFNY/Dafny.dll verify --cores 8 --solver-path $T/fakez3
$T/dafbench check /tmp/daisy tests/reference/jobs/daisy.tsv PROJECTS tests/reference/expected/daisy.tsv
```

## What it doesn't show

- The stand-in for Z3 says that everything is proved. So no message for a proof that fails is in here.
- Dafny's own tests all ran as `dafny verify --allow-warnings`, not with the options that each of them asks for. 460 of them have mistakes that Dafny finds before it asks Z3 anything.
- Two of Dafny's tests are left out, because Dafny 4.11.0 never ends on them without the option that they ask for: `dafny0/OnDemandResolutionCycle.dfy` and `git-issues/git-issue-2134.dfy`.
- All programs together reach 69% of the code in Dafny's core, without what is only for compiling. The bytes of the compiled methods were counted that ran at least once.
