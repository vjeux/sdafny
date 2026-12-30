module A { class C { } iterator I(c: C) yields (y: int) { } }
module B refines A {
  iterator I...
    requires true
    yield requires true
    reads this
    modifies this
    decreases 3
}
