module A {
  predicate P(x: int) { x > 3 }
  function F(x: int): int requires x >= 0 ensures F(x) >= 0 { if x == 0 then -1 else F(x - 1) + 1 }
  method Loop(n: nat) returns (r: nat) ensures r == n * 2 { r := 0; var i := 0; while i < n invariant r == i * 2 { i := i + 1; r := r + 1; } }
  method Call(s: seq<int>, i: int) returns (x: int) { x := s[i]; assert P(x); assert x != 7 by { assume {:axiom} x != 8; } }
  lemma L(a: set<int>) ensures |a| >= 0 && a != {} { }
}
module B refines A { lemma M() ensures false { } }
