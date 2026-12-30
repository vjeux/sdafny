method {:timeLimit} M() { }
method {:timeLimit "a"} M1() { }
method {:verify 3} M2() { }
method {:vcs_split_on_every_assert 1} M3() { }
method {:isolate_assertions false} M4() { }
@TailRecursion(1, 2) @Fuel @Verify(3) @Options("--zz") @AutoContracts method M5() { }
@Nope method M6() { }
class {:autocontracts 1} C { var x: int predicate Valid() { true } constructor () { } method M() { } }
@Induction(x, x = 1) @Compile(2) @IsolateAssertions(1) @TimeLimit("a") @TimeLimitMultiplier @Trigger(x) lemma L(x: int) { }
datatype {:rust_rc 1} D = D
method M7() { assert {:split_here 1} true; assert {:error} true; @Assumption var b: bool; }
