module A { type T = int const c := 1 }
module B { type T = int const c := 1 }
module C { export provides T, c import opened A import opened B }
module E { import C method M() { var t: C.T; print C.c; } }
