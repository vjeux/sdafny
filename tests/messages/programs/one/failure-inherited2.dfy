trait T { predicate IsFailure() { true } }
class R extends T { function PropagateFailure(): R { this } function Extract(): int { 1 } }
method M(r: R) { var x :- expect r; }
