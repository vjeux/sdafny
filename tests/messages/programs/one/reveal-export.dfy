module A { export provides C, C.F, F, k class C { opaque function F(): int { 1 } } opaque function F(): int { 1 } opaque const k := 1 }
module B { import A method M(c: A.C) { c.reveal_F(); A.reveal_F(); A.reveal_k(); } }
