datatype D = D(a: int, b: bool)
method M(s: seq<int>, m: map<int, bool>, im: imap<int, bool>, ms: multiset<int>, d: D) {
  var x: int := s[0 := 1]; var y: bool := m[1 := true]; var z: int := d.(a := 1); var a := s[true := 1]; var b := s[0 := true];
  var c := m[true := true]; var e := m[1 := 1]; var f := im[true := true]; var g := im[1 := 1]; var h := ms[true := 1]; var i := ms[1 := true]; var j := d.(a := true); var k := d.(c := 1); var l := d.(a := 1, a := 2);
}
