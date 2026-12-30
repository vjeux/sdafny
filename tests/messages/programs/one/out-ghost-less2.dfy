class C { ghost var g: int var f: int }
ghost method G() returns (r: int) { r := 1;
  }
lemma L() returns (r: int) { r := 1;
  }
method H() returns (ghost r: int, ghost s: int) { r := 1;
  s := 2;
  }
method M(c: C, a: array<int>) modifies c, a {
  var x := 1;
}
