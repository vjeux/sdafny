datatype R = Ok(v: int) | Bad { predicate IsFailure() { Bad? } function PropagateFailure(): R { this } function Extract(): int requires Ok? { v } }
datatype S = Ok2 | Bad2 { predicate IsFailure() { Bad2? } function PropagateFailure(): S { this } }
datatype N = X
method A() returns (r: R) { r := Ok(1); }
method B() returns (r: S) { r := Ok2; }
method T1() { var x :- A(); }
method T2() { :- B(); }
method T8() returns (r: S) { :- 3; }
method T9() returns (r: S) { :- (1, 2); }
method T13() returns (r: S) { :- {1}; :- [1]; :- null; :- (x => x); }
method T14() returns (r: R) { var x, y :- Ok(1), 3; x, y :- Ok(1), A(); }
class P { var IsFailure: bool }
method T15(p: P) returns (r: P) { :- p; }
