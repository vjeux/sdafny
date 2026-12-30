method M() { }
function F(): int { M(); 1 }
function G(): int { M() }
function H(): int { var x := M(); 1 }
function I(): int { 1 + M() }
const c := M()
