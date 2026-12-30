class C { opaque function F(): int { 1 } function G(): int { 1 } opaque function H(): int method M() { } const k := 1 }
method M(c: C) { c.reveal_F();
  }
type T
method O(t: T) { t.reveal_zz();
  }
