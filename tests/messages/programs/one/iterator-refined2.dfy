module A { iterator Twos(n: int) yields (x: nat) ensures |xs| == 2 requires n > 0 decreases n }
module B refines A { iterator Twos ... { yield n; } }
