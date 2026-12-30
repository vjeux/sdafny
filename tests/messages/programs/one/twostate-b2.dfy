class C {
  var x: int
  twostate predicate P(new c: C, d: int) { old(x) == x }
  twostate lemma L(new c: C) { }
  function F(): int reads this { old(x) }
  lemma K() { L(this); assert P(this, 1); }
  method M(c: C) modifies this {
    label A: x := 1;
    assert old@A(x) == 1;
    assert old@B(x) == 1;
    L@A(c);
    L@B(c);
    assert P@A(c, 1);
    assert P@A(1, 1);
    var f := P;
    assert unchanged@A(c);
    assert unchanged@Z(c);
    assert fresh@A(c);
    assert allocated(x);
  }
}
