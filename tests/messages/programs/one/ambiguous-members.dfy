module A { method m() { } const c := 1 class K { static const z := 1 } }
module B { method m() { } const c := 2 class K { static const z := 1 } }
abstract module C { import opened A import opened B
  export reveals * }
module D { import opened A import opened B method N() { m(); print c; var k: K; print K.z; } }
