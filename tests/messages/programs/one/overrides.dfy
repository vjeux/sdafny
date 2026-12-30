trait T { method M(x: int) returns (y: int) requires x > 0 function F(x: int): int static method S() const c: int var v: int }
class A extends T { method M(x: bool) returns (y: int) { y := 1; } function F(x: bool): int { 1 } }
class B extends T { method M(x: int) returns (y: bool) { y := true; } function F(x: int): bool { true } }
class C extends T { method M() returns (y: int) { y := 1; } function F(): int { 1 } }
class D extends T { method M<X>(x: int) returns (y: int) { y := 1; } function F<X>(x: int): int { 1 } }
class E extends T { ghost method M(x: int) returns (y: int) { y := 1; } ghost function F(x: int): int { 1 } }
class G extends T { static method M(x: int) returns (y: int) { y := 1; } static function F(x: int): int { 1 } }
class H extends T { method M(z: int) returns (y: int) { y := 1; } function F(z: int): int { 1 } const c := 1 var v: int }
class I extends T { lemma M(x: int) returns (y: int) { y := 1; } predicate F(x: int) { true } }
