class C { method Q() { } var a: array<int> }
method M(c: C) { var r := c`Q; }
method M2(c: C) { var r := c`[1]; }
method M3(c: C) { var r := c.a`[1, 2]; }
method M4(c: C) { var r := c`zz; }
method M5(c: C, i: int) { var r := i`zz; }
