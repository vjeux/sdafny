class C { constructor () { } method R() returns (x: int) { x := 1;
  } }
class D { method R() returns (x: int) { x := 1;
  } }
function F(): int { 1 }
method M(s: seq<int>, a: array<int>) modifies a { s[0] := 1;
  F() := 1;
  }
