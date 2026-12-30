datatype D = A | B(x: int, y: int) | C(d: D)
datatype E = Q(int)
method M(d: D, t: (int, int)) {
  match d { }
}
const Lit := 5
const Not: int := Lit + 1
