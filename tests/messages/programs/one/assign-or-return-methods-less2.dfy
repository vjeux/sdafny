class R { ghost predicate IsFailure() { true } ghost function PropagateFailure(): R { this } ghost function Extract(): int { 1 } }
class Q { method IsFailure() returns (b: bool) { b := true;
  } method PropagateFailure() returns (r: Q) { r := this;
  } method Extract() returns (i: int) { i := 1;
  } }
class P { var IsFailure: bool var PropagateFailure: int const Extract := 3 }
class O { predicate IsFailure() { true } }
method M(r: R) returns (s: R) { var x :- r;
  }
method N(r: Q) returns (s: Q) { var x :- r;
  }
method N2(r: P) returns (s: P) { var x :- r;
  }
method N3(r: O) returns (s: O) { :- r;
  }
method K0(r: R) { var x :- expect r;
  }
method K1(r: Q) { var x :- expect r;
  }
method K2(r: P) { var x :- expect r;
  }
method K3(r: O) { :- expect r;
  }
