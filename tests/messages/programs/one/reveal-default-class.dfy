opaque function H(): int
opaque const l: int
const k := 1
method M() { reveal H(); reveal l; reveal k; reveal M(); }
