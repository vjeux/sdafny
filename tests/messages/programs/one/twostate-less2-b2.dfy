class C {
  var x: int
  twostate predicate P(new c: C, d: int) { old(x) == x }
  twostate lemma L(new c: C) { }
  lemma K() { L(this);
  assert P(this, 1);
  }
  method M(c: C) modifies this {
    label A: x := 1;
    assert old@A(x) == 1;
    L@A(c);
    assert P@A(c, 1);
    var f := P;
    assert unchanged@A(c);
    assert fresh@A(c);
    assert allocated(x);
  }
}
