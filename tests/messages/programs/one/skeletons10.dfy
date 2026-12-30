module A {
  iterator M() yields (x: int) { var a := 1; }
}
module B refines A {
  iterator M... { yield 1; ...; }
}
