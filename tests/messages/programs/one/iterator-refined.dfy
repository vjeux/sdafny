module A { iterator Zeros() yields (x: nat) { while * { yield 0; } } iterator Twos() yields (x: nat) ensures |xs| == 2 }
module B refines A { iterator Zeros ... yield ensures x == 1 }
module C refines A { iterator Zeros ... { while ... { assert |xs| == 0; } } iterator Twos ... { yield 2; } }
