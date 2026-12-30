class C { twostate function F(x: int): int { x } twostate predicate P() { true } function G(c: C): int { c.F(1) + (var h := c.F; 1) } }
twostate function T(): int { 1 }
function H(): int { T() }
function H2(): int { var f := T; 1 }
method M() { var f := T; var x := T(); var c := new C; var g := c.F; }
