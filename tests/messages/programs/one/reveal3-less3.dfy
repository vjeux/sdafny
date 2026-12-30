method M() { reveal (1 + 2);
  hide *;
  }
opaque function F(): int { 1 }
function G(): int { reveal F();
  reveal *;
  1 }
