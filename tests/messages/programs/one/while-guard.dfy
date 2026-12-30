module A { method M() { var a := 1; while * decreases * { } } }
module B refines A { method M... { ...; while true ... } }
