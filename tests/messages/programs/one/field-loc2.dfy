class C { var x: int }
method M(c: C, a: array<int>) { assert c`x == c`x; assert a`[0] == a`[0]; var z := locals`q; }
