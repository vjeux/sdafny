trait T { predicate IsFailure() { true } function PropagateFailure(): T { this } function Extract(): int { 1 } }
class R extends T { }
method M(r: R) { var x :- expect r; }
method N(r: R) returns (s: T) { var x :- r; }
