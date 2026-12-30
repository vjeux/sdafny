datatype R = Ok(Extract: int) | Bad { predicate IsFailure() { Bad? } function PropagateFailure(): R { this } }
method T(f: R) { :- expect f; }
method U(f: R) returns (r: R) { :- f; }
