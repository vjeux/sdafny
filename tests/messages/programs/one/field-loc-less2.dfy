class C { var x: int const c := 1 method Q() { } }
method N(a: int, c: C) { }
function F(c: C): int { var z := locals`q;
  1 }
method M(c: C, a: array<int>, b: array2<int>) {
  var q := 1;
  assert c`x == c`x;
  assert locals`q == locals`q;
  assert c`c == c`x;
  assert a`[0] == a`[0];
}
class E { method N(a: int, x: object) method N2(a: int) method M() { assert N`a == N`a;
  } }
