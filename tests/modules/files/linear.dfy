// A solver keeps `smt.arith.nl` when it is reset, and Dafny only ever turns it off. So what a module can prove depends on the modules before it.
// Each module has one proof, so that it always gets the solver of the one before it.

module First {
  lemma Positive(x: int, y: int)
    requires 0 < x && 0 < y
    ensures 0 < x * y
  {}
}

@DisableNonlinearArithmetic
module Second {
  lemma Positive(x: int, y: int)
    requires 0 < x && 0 < y
    ensures 0 < x * y
  {}
}

module Third {
  lemma Positive(x: int, y: int)
    requires 0 < x && 0 < y
    ensures 0 < x * y
  {}
}

module {:disableNonlinearArithmetic false} Fourth {
  lemma Positive(x: int, y: int)
    requires 0 < x && 0 < y
    ensures 0 < x * y
  {}
}

module {:disableNonlinearArithmetic true} Fifth {
  lemma Sum(x: int, y: int)
    requires 0 < x && 0 < y
    ensures 0 < x + y
  {}
}

module Sixth {
  lemma Square(x: int)
    ensures 0 <= x * x
  {}
}
