method M() {
  while true { break break;
  label K: while true { continue K;
  break K;
  } }
  label A: { break A;
  }
  assert B: true;
  while true { calc { 1;
  { break;
  } 1;
  } assert true by { return;
  } }
}
