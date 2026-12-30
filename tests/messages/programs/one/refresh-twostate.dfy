class C { var x: int twostate function F(): int { 1 } }
method M(c: C) { var f := c.F; print c.F(); }
