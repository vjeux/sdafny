method M(x: int) ensures true { var x := 3; assume false; if x == 3 { } else; }
lemma L() ensures forall x: int :: x * x >= 0 || x == 1 {}
module A { export provides X  const X := 1 }
