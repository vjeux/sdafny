datatype R = Ok(v: int) | Bad { predicate IsFailure() { Bad? } function PropagateFailure(): R { this } function Extract(): int requires Ok? { v } }
method T(f: R) { var x :- expect f; var y :- assume {:axiom} f; var z :- assert f; :- expect f; }
