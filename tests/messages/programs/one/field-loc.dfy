class C { var x: int const c := 1 method Q() { } }
method N(a: int, c: C) { }
function F(c: C): int { var z := locals`q; 1 }
method M(c: C, a: array<int>, b: array2<int>) {
  var q := 1;
  assert c`x == c`x;
  assert locals`q == locals`q;
  assert locals`zz == locals`q;
  assert N`a == N`a;
  N(M`a, c);
  assert forall u: int :: locals`u == locals`q;
  assert c`Q == c`x;
  assert c`zz == c`x;
  assert c`c == c`x;
  assert a`[0] == a`[0];
  assert b`[0] == b`[0];
  assert c`[0] == a`[0];
  assert q`x == a`[0];
}
class E { method N(a: int, x: object) method N2(a: int) method M() { assert N`a == N`a; } method Q() { N(1, N`a); N(1, N`zz); N(1, N2`a); N(1, locals`a); } }
