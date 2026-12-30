class C { var x: int }
method M4(c: C) { assert unchanged(3);
  assert unchanged(c`x);
  assert allocated(3);
  }
