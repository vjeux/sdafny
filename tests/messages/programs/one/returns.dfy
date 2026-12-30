method M() returns (x: int, y: bool) { return true, 1; }
method N() returns (x: int) { return 1, 2; }
method O() { return 1; }
method P() returns (x: int) { return M(); }
method Q() returns (x: int, y: int) { return M(); }
method R() { var a: bool, b: int := M(); var c := M(); var d := O(); var e, f, g := M(); O() := 1; M(); N(1); var h: bool := N(); }
function F(): int { M() }
function G(x: int): int requires x ensures 1 decreases M { if x then 1 else 2 }
