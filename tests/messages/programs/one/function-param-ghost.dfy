module A { function F(a: int, ghost b: int): int function G(a: int): int }
module B refines A { function F(ghost a: int, b: int): int { 1 } function G(a: int, b: int): int { 1 } }
