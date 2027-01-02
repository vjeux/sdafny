# Against the IL

This looks whether the translator has lost or changed something. It reads the same compiled files as the translator, with .NET's own library for that (System.Reflection.Metadata) and not with the translator's reader, so a mistake in there shows up, too. Then it reads the Blood program that the translator has made. Each function in there says in the comment in front of it which method it comes from. Both are turned into a list of what they do, and the two lists have to be the same.

```
cd translator/audit && dotnet build -c Release -o out
dotnet out/audit.dll DAFNY-RELEASE PROGRAM                     compares all. PROGRAM is the directory that `translator write` has made
dotnet out/audit.dll DAFNY-RELEASE PROGRAM one NAME raw ways   what both sides of one function do
dotnet out/audit.dll DAFNY-RELEASE PROGRAM lose OUT 1          changes single things in copies, and counts which of them are found
DOTNET_STARTUP_HOOKS=$PWD/out/audit.dll AUDIT=PROGRAM DAFNY-RELEASE/dafny     asks .NET itself which methods run
```

It needs .NET 8, 13 GB of memory, and a minute on a machine with many processors. It ends with 1 if there is a difference.

## What is compared

For sDafny that is 147,297 functions, made from 67,166 methods, with 1,348,081 things in the IL:

- **Calls:** which method, how often, and for a virtual call the method that it asks for. Also new objects, delegates with their method, and calls of delegates. 340,000 direct calls, 81,000 virtual ones, 47,500 new objects.
- **Arguments:** constants with the call and the position that they are for, and which variable stands at which position (357,000).
- **Texts,** by what they say, and numbers, by who gets them. Small ones count as well.
- **Fields:** each load and store, with the name of the field or its place in the object, and the value if it is a constant. Elements of arrays. Constants for local variables, by the number of the variable.
- **Exceptions:** `throw`, `throw` again, and each handler with its kind and type. Behind a `finally`, the exception has to go on.
- **Operations** with their constants, conversions, casts, boxes, `switch` with the numbers that go to one place.
- **Conditions,** by what comes first on each of their two ways. So `if a < b` and `if a >= b` are not the same, unless what stands in them has changed places, too. That works for 150,188 of 173,238.
- **The order** of two calls in one block, if each of them is there once (86,000 pairs).

Some things can't be seen in one function alone:

- **Virtual calls:** for each class that there can be an object of, the method that .NET would run is worked out again. 877,538 pairs of a method and a class, all as they should be. None is missing where a call with known types needs it.
- **.NET itself is asked, too,** because whoever misreads a rule once can do so twice. With a startup hook this program runs inside of the .NET that Dafny brings along. It asks there for 1,196,233 pairs of a class and a virtual method which code will run, and for 2,479 types which class compares them by default. All are the same. In the first round, four of the default comparers were others, with the same results.
- **Shared code:** generic code for classes gets a list of the exact types from its caller, as a number. Each number has to stand for the same types everywhere. For 1,915 of 36,159 such calls that can't be told.
- **All methods:** the files have 210,434. 67,166 are translated, 725 are written by hand, 9,925 have no code, and nothing calls the other 132,618, but for 83. Who gets to one of those ends the program with a message. 61 of them are left out on purpose (`gap:` in `runtime/` and `dafny/`), 22 belong to .NET's own runtime or to ICU.

What is written by hand is not compared. It has [tests of its own](../../tests/dotnet/README.md).

## What may be different

The translator works out some things beforehand, and so does this, on its own. Each reason has a name in the code, and the program prints how often it was needed. The largest ones:

- **40,440:** a virtual call is a direct one, because nobody can override the method
- **26,250:** a variable begins with zeros, because Blood wants a value
- **21,412:** a variable lies in the frame, because something has its address
- **10,586:** whether the initializer of a class has run is asked in another order, or not as often
- **10,206:** what .NET's compiler for machine code does itself: `Unsafe.As`, `typeof(T).IsValueType`, `EqualityComparer<T>.Default` and 35 others
- **7,435:** `Object`'s constructor and finalizer, and two others that do nothing
- **6,766:** a block that only returns a constant stands at each jump to it
- **3,478:** messages of the libraries: the text stands where the IL asks for it by its name
- **3,410:** a cast to what the value is known to be
- **2,903:** a value in a box is never null
- **2,180:** `typeof(T) == typeof(int)` is known for each instance of generic code
- **2,232:** values and variables that nobody reads
- **827:** blocks that are there several times, because one `switch` jumps to several places of a loop. Blood has no `goto`. That is so in three functions
- **1,153:** arithmetic and comparisons with two constants
- **411:** a `try` whose code can't fail needs no handlers

For 1,820 loads and stores, the program doesn't say which field it is, and only the kind of the value is compared.

## What it found

One mistake, at 27 places. Where both ways of a condition lead to the same place, the translator left out the condition, and with it what it calls. Mostly that was only a comparison, but 11 functions lost a call. `x.Kind == 3 && OperatingSystem.IsWindows() || x.Kind == 1` asked for `Kind` once and not twice. In sDafny, all of these calls only look something up, so it did the same. It is corrected, and [tests/programs](../../tests/programs/branches.cs) has such conditions.

Later, when the translator took over more of .NET's rules for interfaces and for methods that override others, it also noticed each place where the two readers disagreed about them. Now there is no difference.

## Does it see a loss?

`lose` takes 400 files, changes single things in copies of them at random places, one in each function, and compares again. Three rounds with 12,195 changes:

- a call left out, or of another method with the same types: 1,200 of 1,200
- another text: 600 of 600
- another number: 598 of 600
- `true` for `false`: 560 of 600
- a `throw` left out: 600 of 600
- the exception doesn't go on behind a `finally`: 600 of 600
- a number left out of a `switch`, or another one: 279 of 279
- a write to a field left out: 597 of 600
- a write to a static field or an element left out: 1,124 of 1,124
- another field of the same class, or another place: 1,798 of 1,800
- another class in a cast, a handler or a `new`: 600 of 600
- `<` for `<=`, `+` for `-`: 600 of 600
- `<` for `>=`, `==` for `!=`: 568 of 600
- a constant for a variable left out: 542 of 600
- two arguments that change places: 356 of 600
- two calls that change places: 280 of 592
- a check for null left out: 27 of 600

Some of those that are not found change nothing: a variable that is zero already gets a zero.

What it doesn't see:

- **Checks for null.** The IL has none, because .NET's `ldfld` looks by itself.
- **The order** of things in different blocks, or where a method is called several times.
- **Which value** goes into a variable or a field, if it is no constant.
- **The garbage collector:** whether all references are in the frame when it runs.
