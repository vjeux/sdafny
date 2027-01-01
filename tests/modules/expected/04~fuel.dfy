fuel.dfy(2,56): Error: Fuel can only increase within a given scope.
  |
2 | module B { import opened A lemma {:fuel F, 5, 6} L2() { assert {:fuel F, 2, 3} F(5) == 5; } lemma Bad2() { assert F(2) == 4; } }
  |                                                         ^^^^^^

fuel.dfy(3,52): Error: assertion might not hold
  |
3 | module C { import opened A lemma L3() { assert F(1) == 2; } }
  |                                                     ^^


Dafny program verifier finished with 3 verified, 1 error
