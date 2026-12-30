module A { export E provides T export F extends E reveals S type T = int type S = int const c := 1 }
module B { import X = A`E import Y = A`{E, F} import Z = A method M(t: X.T, s: X.S, u: Y.S, v: Z.T) { var x: int := t; var y: int := u; print X.c; } }
abstract module C { import Q : A } module D { import R : A } module E { import C }
