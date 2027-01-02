// The hash of a struct whose first field is a struct with its own hash.
using System; using System.Collections.Generic;
class P { static void Main() { var hs = new HashSet<KeyValuePair<Guid, string>> { new(new Guid(), "a"), new(new Guid(), "b"), new(new Guid(), "a") }; Console.WriteLine(hs.Count); } }
