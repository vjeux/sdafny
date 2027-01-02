// What a function does, one thing after the other, in a form that is the same for IL and for Blood.

using System.Collections.Generic;
using System.Collections.Concurrent;

/// One thing that a function does.
sealed class Fact {
  /// call, virtual, new, invoke, delegate, text, number, null, load, store, address, throw, rethrow, catch, filter, finally, fault, switch, ...
  public string K;
  public string T = "";
  /// Where: a place in the IL, or a line of the function.
  public int At, Block = -1;
  /// Not there in the other program for this reason, and that is right.
  public string May;
  // ---- loads, stores and addresses
  /// The field by its name, and by its place in bytes behind what the address is of. Blood has one of the two.
  public string Field; public int Off = -1;
  /// The bytes that are known, and the fields whose places have to be found out from how the functions use them.
  public int Known; public string[] Open;
  /// How many fields lie in each other on the way.
  public int Deep;
  /// There is no object that could be null.
  public bool Sure;
  /// Through an address, though it is a variable or a field: as a value of another type.
  public bool Through;
  /// Which kind of value, as the functions of the runtime name it: I for 32 bits, L for a reference, `.` for a struct.
  public char Letter;
  public bool Volatile;
  /// A constant that is written, or "_".
  public string Value = "_";
  /// v a variable, o an object, s a static field, l an address, f a variable in the frame.
  public char Base;
  /// A static field: in IL which one, in Blood the numbers of its place.
  public string Static; public FDef StaticField; public Ty StaticOwner;
  /// What the numbers that stand for types and methods mean here.
  public Meth Callee;
  /// For a call: the variables among its arguments, `v3` for a local one and `a0` for an argument of the method itself.
  public string[] With;
  /// The number of the list of exact types that shared code gets, or which entry of its own list the caller passes on.
  public string Row;
  /// A comparison that goes into a variable of the translator.
  public bool Kept;
  /// A comparison whose result is a value and not a condition: 1, or 2 if it is the opposite.
  public int Sign;
  /// For an operation: where its first value comes from.
  public Fact Left;
  /// A block that only returns a constant can stand at each jump to it: how many there are.
  public int Ways;
  /// A local variable that gets a constant. In Blood: whether that is at the very beginning. In the IL: whether it can happen again.
  public int Var = -1; public bool First, Again;
  /// A variable that the translator made, for a value on .NET's stack.
  public bool Made;
  /// A static field of a type whose name two assemblies have: the program does not say which one it means.
  public bool Vague;

  public string Text => K is "load" or "store" or "address" ? $"{K} {(Static != null ? "static " + Static : Field ?? "")}{(Off >= 0 ? "@" + Off : "")}:{Letter}{(Volatile ? " volatile" : "")}{(K == "store" ? " = " + Value : "")}" : T == "" ? K : K + " " + T;
  public override string ToString() => Text + (Var >= 0 ? $" (variable {Var}{(Again ? ", more than once" : "")}{(First ? ", at the beginning" : "")})" : "") + (May != null ? $" ({May})" : "");
}

/// Counts how often something was explained by a rule.
static class Rules {
  public static readonly ConcurrentDictionary<string, int> Count = new();
  public static void Hit(string rule, int n = 1) => Count.AddOrUpdate(rule, n, (_, k) => k + n);
}
