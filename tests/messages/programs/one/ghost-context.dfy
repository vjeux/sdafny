codatatype S = N(h: int, t: S)
datatype L = Nil | Cons(L)
class C { }
twostate predicate TP(c: C) { fresh(c) }
method M(s: S, l: L, c: C, k: nat) {
  var a := fresh(c);
  var b := unchanged(c);
  var d := l < l;
  var e := s ==#[k] s;
  var f := s !=#[k] s;
  var g := old(c);
  var h := allocated(c);
  var i := l > l;
}
