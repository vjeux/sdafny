module A {
  method M() { var a := 1; while a < 3 { a := a + 1; } }
}
module B refines A {
  method M... { ...; while ... invariant true ...; }
}
