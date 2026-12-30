class C { }
datatype D = A | B(D)
codatatype S = S(S)
method M(c: C, d: D, s: S, i: int, r: real, b: bool, ch: char, q: seq<int>, st: set<int>, m: map<int, int>, o: ORDINAL, bv: bv8) {
  var x := i + r; x := c + c; x := b + b; x := d < i; x := d <= d; x := c < c; x := i && b; x := !i; x := -b; x := -c; x := |i|; x := i / b; x := r / r; x := r % r; x := i % r; x := ch + ch; x := ch < ch; x := ch * ch;
  x := q + st; x := st * q; x := st - 1; x := m + m; x := m - st; x := i in 3; x := b in q; x := i in m; x := q < st; x := st < st; x := st !! q; x := o + o; x := o * o; x := o - 1; x := bv & i; x := bv | bv; x := i & i; x := bv ^ true; x := i == b; x := q == st; x := c == null; x := i == null; x := d == s; x := b ==> i; x := i <==> b; x := s ==#[true] s; x := d ==#[1] d; x := s ==#[1] d; x := i <= r; x := i as C; x := c as int; x := b as int; x := i as bool; x := 'a' as real; x := i is int; x := i is bool; x := c is C; x := d is C; x := d as ORDINAL;
}
