module A { export provides C, C.F, F, k class C { opaque function F(): int { 1 } } opaque function F(): int { 1 } opaque const k := 1 }
module B { import A method M(c: A.C) { reveal c.F(); reveal A.F(); reveal A.k; } }
