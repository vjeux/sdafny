class C { static opaque function F(): int { 1 } static function G(): int { 1 } static opaque function H(): int static method M() { } static const k := 1 static opaque const l := 1 }
method M() { reveal C.F(); reveal C.G(); reveal C.H(); reveal C.M(); reveal C.k; reveal C.l; reveal C.zz(); }
