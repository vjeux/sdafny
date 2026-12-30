trait T { method M(a: int, ghost b: int) returns (c: int, ghost d: int) function F(a: int, ghost b: int): int opaque function G(): int }
class C extends T { method M(ghost a: int, b: int) returns (ghost c: int, d: int) { c := 1; d := 1; } function F(ghost a: int, b: int): int { 1 } function G(): int { 1 } }
