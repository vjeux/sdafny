class C { opaque function F(): int { 1 } function G(): int { 1 } opaque function H(): int method M() { } var x: int const k := 1 opaque const l := 1 }
datatype D = D { opaque function F(): int { 1 } }
method M(c: C, d: D) { reveal c.F();
  reveal c.G();
  reveal c.k;
  reveal c.l;
  reveal C.F();
  reveal C.G;
  reveal d.F;
  reveal D.F();
  }
type T
newtype N = int { opaque function F(): int { 1 } }
method O(t: T, n: N) { reveal t.zz;
  reveal n.F;
  reveal N.F;
  }
