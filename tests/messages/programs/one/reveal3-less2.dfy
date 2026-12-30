method M() { reveal (1 + 2);
  reveal x.y;
  hide *;
  hide zz;
  hide M;
  }
opaque function F(): int { 1 }
function G(): int { reveal F();
  reveal zz();
  reveal *;
  1 }
