module A { export provides C, F, G opaque function F(): int { 1 } function G(): int { 1 } class C { opaque function F(): int { 1 } } }
module B { import A import opened X = A method M(c: A.C) { reveal A.F();
  reveal A.G();
  reveal G;
  } }
