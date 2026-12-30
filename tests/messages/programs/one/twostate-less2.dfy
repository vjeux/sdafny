class C { var x: int twostate predicate P(new c: C, d: int) { old(x) == x } twostate lemma L(new c: C) { } function F(): int reads this { old(x) } lemma K() { L(this);
  L@A(this);
  assert P(this, 1);
  assert P@B(this, true);
  label A: L@A(3);
  } method M(c: C) modifies this { label A: x := 1;
  assert old@A(x) == 1;
  assert old@B(x) == 1;
  L@A(c);
  assert P@A(c, 1);
  assert P@A(1, 1);
  var f := P;
  assert unchanged@A(c);
  assert fresh@A(c);
  } }
