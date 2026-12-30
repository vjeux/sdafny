module A { class C { } iterator I(c: C, ghost g: int) yields (y: int) { } }
module B refines A {
  iterator I(ghost c: C, g: int) yields (y: int, z: int)
}
