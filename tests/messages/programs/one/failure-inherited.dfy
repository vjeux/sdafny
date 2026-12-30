trait T { function Extract(): int { 1 } }
class R extends T { predicate IsFailure() { true } function PropagateFailure(): R { this } }
method M(r: R) { :- expect r; }
method N(r: R) returns (s: R) { :- r; }
