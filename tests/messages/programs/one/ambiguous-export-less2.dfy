module A { type T = int const c := 1 }
module B { type T = int const c := 1 }
module E { import C method M() { var t: C.T;
  print C.c;
  } }
