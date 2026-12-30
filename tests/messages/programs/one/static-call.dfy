class C { function f(): int { 1 } method m() { } var x: int const c := 2 static function g(): int { f() } static method n() { m(); this.m(); } static function h(): int { this.f() + x + c } }
method M() { C.m(); var y := C.f(); var z := C.x; var w := C.c; print C.g(); }
function N(): int { C.f() + C.x + C.c }
