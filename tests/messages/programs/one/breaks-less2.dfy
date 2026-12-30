method M() {
  break;
  continue;
  while true { break break;
  break L;
  label K: while true { continue K;
  break K;
  } }
  label A: { break A;
  continue A;
  }
  label A: { label A: { } }
  assert B: true;
  assert B: true;
  while true { calc { 1;
  { break;
  } 1;
  } forall x: int { break;
  } assert true by { break;
  } assert true by { return;
  } }
}
