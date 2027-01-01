module A { function F(n: nat): nat { if n == 0 then 0 else 1 + F(n - 1) } lemma L() { assert F(3) == 3; } lemma Bad() { assert F(3) == 4; } }
module B { import opened A lemma {:fuel F, 5, 6} L2() { assert {:fuel F, 2, 3} F(5) == 5; } lemma Bad2() { assert F(2) == 4; } }
module C { import opened A lemma L3() { assert F(1) == 2; } }
module D { import opened A lemma L4() { assert F(1) == 1; } }
