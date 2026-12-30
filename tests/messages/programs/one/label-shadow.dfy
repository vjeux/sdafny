twostate function F(x: int): int requires A: x > 0 requires A: x > 1 { x }
method M(x: int) requires A: x > 0 requires A: x > 1 ensures A: true { assert A: true; assert A: true; }
iterator I(x: int) requires A: x > 0 requires A: x > 1 yield requires A: true { }
function G(x: int): int requires A: x > 0 requires A: x > 1 { x }
