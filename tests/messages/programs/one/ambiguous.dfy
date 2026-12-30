module A { type T = int datatype D = X | Y const c := 1 function f(): int { 1 } }
module B { type T = int datatype E = X | Y const c := 1 function f(): int { 1 } }
module C { import opened A import opened B
  method M() { var t: T; var x := X; var c0 := c; var g := f(); } }
module D { import C
  method M() { var t: C.T; var x := C.X; var y := C.X<int>; var c0 := C.c; var g := C.f(); var u := C.T.z; } }
module E { datatype P = Z datatype Q = Z }
module F { import E
  method M() { var x := E.Z; var y := E.P.Z<int>; var z := E.P.Z<int>(); } }
module G { import opened E
  method M() { var x := Z; var y := P.Z<int>; } }
module H { import A
  method M() { var x := A.X<int>; var y := A.D.X<int>; var z := A.X<int>(); } }
