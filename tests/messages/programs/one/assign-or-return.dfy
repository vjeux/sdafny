datatype R = Ok(v: int) | Bad { predicate IsFailure() { Bad? } function PropagateFailure(): R { this } function Extract(): int requires Ok? { v } }
datatype S = Ok2 | Bad2 { predicate IsFailure() { Bad2? } function PropagateFailure(): S { this } }
datatype N = X
method A() returns (r: R) { r := Ok(1); }
method A2() returns (r: R, x: int) { r := Ok(1); x := 3; }
method B() returns (r: S) { r := Ok2; }
method B2() returns (r: S, x: int) { r := Ok2; x := 1; }
method None() { }
method T0() returns (r: R) { :- None(); }
method T1() { var x :- A(); }
method T2() { var x :- Ok(1); }
method T3() returns (r: R) { var n := X; :- n; }
method T4() returns (r: R) { var x, y :- Ok(1); }
method T5() returns (r: R) { var x, y :- A(); }
method T6() returns (r: S) { var x :- Ok2; }
method T7() returns (r: S) { var x :- B(); }
method T8() returns (r: S) { :- 3; }
method T9() returns (r: S) { var x :- B2(); var y :- Ok2, 3; var z :- Ok2, 3, 4; }
method T10() returns (r: R) { var x, y :- Ok(1), 3, 4; }
method T11() returns (r: R) { :- Ok(1); }
method T12() returns (r: R) { var a := new int[3]; a[0..1] :- Ok(1); }
