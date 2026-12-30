trait A { function F(): int } datatype D extends A = D { function F(): bool { true } } datatype E extends A = E codatatype S extends A = S { function F(): int { 1 } } type T extends A { function F(): int { 2 } } newtype N extends A = int { function F(): int { 3 } }
trait O extends object { } datatype P extends O = P
method M(a: A, d: D, s: S, n: N) { var x: A := d; var y: D := a; var z: A := s; var w := a as D; var v := a is N; var u := d == a; var t: object := a; var r := [a, d]; var q := {a}; }
