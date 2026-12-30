module A { ghost const c: int }
module B refines A { const c := 3 }
