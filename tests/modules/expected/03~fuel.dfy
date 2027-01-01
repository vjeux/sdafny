fuel.dfy(1,20): Info: auto-accumulator tail recursive
  |
1 | module A { function F(n: nat): nat { if n == 0 then 0 else 1 + F(n - 1) } lemma L() { assert F(3) == 3; } lemma Bad() { assert F(3) == 4; } }
  |                     ^

fuel.dfy(1,20): Info: decreases n
  |
1 | module A { function F(n: nat): nat { if n == 0 then 0 else 1 + F(n - 1) } lemma L() { assert F(3) == 3; } lemma Bad() { assert F(3) == 4; } }
  |                     ^

fuel.dfy(1,132): Error: assertion might not hold
  |
1 | module A { function F(n: nat): nat { if n == 0 then 0 else 1 + F(n - 1) } lemma L() { assert F(3) == 3; } lemma Bad() { assert F(3) == 4; } }
  |                                                                                                                                     ^^

fuel.dfy(2,56): Error: Fuel can only increase within a given scope.
  |
2 | module B { import opened A lemma {:fuel F, 5, 6} L2() { assert {:fuel F, 2, 3} F(5) == 5; } lemma Bad2() { assert F(2) == 4; } }
  |                                                         ^^^^^^

fuel.dfy(2,119): Error: assertion might not hold
  |
2 | module B { import opened A lemma {:fuel F, 5, 6} L2() { assert {:fuel F, 2, 3} F(5) == 5; } lemma Bad2() { assert F(2) == 4; } }
  |                                                                                                                        ^^

fuel.dfy(3,52): Error: assertion might not hold
  |
3 | module C { import opened A lemma L3() { assert F(1) == 2; } }
  |                                                     ^^


Dafny program verifier finished with 4 verified, 3 errors
