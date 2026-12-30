datatype Dt = A | B(x: int) | B(y: int)
datatype Et = C?(z: int) | D(z: int)
function UpdateD(d: Dt): Dt { d.(y := 3) }
function UpdateE(e: Et): Et { e.(z := 0) }
