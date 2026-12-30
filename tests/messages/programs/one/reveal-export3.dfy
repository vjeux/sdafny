module A { export provides C, C.F class C { opaque function F(): int { 1 } } }
module B { import A method M(c: A.C) { reveal c.F(); c.reveal_F(); A.C.reveal_F(); } }
