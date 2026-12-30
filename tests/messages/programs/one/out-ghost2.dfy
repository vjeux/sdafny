class C { var f: int }
method H() returns (ghost r: int, ghost s: int) { r := 1; s := 2; }
method M(c: C, a: array<int>) modifies c, a {
  c.f, a[0] := H();
}
