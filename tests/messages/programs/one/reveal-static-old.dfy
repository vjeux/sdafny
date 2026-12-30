class C { opaque function F(): int { 1 } }
method M() { reveal C.F(); C.reveal_F(); }
