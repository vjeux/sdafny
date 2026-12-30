class C { var f: int }
method H() returns (ghost r: int) { r := 1; }
method M(c: C) modifies c { c.f := H(); }
