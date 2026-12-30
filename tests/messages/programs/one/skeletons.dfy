module A { class C { var f: int }
  method M(c: C, x: int) modifies c decreases * {
    var a := 1;
    a := 2;
  }
  method N() { var a := 1; while a < 3 decreases 3 - a { a := a + 1; } }
  method O(c: C) modifies c { modify c { c.f := 1; } }
}
module B refines A {
  method M... { assert ...; ...; }
  method N... { ...; while ... decreases 1 { } }
  method O... { modify ...; }
}
