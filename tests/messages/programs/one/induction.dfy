class C { lemma {:induction x, this} L(x: nat) ensures x >= 0 { } lemma {:induction this, x} L1(x: nat) ensures x >= 0 { } }
lemma {:induction y, x} L2(x: nat, y: nat) ensures x + y >= 0 { }
