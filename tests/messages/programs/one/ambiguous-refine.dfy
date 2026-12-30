module A { type T = int const c := 1 }
module B { type T = int const c := 1 }
module C { import opened A import opened B }
module D refines C { }
module E { import D import C method M() { var t: D.T; print D.c; var u: C.T; print C.c; var x := D.T; } }
