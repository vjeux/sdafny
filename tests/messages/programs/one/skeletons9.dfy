module A {
  method M() { var a := 1; }
}
module B refines A {
  method M... { ...; { assert ...; } { ...; } }
}
