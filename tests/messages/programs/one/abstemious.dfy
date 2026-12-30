codatatype S = N(h: int, t: S)
function {:abstemious} F(s: S): S { N(1, match G(s) case N(h, t) => t) }
function G(s: S): S { s }
function {:abstemious} H(s: S): S { match G(s) case N(h, t) => N(h, t) }
