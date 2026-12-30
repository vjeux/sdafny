class C { constructor () { } method R() returns (x: int) { x := 1; } }
class D { method R() returns (x: int) { x := 1; } }
function F(): int { 1 }
method M(s: seq<int>, a: array<int>) modifies a { s[0] := 1; a[0..1] := 1; F() := 1; 3 := 4; var d := new D.R(); (1) := 2; null := null; M := 1; C := 2; a.Length := 3; |s| := 2; "a" := "b"; }
