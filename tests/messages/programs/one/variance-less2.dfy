class C { }
class E { }
method M(a: array<int>, b: array<nat>, f: int -> int, g: nat -> int, s: seq<int>, t: seq<nat>, co: C, co2: C?) { var x: array<int> := b;
  var z: nat -> int := f;
  var w: int -> int := g;
  var v: seq<nat> := s;
  var p: C := co2;
  var o: seq<C> := [co2];
  }
