module A {
  method N() { }
  method M() { var a := 1; }
}
module B refines A {
  method M... { ...; N(); a := 4; }
}
