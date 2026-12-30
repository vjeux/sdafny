module A { type T = int datatype D = X | Y const c := 1 function f(): int { 1 } }
module B { type T = int datatype E = X | Y const c := 1 function f(): int { 1 } }
module C { import opened A import opened B
  method M() { var t: T;
  } }
module D { import C
  method M() { var t: C.T;
  } }
module E { datatype P = Z datatype Q = Z }
module F { import E
  method M() { var x := E.Z;
  } }
module G { import opened E
  method M() { var x := Z;
  } }
module H { import A
  method M() { var x := A.X<int>;
  } }
