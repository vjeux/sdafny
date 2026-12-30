trait T { }
type A
type B(==)
codatatype Co = Co(Co)
datatype D = D(ghost x: int, f: int -> int)
method M<X, Y(==)>(a: A, b: B, x: X, y: Y, s: seq<X>, c: Co, d: D, f: int -> int, sa: seq<A>, sd: seq<D>) {
  var r := a == a;
  r := x == x;
  r := s == s;
  r := x in s;
  r := s <= s;
  r := s < s;
  r := d == d;
  r := f == f;
  r := c == c;
  r := a in sa;
  r := d !in sd;
  r := sd <= sd;
  r := {c} == {c};
}
