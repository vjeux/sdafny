module A { method M() { while true modifies {} { } } }
module B refines A { method M... { while ... modifies {} { } } }
