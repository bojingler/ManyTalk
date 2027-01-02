# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### What to change in a program of 0.11

1. **A supervised child waits at a division by zero.** *Without an error:* `child := [ 1 / 0 ] futureSupervised. [
   child isPending ] whileTrue: [ Processor yield ]` ended, and now it doesn't: the child waits for the process that
   created it. Wait on the child, with `value`, `awaitOutcome` or `awaitOutcomeOrOffer`, or handle the `ZeroDivide`
   inside it. An `on: Exception do:` around that wait gets `RestartOffered`. An answer plan that chooses `#resume` for
   every exception now applies to a `ZeroDivide` too; put the entry for `ZeroDivide` first. *With an error:* if only
   another process waits for the child, the program ends with a deadlock report.

2. **A cleanup block of a failing task scope body keeps its handlers while a handler or a restart outside takes over.**
   This concerns a program only where such a cleanup block sets up a handler or a restart around a further cleanup
   block, and the transfer begins within that:

   ```smalltalk
   [ TaskScope run: [ :scope | [ KeyNotFound signal ] ensure: [
       [ [ Warning signal: 'w' ] ensure: [ self tidyUp ] ] on: Notification do: [ :n | … ] ] ] ]
           on: Warning do: [ :w | w return: #left ]
   ```

   | `tidyUp` | in 0.11.0 | now |
   |---|---|---|
   | signals a `Notification`, and the handler resumes it | its default action ran | it answers the handler's value; the whole is `#left` as before |
   | signals a `Notification`, and the handler completes, by its end or `return:` | the whole was `#left` | the handler replaces the transfer: a `ScopeFailure` with the `KeyNotFound` |
   | signals an `Error` that the handler takes in the same way | a `ScopeFailure` with that `Error` | a `ScopeFailure` with the `KeyNotFound` |

   A restart there goes the same way: it is on offer to `tidyUp` now, and choosing it replaces the transfer. If
   `#left` is to stand, resume the exception, or handle it within `tidyUp`.

3. **A name that a process gives itself in a transaction stays after an abort.** *Without an error:* it had its old
   name again. If a program counts on that, set the old name in an `ensure:` block around the transaction.

4. **A `^` that an exception selector performs leaves a failing task scope.** *Without an error.* This concerns a program
   only if it writes `on:do:` with an object of its own that evaluates a block in `handles:`, and if that block, created
   outside `handles:`, has a `^` in it. Here `Deciding >> handles: anException` is `^ block value: anException`:

   ```smalltalk
   tryIt
       ^ [ TaskScope run: [ :scope | [ KeyNotFound signal ] ensure: [ Warning signal: 'w' ] ] ]
           on: (Deciding by: [ :e | (e isKindOf: Warning) ifTrue: [ ^ #left ]. false ])
           do: [ :e | e return: nil ]
   ```

   In 0.11.0 this ended with a `ScopeFailure`. Now `tryIt` answers `#left`, as it does with `on: Warning do: [ :e |
   ^ #left ]`. If the failure is to go on, let the block answer `false` without a `^`. The `^` in `handles:` itself is
   not meant: it gives the answer to the question, as before.

5. **A handler or a restart that was leaving a failing task scope, and that has been replaced, does not come back.**
   *Without an error.* This concerns a program only where the cleanup block of a failing body runs another one that
   raises an `Error` of its own or completes a handler, and a third one within that performs a `^` or signals to a
   handler that does:

   ```smalltalk
   tryIt
       ^ [ TaskScope run: [ :outer | [ KeyNotFound signal ] ensure: [
           [ TaskScope run: [ :inner | [ Warning signal: 'w' ] ensure: [
               [ 1 / 0 ] ensure: [ Notification signal: 'n' ] ] ] ]
                   on: Notification do: [ :n | ^ #late ] ] ] ]
                       on: Warning do: [ :w | w return: #left ]
   ```

   In 0.11.0 `tryIt` answered `#left`, although the inner scope had failed with the `ZeroDivide` by then. Now it ends
   with the `ScopeFailure` of the outer one, whose cause is the `KeyNotFound`, as it does with `n return: nil`. If
   `#left` is to stand, handle the `ZeroDivide` within the cleanup block that raises it.

6. **Tests whose children fail count differently.** *Without an error:* a failed assertion in a fork, or in a callback of a
   parallel collection, was an error of the test and is a failure; a skip there was an error, and the test is skipped. An
   assertion that failed in the body of a scope beside a child's real error was a failure and is an error. A script that
   counts failures and errors, or compares their messages, sees it. See "Changed".

7. **The texts of many messages are others.** *Without an error,* where a program or a script compares them. They no
   longer name architecture records and decisions, and several say something else: the errors of the compiler
   (``a temporary without `var` gets its value once``), of transactions (`it could not be undone, so nothing was done`,
   `is not available inside a transaction`), of `PackageManager`, of a kernel method in a project, and of the command
   line. Compare the class, the tag or the exit code, which are as before.

8. **Fewer lines of the output begin with `Unhandled`.** *Without an error,* where a script looks for that word. An error
   that somebody may still receive is reported as `A future ended with …`, `A Task ended with …`, `A child of a task scope
   ended with …`, `A call of a parallel operation's block ended with …` or `A request to an actor ended with …`. Look for
   ` ended with ` too, or for the program's exit status: the command's own evaluation still says `Unhandled`.

9. **`manytalk test --project` over a project without any test ends with 0.** *Without an error:* it ended with 1. A job
   that finds no test, since a folder is missing, say, passes now. Let it look for `0 tests: ` in the output, or give it
   a `--filter`: one that keeps no test still ends with 1.

10. **A `to:do:` or `to:by:do:` of a class of your own is not asked when its block stands in the code.** `monday to: sunday
    by: 2 do: [ :day | … ]` asks `monday` for `<=` and `+` instead (for `>=`, if the step is negative). In 0.11.0 `to:by:do:` was
    always sent, and `to:do:` where a block inside kept the loop's variable. *With an error,* a `MessageNotUnderstood`, if the
    class lacks these messages. *Without an error* if it has them, as every subclass of `Number` does: the loop goes by them.
    The same goes for a class with an `ifTrue:`, `and:` or `ifNil:` of its own, or one of their kin, within a loop. A step that
    is no number in the code still sends `to:by:do:`. To find out whether it concerns you, search your sources for methods of
    your own with one of these names (`>> to:do:`, `>> ifTrue:` and so on). Give the method another name, or put the block
    into a variable ([Messages that the compiler carries out](docs/use/language.md#messages-that-the-compiler-carries-out)).

11. **A `var` that is declared in the block of a loop is a new one in each round.** *Without an error:*

    ```smalltalk
    1 to: 3 do: [ :i | | var t | t := i. all add: [ t ] ]
    ```

    kept three blocks that all answered 3, and now they answer 1, 2 and 3, as with `do:`. This concerns a program only if a
    block outlives its round and reads or sets such a variable, in `to:do:`, `whileTrue:` and its kin, `repeat`, or in the block of
    an `ifTrue:` and the like within one. If the rounds are to share the variable, declare it before the loop.

    To find such loops, run `manytalk lint --project <dir> --loop-variables`. It lists each `var` that is declared inside a
    loop, that a block there captures and that all rounds shared. Look at what becomes of that block: if it is kept for later,
    in a collection or a variable, say, the program answers otherwise. Most are used up within their round, and nothing changes.
    It goes through methods, not through the expressions that class-side variables begin with: look at loops in those yourself.

    In an image of 0.11 that you don't build again, two compilers are at work. Its methods stay as they were built, and a method
    that you save there is compiled by the image's own compiler, so its rounds share the variable as before. What you evaluate
    (`run --eval`, a workspace, `Compiler evaluate:`) is compiled by the new `manytalk`, and each round has its own. Build the
    image again, and all of it follows the new rule.

12. **`manytalk run` and `serve` use all cores and compiled code.** *Without an error.* Both ran on one core and interpreted
   unless you gave `--parallel`. Now processes run at the same time, and what depends on their order may be different in every
   run: which future is ready first, which of two messages an actor gets first, which line stands first in the Transcript. A
   program that counts on such an order without saying so, by looking whether a future is ready instead of waiting for it, for
   instance, went well every time and may fail now. `value`, `parallelCollect:`, scopes, transactions and the order of one
   sender's messages are as before. To find such a place, run it with `--reference`, which repeats the old order, and with
   `--seed 2`, `--seed 3` for others. A script that needs the old behaviour adds `--reference`. One that gives `--seed N`
   needs no change: a seed without `--parallel` or `--workers` still means one core and an order that repeats. A script that
   reads the report of a deadlock finds `(parallel)` at its end instead of `(seed 1)`. Several processes on one machine, nodes
   for instance, each take all cores now: divide them with `--workers N`. `manytalk test` and `manytalk mcp` are as before.

13. **An endless loop in a script's `manytalk run` no longer ends by itself.** *Without an error.* `run` ended every evaluation
   after 200 million steps, with `step budget exhausted` and exit status 1. It has no such limit any more. Give a script that
   may meet an endless loop a time limit of its own, or `--reference`, which keeps the old limit.

14. **The result of `manytalk run` begins a line of its own.** *Without an error.* `Transcript show: 'abc'. 7` prints `abc` and `7`
   on two lines, with `--reference` too, where it printed `abc7`. A script that splits such a line at its end reads the last
   line instead. A program that means the text to stand alone writes `cr` after it, as before, and prints the same.

15. **`isNested` treats an exception selector as a signal does.** *Without an error.* This concerns a program only if it
    writes `on:do:` with an object of its own, whose `handles:` does one of these things while `isNested` asks it:
    - *It fails.* A handler around the `isNested`, and that of the `on:do:` itself, took the error; now a handler that
      encloses the `on:do:` gets it, or the process fails with it. Handle the error in `handles:`: `^ [ self decideOn:
      anException ] on: Error do: [ :e | e return: false ]`.
    - *It answers something else than `true` or `false`.* `isNested` signalled `Non-boolean receiver of a conditional
      message`, and an `on: Error do:` around it took that. Now such an answer means `false`, and nothing is signalled.
    - *It evaluates a block with a `^` that leaves the cleanup block of a failing task scope.* The cleanup block ended,
      and the scope failed; now the `^` is performed, as one of the handler.
    - *It performs an effect while the rule of a write-once binding asks.* `TransactionEffectError` refused it; now it is
      performed, as where a signal of the rule asks.

    See "Fixed".

16. **A child that a handler around a read creates is part of the evaluation of the read's rule.** *With an error.* This
    concerns a program only where the rule of a write-once binding, a `once` class variable for example, signals an
    exception, and the handler around the read starts children in a task scope or a parallel collection that read the same
    binding. Each evaluated the rule itself; now they get `RecursiveInitialization`, as the handler's own read does. Read the
    binding after the `on:do:`. Futures, Tasks and actors evaluate the rule themselves, as before, and so does a child in a
    task scope that was opened before the read.

17. **Children that you start while a shared region is selected make their objects in that region** (§4.21.2). *With an error,* where such a
    child puts something of its own, or an ordinary block, into an object that it has made.

    ```smalltalk
    shared allocateDuring: [ items parallelCollect: [ :each | Part from: each ] ]
    ```

    The parts belonged to your process, and every other process that read one got an `OwnershipError`. Now they lie in the region like the
    collection around them, as with `collect:`, and every process can use them. So what such a child makes is everybody's from the start,
    and it can hold only what may be everybody's:

    ```smalltalk
    shared allocateDuring: [ TaskScope run: [ :scope |
        scope fork: [ | jobs | jobs := OrderedCollection new. jobs add: [ 3 + 4 ]. jobs first value ] ] ]
    "BoundaryViolation: the collection lies in the region, and an ordinary block can't be stored there"
    ```

    The same happens with an object that the child owns, and in an Array written as `{ part }`. For such work the child needs a place of its
    own. Start it outside `allocateDuring:`; or give it one, with `fork: [ … ] under: AllocationRequest private` or an
    `OwnedRegion create allocateDuring: [ … ]` inside, and let it select the region for what is to be shared. Of a child with private
    allocation the collection takes no Array: that is a `CollectionFailure` with a `BoundaryViolation` for each such element.

18. **A unit of which a part is lent can't be sent to an actor** (since 0.11.1). *With an error.* This concerns a program only where a child
    of a task scope borrows a part of a region whose `TransferUnit` is defined already, and the owner sends the unit while the
    child runs. The send was accepted; now it signals `BorrowConflict`, as `TransferUnit define:` does while something is
    lent, and the unit stays with its sender. Send it once the child has settled, after `scope join` for example.

19. **`RuntimeDiagnostics collections` has one element more, before the pauses.** *Without an error,* where a program reads the
    five counts of pauses by their place: they are the thirteenth to the seventeenth now, no longer the twelfth to the
    sixteenth. The twelfth counts the collections that gave objects new variables.

20. **A class variable whose name a class variable below has is refused.** *With an error,* when the class is saved in a
    running image: in the browser, with `define_class`, or with a `ClassUpdate`. Say `Savings` is below `Account` and has
    `#classVars : [ 'Limit' ]`:

    ```smalltalk
    Class {
    	#name : #Account,
    	#superclass : #IdentityObject,
    	#classVars : [ 'Limit' ],
    	#category : 'Bank'
    }
    ```

    0.11.0 took this header for `Account`, and each class had its own `Limit`. But `manytalk build` never took the files: *class
    variable Limit of Savings is already defined in Account*. Give one of the two another name. If both mean the same, take `Limit`
    out of `Savings` in the files and build. If you have saved such a header with 0.11.0, change the files before you build.

    The build now also refuses, *with an error,* a class variable and an entry of `#classInstVars` of one name in a class and one below
    it, where one of them is `local`, `dynamic` or `once`. Such classes read one variable for the other, or the facility instead of
    its value. Give one another name. With the class variable above, both may be of these three.

21. **A method means a new class variable at once, and no longer the global of its name.** *Without an error.* Say `Tariff` is a
    global with 7 in it, and `Account` has the method `fee ^ Tariff * 2`. Now `Account` gets a class variable of this name in a
    running image:

    ```smalltalk
    Class {
    	#name : #Account,
    	#superclass : #IdentityObject,
    	#classVars : [ 'var Tariff' ],
    	#category : 'Bank'
    }
    ```

    In 0.11.0 `fee` went on answering 14 until somebody saved the method, or built the image from the files. Now it reads the class
    variable, which is `nil`, and the answer to the save names the method. If the method shall go on with the global, give the class
    variable another name. Otherwise give it its value in the header, `'local Tariff := [ 7 ]'` or `'once Tariff := [ 7 ]'`, or set the
    `var` right after the save, with `Account classVarNamed: 'Tariff' put: 7`.

22. **A few mistakes signal another error, or signal at all.** *With an error,* but for the last two rows:

    | | in 0.11.0 | now |
    |---|---|---|
    | `'pen' , 3`, `#(1 2) , 3`, `'pen' < 3` | `MessageNotUnderstood` | `InvalidArgument` |
    | `Base64 encode: 'hi'`, `Hex encode: 'hi'` | `MessageNotUnderstood`, and no error for an empty string | `InvalidArgument` |
    | `WriteStream on: ByteArray new` | a stream that failed at its first `nextPut:` | `InvalidArgument` |
    | `Json parse: '123456' maxDigits: 5` | `Infinity` | an `Error` |
    | `Json render: Float nan` | `NaN`, which is no JSON | `null` |
    | `(Character value: 16rD800) asString`, or in any other text, up to `16rDFFF` | an `Error` | `'�'`, the replacement character |

    An object that forwards what it doesn't understand, by a `doesNotUnderstand:` of its own, is taken in the first row as before.
    A program that handles `MessageNotUnderstood` there names `InvalidArgument` or `Error`. One that counts on the infinity
    sends `Json parse: aText maxDigits: 5 unread: Float infinity`. One that has to tell those characters apart keeps their
    `codePoint`, for two such texts are equal now. `3 + nil` signals `MessageNotUnderstood` as before. Its
    text is another, and so are those of `Json parse:` and of `CannotReturn`.

23. **Two `Set`s with the same elements are equal, and so are two `Bag`s and two `Stack`s.** *Without an error.* In 0.11.0 each
    equalled only itself. Now they are compared by what they hold, as lists and dictionaries are, and as in Pharo:

    ```smalltalk
    | red blue captains |
    red := Set with: 'Ann'.
    blue := Set with: 'Ann'.
    captains := Dictionary new.
    captains at: red put: 'Ann'; at: blue put: 'Eve'.
    { red = blue. captains size. captains at: red }
    ```

    | | in 0.11.0 | now |
    |---|---|---|
    | the example | `#(false 2 'Ann')` | `#(true 1 'Eve')` |
    | `{ red. blue } asSet size`, `{ red. blue } indexOf: blue` | 2, 2 | 1, 1 |
    | `red add: 'Bob'. captains at: red` | `'Ann'` | `KeyNotFound`: a key that has changed is lost |

    If you mean this one set and no other, compare with `==`, and keep it in an `IdentitySet` or an `IdentityDictionary`. For an object that is found
    by what it is, whatever it holds, take a class of your own with the set in a variable. A class below `Set`, `Bag` or `Stack` that
    has its own `=` and `hash` goes on with them. If a home of TESSERA already has two such sets as keys, both stay, and one of
    them is found.

    *With an error,* in two rare cases, since a comparison reads what both sets hold. A list has a set in it that has been moved to
    another process: `indexOf:`, `includes:` and `remove:ifAbsent:` with another set signal `OwnershipError` when they come to it, where they went
    past it before. And a set that holds itself: `s includes: s` ends in `ResourceExhausted`, as it does for a list, and answered `true` before.
    Take an `IdentitySet`, or `anySatisfy: [ :each | each == s ]`, in both.

24. **Letters are the letters of every script, no longer A to Z alone.** *Without an error.* This concerns `isLetter`, `isUppercase`,
    `isLowercase`, `isAlphaNumeric`, `asUppercase`, `asLowercase`, `capitalized`, `sameAs:`, `match:` and
    `includesSubstring:caseSensitive:`:

    ```smalltalk
    { 'café' asUppercase. 'café' allSatisfy: [ :each | each isLetter ]. 'straße' asUppercase size }
    ```

    In 0.11.0 this answered `#('CAFé' false 6)`, and now it answers `#('CAFÉ' true 7)`.

    - Where only A to Z are allowed, for a file's name or in a protocol, ask `each codePoint < 128 and: [ each isLetter ]`. `SystemData`
      refuses other letters as before, and the web server compares the names of headers and hosts by A to Z.
    - If a program has stored keys that `asLowercase` made, in a file or in a home of TESSERA, those with other letters are no longer
      found: make them anew. Keys of A to Z stay as they are.
    - A text may have another `size` afterwards: `'ß'` becomes `'SS'`. `'Straße' sameAs: 'STRASSE'` is true now.

25. **A unit is handed over only if everything in it that you still hold may go along.** *With an error.* This concerns a
    program only if it sends a unit to an actor, or answers a request with one, and keeps an object of the region that refers to
    something outside it:

    ```smalltalk
    names := OrderedCollection new.
    region allocateDuring: [ report := Report new. source := ReadStream on: names. report readFrom: source ].
    printer send: #print: with: (TransferArgument root: report unit: (TransferUnit define: region))
    ```

    The stream lies in the region and refers to `names`, which stays here. In 0.11.0 the send was accepted, since `report`
    doesn't lead to the stream. Now it signals `BoundaryViolation`, whose text names the class, as long as `source` holds the
    stream. Assign `nil` to the variable before the send, or make the helper outside `allocateDuring:`. What you no longer
    hold is no obstacle. Nothing changes for a future, a task or a callback that ends with its unit.

    The same holds for an actor that passes a unit on, and then for everybody who had the unit before. If you keep a
    reference to an object of a unit that you have sent, and the actor puts something of its own into that object, takes it out
    of the unit's root and passes the unit on, its send is refused until you let go. The text says that somebody else
    holds the object. It counts as well if you have kept a weak reference to an object of your own that leads there, and have
    taken that object out of it since. And it counts while a transaction of yours has overwritten your reference, for it may
    fail and bring the reference back. 0.11.0 accepted all of these. You could not read or change such an object in
    0.11.0 either: each access signals `OwnershipError`.

    If a helper like the stream is left behind in the region, the runtime goes through everything that the sender owns. Each such
    message takes longer, the more that is.

26. **A weak reference to an object that is left behind is `nil` after the transfer.** *Without an error.* Nobody held the
    object, so a collection could have cleared the reference at any time. Now a transfer can do it too. If everything that lies
    in the region may go along, all of it goes, and nothing is cleared. Otherwise what nobody holds is left behind. Then a
    reference to it is `nil`, and so is one in the region to an object of the sender's that nobody holds.

27. **A footprint over an object that is left behind ends with the transfer.** *Without an error.* The descriptor of a range over
    such an object answers `false` to `isValid` and `nil` to `target` then, as if its object had been collected. The `parts` of
    a registered subregion no longer contain the object, and the subregion stays valid. This concerns the region that is
    handed over, and another region of yours with a registered object that refers to what was left behind, if you
    hold neither.

28. **A context shows nothing any more once its method or block has returned, and changes nothing** (§28.1). *With an error.* This concerns a
    program only if it keeps `thisContext`, or `signalerContext` of an exception, beyond that, or stores through one:

    | | in 0.11.0 | now |
    |---|---|---|
    | `receiver`, `tempAt:`, `sender`, `home` of one that has ended | the old values, `sender` mostly `nil` | `InvalidContextOperation` |
    | the same of another process's | an answer, but for `tempAt:` | `OwnershipError` |
    | `tempAt:put:` | stored into a `var` | `InvalidContextOperation` |
    | `home` in the body of a future, a task, a fork or a safe callable | `nil` | a `HomeDescriptor`, which tells the method |
    | `thisContext` in `[ … ] value`, and `thisContext sender` in what such a block calls | the method around the block | the block |
    | `copy` of a context | `OwnershipError` | `InvalidContextOperation` |
    | `thisContext sender` in the method that an actor's message calls | the runtime's `ActorMessage` | `nil` |

    And one that is kept no longer keeps the objects of its variables in memory. `basicAt: 2` of a block, which answered a context, signals `OwnershipError`.
    What asks for contexts takes longer for it, a `thisContext sender` by 20 to 30 % and an error that is signalled and handled by 5 %; an activation that makes a block
    takes 7 to 10 % less.

    Read what you need while it runs, in the handler for example, and keep that. `isLive` tells whether it still does. `selector`, `method`,
    `printString` and the new `process` are answered as before, also afterwards and for everybody.

    `[ … ] value` and `[ :x | … ] value: 3`, written just so, are a call now, and no longer a part of the method. Where one stands in a loop that runs very often,
    use a temporary in its place: `| x | x := 3.` Compiled, such a round takes about 17 times the instructions of one with a temporary, and 30 to 50 times where the block uses a
    variable of the loop.

    *With an error in the build:* a program whose own package adds a method to `Context` or `BlockClosure` that these classes have now, such as
    `BlockClosure >> home`, `variableNames` and `variableNamed:` or `Context >> isLive`, `process`, `variableNames`, `variableNamed:`, `sourceText` and `sourceRange`.
    Remove yours, or rename it.

29. **`SharedQueue new: n` is for any number of processes on each side, and who waits at a queue sleeps.** *Without an error.*

    - In 0.11.0 `new:` was for one process that puts and one that takes, and with several an element could get lost. Nothing is lost
      now, and an element costs two to four times as much. Where there is one process on each side, `SharedQueue new: n
      producers: #one consumers: #one` is as fast as before.
    - The queue that `new:` answers is an `AtomicSharedQueue`, a subclass, and its `reference` has one place more. A program
      notices that only if it asks for the class or the `size` of the `reference`.
    - `next` of an empty queue and `nextPut:` of a full one no longer keep a worker busy. In `RuntimeDiagnostics` the process is
      `#waiting`, for a `#change`, and no longer `#running`.
    - A program in which everybody waits for ever, one of them at a queue, ran on without an end. It now ends with a deadlock
      report, as one that waits for a future does.

30. **`BorrowRequest` refuses at once what it can't use.** *With an error,* and it was one before, but later: a `delegation:` other
    than `#none`, `#readOnly` and `#partition` is `InvalidArgument` where the request is made, and `nil` or another object in place
    of a footprint is `InvalidFootprint` there. In 0.11.0 the operation that used the request failed so, often in a child. Move a
    handler to where the request is made.

31. **Rebuild your images, from the `corpus/` that comes with this version.** *With an error:* the image format is 5 and the
    runtime layout 18. Every command refuses an image of 0.11 and names the remedy, `manytalk build`, and 0.11 refuses an
    image of this version. Most Floats are no objects any more, and no program can tell.

32. **Two Floats don't ask a method `+` that you have saved in `Float`.** *Without an error.* This concerns only experiments in a running
    image, since no project changes a class of the kernel. Two integers of the usual size never asked `Integer >> +`; now that holds for two
    Floats, and for an integer and a Float, with `+`, `-`, `*`, `/`, `<`, `<=`, `>`, `>=`, `=` and `~=`. `1.5 perform: #+ with: 2.5` asks your method.

33. **`rounded` of a `Float` looks at the exact part behind the point, and two signs are corrected.** *Without an error.*

    | | in 0.11.0 | now |
    |---|---|---|
    | `0.49999999999999994 rounded` | 1 | 0 |
    | `4503599627370497.0 rounded`, an odd integer between 2 ** 52 and 2 ** 53 | 4503599627370498 | 4503599627370497 |
    | `-0.0 abs` | `-0.0` | `0.0` |
    | `Float nan sign` | 1 | 0 |

    `roundTo:` follows `rounded`. Every other number is rounded as before.

34. **A unit goes to an actor in a `TransferArgument`, no longer in a `TransferResult`.** *With an error.* A `send:` or `request:` with a
    `TransferResult` signals `BoundaryViolation`, whose text names what to write instead, and the unit stays yours. The
    specification has always had it so (§7.5, §15.11); 0.11 took the one for the other. Where you wrote

    ```smalltalk
    printer send: #print: with: (TransferResult root: report unit: unit).
    printer send: #print: with: (TransferResult build: [ Report from: data ])
    ```

    write

    ```smalltalk
    printer send: #print: with: (TransferArgument root: report unit: unit).

    region := OwnedRegion create.
    report := region allocateDuring: [ Report from: data ].
    printer send: #print: with: (TransferArgument root: report unit: (TransferUnit define: region))
    ```

    There is no `build:` for a message: what it did are the three lines. The actor's method asks the argument for `root` and `unit`
    as before, and for `region`, if it wants to go on building there. Four things are different:

    - An argument goes once. Who passes the unit on makes a new one: `TransferArgument root: argument root unit: argument unit`.
    - The sender's `argument root` and `argument unit` signal `OwnershipError` after the send. Keep the root in a variable if you want to
      show that it is out of reach. `argument state` is `#accepted` then.
    - `unit unseal` and `TransferResult root:unit:` by somebody who no longer owns the unit are always `OwnershipError`. It was
      `TransferStateError` if the new owner had dissolved the unit.
    - It may lie in a read-only Array or a value that you send, and other arguments may refer into the unit.

    A future, a task and a callback of `parallelCollectTransfer:` answer a `TransferResult` as before.

35. **A method that your package adds to a class of another package has to name your package in its category.** *With an error,* from
    `build`, `run`, `test`, `lint` and the servers, which names every such method at once. `src/Shop-Core/Object.extension.st` built with
    `{ #category : #accessing }` and with `#'*Kernel-Objects-shop'`, and in the image both passed for the kernel's own. Write
    `#'*Shop-Core-accessing'`, as the message says. In a class's own file a star that names another package, or none, is refused too.
    [One line changes a whole folder](docs/use/language/packages.md#methods-for-a-class-of-another-package).
    *In the browser and for Claude,* a method under a star that names no package is refused, `*shop-core` for a package Shop-Core, whether it is
    saved by itself or comes with its class. So are a new package whose name would take methods from another one, Shop-Core while Shop has
    some in `*Shop-Core-accessing`, and the removal of a package that has methods on other packages' classes. Each refusal names the methods
    and what to save first. A program may define such a package: the answer names the methods, and they move to the new package's folder
    with the first save into it. And so is a class or a package whose name differs from another one's in capitals alone, ORDER beside Order, for on a Mac
    and on Windows the two would have one file.

36. **`serve` and `mcp` start only where each package's folder has the package's name.** *With an error,* which says which folder to rename to
    what, capitals included: `src/Laden/package.st` names the package Shop. What the tools save goes into `src/Shop`, and no build read that.
    `build`, `run`, `test` and `lint` take such a folder as before, and so do `serve` and `mcp` where another process writes the project.
    *In the browser and for Claude,* a new package has a name that its folder can have: the letters A to Z, digits, `-` and `_`. Others were
    never written, and the warning named a wrong reason. A project that has a package `Läden` starts as before.

37. **An ordinary block is no receiver of an actor.** *With a report, and without an error for who has created the actor.* A class that is given
    to `Actor spawn:` or `spawn:with:` may make the receiver itself, in `newActorBehaviour:`. If that answered an ordinary block, a context
    or an exception, the actor ran its messages on it, though it belongs to the turn that has made it (§15.12.3). Now the start fails with
    `BoundaryViolation`, which your reporter or the Transcript tells, and the actor ends. So it does for the other objects that stay
    with one process: an `ActorControl`, an `OwnedRegion`, a `Task`, a `TaskScope`, a `TransferArgument` and a `TransferResult`. Answer an
    object that the method has made, or a safe callable, `[ :order | … ] asSafeCallable`, and keep such a thing in a variable of it.
    The report of a failed start names `#initialization`; it was `#newActorBehaviour:`.
    *With an error:* `Actor spawn: [ … ]` with an ordinary block signals `BoundaryViolation`; it was `InvalidArgument`. Convert the block,
    `Actor spawn: [ … ] asSafeCallable`.

38. **A future, a block, a region and everything else that stands for something the runtime does is no longer copied, and not made with
    `basicNew`** (§28.2). *With an error,* `ProtectedObjectError`, before anything has happened:

    | | in 0.11.0 | now |
    |---|---|---|
    | `aBlock copy`, `anOwnedRegion copy`, `Processor copy`, and `shallowCopy` of them | a second object | `ProtectedObjectError` |
    | `aFuture copy`, and that of a process, a lease, a class, a shared region, … | `OwnershipError`, or "This message is not appropriate for this object" | `ProtectedObjectError` |
    | `deepCopy`, sent to one of them | the object itself, and of an `OwnedRegion` a second one | `ProtectedObjectError` |
    | `Future basicNew`, and that of every such class and of a class below one | an object that is no future | `ProtectedObjectError` |
    | `SmallInteger basicNew`, `Float basicNew`, `Character basicNew`, and `fromFields: #()` of them | something that never becomes a number or a character | `ProtectedObjectError` |
    | `instVarAt:put:`, `instVarNamed:put:` and `basicAt:put:` into one of them | `OwnershipError`, `ImmutableError`, or done, for an `OwnedRegion` | `ProtectedObjectError` |

    Hand on the object itself: a second one would be good for nothing. Where a method copies whatever it is given, say
    `thing basicIsProtected ifTrue: [ thing ] ifFalse: [ thing copy ]`. A `deepCopy` of something that holds such an object keeps it, as before.
    An `on: OwnershipError do:` around such a copy no longer takes the error; name `ProtectedObjectError`.

39. **A copy of a read-only Array can be written** (§28.2). `(list asArray asReadOnlyCopy) copy` was the same Array, and the first `at:put:` signalled
    `ImmutableError`. Now it is a new Array of yours, as `copy` of every other object is, and so is that of other read-only objects, an `Outcome` for
    example. *With an error,* `BoundaryViolation`, where a program hands such a copy to another process: hand over the read-only Array itself, or
    `aCopy asReadOnlyCopy`. *Without an error* where one compares them with `==`. A literal Array and every other value is its own copy as before.

40. **A rule in the declaration of a class-side variable reads the other variables by their values,** as a method does (§4.9.3, §4.9.4). This concerns only
    rules that name a variable declared with `once`, `local` or `dynamic`, their own among them.

    | in the declaration | in 0.11.0 | now |
    |---|---|---|
    | `'once Verbose := [ Level = 3 ]'` | `false`, whatever `Level` was: it was compared with the object that holds the value | whether `Level` is 3 |
    | `'once Verbose := [ Level value = 3 ]'`, the way around it | whether `Level` is 3 | `MessageNotUnderstood`: take the `value` out |
    | `'once Next := [ Level + 1 ]'` | `MessageNotUnderstood` | 4 |
    | `'once Limit := [ Limit := 10. 20 ]'` | `ImmutableError` | 10 |
    | `'once Own := [ Own ]'` | the object that holds the value | `RecursiveInitialization` |

`manytalk build` refuses an application that adds `keepSettled` or `nextSettled` to `TaskScope`, since the kernel has
them now: rename yours.

### Performance

- **A `ByteArray` is made in one allocation where its bytes are known.** `ByteArray new:`, `withAll:` and with it `asByteArray` of a collection
  filled a `ByteBuffer` and copied it: `ByteArray new: 1300` takes half the memory. The writer behind `Json render:`, `Base64 encode:`, `Hex`
  and every answer of the web server copies once instead of twice, and many bytes at a time: a JSON text of 1,000 characters takes half the
  time. Two ByteArrays of 1,300 bytes are joined with `,` in about 5 µs instead of 260.
- **An element of an Array takes one send instead of two** (D276): `Permute`, `Queens` and `Sieve` run 0.93 to 0.94 of the instructions compiled, 0.72 to 0.75 interpreted.
- **A send that meets objects of several classes remembers four of them** (D276): compiled, `Richards` runs 0.61 and `List` 0.68 of the instructions.
- **Two Floats are added without an object and without a send** (D276), and so are their other operations and those with an integer beside
  a Float. A Float from about 1.5e-39 to 6.8e38 lies in the reference itself now. Compiled, `Mandelbrot` runs 0.05, `NBody` 0.21 and `CD` 0.30 of the
  instructions, interpreted 0.40, 0.63 and 0.73.
- **A Float's hash comes from its 64 bits,** with the same result. It went through two big integers, and every Float that a program computed
  was hashed when it was made.
- **`to:by:do:` with a literal step is a loop in the method**, as `to:do:` is: `n to: 1 by: -1 do: [ :i | … ]`. `Permute` took 0.80 of
  the time. With another step it is a send as before (ADR-004's amendment). For a class with a `to:by:do:` of its own see "What to
  change in a program of 0.11".

### Added

- **A context tells its variables by name** (§28.1): `thisContext variableNames`, `variableNamed: #total`, `isLive` and `process`. And `aBlock home` is the
  run of the method in which the block stands, or a `HomeDescriptor` for a block of another process. Where several blocks of `ifTrue:` and the like have a
  variable of the same name, `variableNamed:` answers the one that is meant at the place where the method is.
- **The stack of a failed evaluation shows the source.** Below each frame in the workspace stands the line it is in, with the expression underlined that it was
  evaluating, and Claude reads the same in the answer of `evaluate`: `in Order >> total, line 3: sum := sum + «each price»`. Over the protocol it is `source` of a frame.
  Where the methods are so long that the look would take more than about a tenth of a second, the frame says that it has no line.
- **The inspector shows what a block uses, by name:** the variables of the scopes around it, as they were when the evaluation answered the block, its receiver and its method.
  Of a block that lies in another object it shows the names alone, since only the process that has made a block may read its variables (§6.8.11). In a program
  `aBlock variableNames` and `aBlock variableNamed: #total` answer it, to that process.
- **A context tells where it is in the source** (§28.1): `sourceText` is the expression it evaluates, as it is written, and `sourceRange` the place of its
  characters in the method's `sourceCode`. For a handler's log: `error signalerContext sourceText`. `nil` where the source isn't the code's.
  Once the method or block has returned, it is the whole of it.
- **Accesses to the objects of a `SharedRegion` can wait for a loan** (§4.14.5; ADR-019's amendment). `SharedRegion awaitAccessDuring: [ counter
  increment ]`: inside the block each read and each write of a variable that a loan suspends waits for its return, in whatever method, where it
  signals `AccessSuspended` otherwise. Accesses to one variable go on in the order in which they began to wait. In a transaction the attempt begins
  again once the loan is back. An allocation into a region that is lent as a whole waits there too, with `new`, in a constructor and for a copy.
  The description of an error doesn't wait: what is lent as it leaves its process is marked in it as unreadable (F-34.3-914).
  [An example](docs/use/library/transactions.md#what-can-be-shared).
- **An actor can start with a unit, and its creator learns how the start went** (§15.12; ADR-017's amendment).
  `Actor createFrom: aTransferArgument` makes the root of the unit the actor itself, without a copy. `Actor createWith: aSafeCallable
  arguments: anArray` builds it in the actor's first turn. Both answer an `ActorCreation` with `reference`, `control` and
  `initialization`, a future that completes, fails or is cancelled with the start. `ActorControl >> terminate` is `close` under the
  specification's name. [How to start an actor](docs/use/library/actors.md#start-an-actor-with-what-you-have-built).
- **`Actor spawn:` takes a safe callable too,** `Actor spawn: [ OrderedCollection new ] asSafeCallable`, and is the short form of `Actor
  createWith:arguments:`. It answers the control alone. What it refuses, it refuses before there is an actor, and the text says what to
  take instead ([what it lacks](docs/use/library/actors.md#start-an-actor-with-what-you-have-built)).
- **`TransferArgument` hands a unit to an actor in a message** (§15.11; ADR-017's amendment). Its `state` tells whoever holds it whether a
  message has been accepted with it. Whatever refuses a message, the argument can be sent again. Several units can go in one
  message, or start one actor, and refer to each other
  ([an example](docs/use/library/actors.md#hand-over-what-you-have-built)). See "What to change in a program of 0.11", number 34.
- **Who receives a unit gets its region** (§4.17.5; ADR-011's amendment). Until now the claimant of a result could use the objects, but
  neither dissolve the unit nor allocate in its region nor hand it on. Now `receiver region` answers the region of what has been claimed,
  `results regionAt: i` that of a position in the answer of `parallelCollectTransfer:`, and `OwnedRegion containing: anObject` that of
  any object in a region of yours. `region unit` is the unit that seals it, or `nil`: `receiver region unit unseal`. Everybody
  but the owner gets `OwnershipError`, a previous owner too. All four answer while something in the region is lent, and in a
  transaction ([an example](docs/understand/ownership.md)).
- **A `SharedCache` with a limit:** `SharedCache new: 64 keeping: 1000` keeps about 1000 results, and a new one drops the oldest of its part. What
  goes is what was filled first, not what was used least. `limit` answers 1000, and `nil` for a cache of `new:`, which keeps everything as
  before. [When to take it](docs/use/library/shared-collections.md#sharedcache-what-can-be-computed-again).
- **A limit on what a transaction allocates,** beside the one on its steps (ADR-019 B.12). `Transaction allocationLimit: 64 *
  1024 * 1024 during: [ … ]` ends the transaction when the block's process allocates more: a primitive is one step however
  much it allocates, so a limit on steps does not bound that. One request that is larger than what is left, `Array new:
  1000000000` or the product of two long Integers, is refused before it is served, where the process ended for want
  of memory. The end is that of a step limit: no handler, `ensure:` or `ifCurtailed:` inside, everything rolled back, and a
  `TransactionFailure` outside that answers `true` to `isAllocationLimit`. The two limits nest, and `allocationLimit:key:during:`
  shares `uncounted:key:` with `stepLimit:key:during:`. A transaction may be up to 1 MiB past the limit when it ends, and a block that
  has passed it never answers. The process's stack counts by its greatest height, but for the first MiB, so an endless recursion ends
  there too; a transaction's log of writes does not count. One exception: a recursion through activations with tens of thousands of variables
  each can pass the limit between two looks, and may still answer. Nothing has such a limit unless a program sets it.
- **A project says what it runs** (D273; ADR-035's amendment). With `#run : 'Account demo'` in its `project.st`, `manytalk run
  --project ../bank` needs no `--eval`. The image that `build` makes of it runs it too, `manytalk run
  bank/build/Bank.mtimage`, in the image format as it was. An expression that cannot run is said with its line and column by
  `build`, `lint` and `run`, and the other commands warn. `verify --project` compares it, and `inspect` shows it. Without the
  line, and without `--eval`, `run` shows the file with the line in it. `manytalk new` writes `#run : '3 + 4'`. 0.11
  passes over the line without a word, and its `run` needs `--eval`. [What a project runs](docs/use/cli.md#what-a-project-runs).
- **A key of `project.st` that no project has gets a warning,** with the key that was probably meant. So does one of your own,
  `#version` or `#license` for instance, at every command that builds or lints the project: put it into the comment instead.
- **A class gets another instance variable, and its objects get it too** (§28.3; ADR-021's amendment of 2027-01-01). In one
  event every instance of the class and of its subclasses has the variable, which holds nil, wherever the instance lies and
  whoever owns it: lent, in a sealed unit, in an actor, in a shared region. Identity and hash stay, and no method of an
  instance runs. Methods, comment, category and class variables may change in the same event. Transactions that are
  open at that moment begin again. With it the first of the known deviations of 0.11 is gone: all eight requirements that the
  specification has for this (F-34.3-248, F-34.3-591 to F-34.3-596, E-33.6-59) are met and tested.

  ```smalltalk
  Behavior primReshape: {
      #layoutEpoch -> RuntimeDiagnostics layoutEpoch.
      #classes -> { { Crate. #(#label #weight) } } }
  ```

  Variables go, move and get other names in the same way, and the classes below follow with the variables that they have of
  their own. Where one goes and another comes, `#renamed -> { { Crate. #label. #name } }` says that they are the same, and `#renamed -> #()`
  that they are not. Refused before they begin are changes of value classes, exception classes with an escape schema, subclasses of `RemoteObject` and the
  classes of the packages `Kernel-…`, `System` and `SUnit`. So is the removal of a variable that methods still use, unless the change brings these anew.
- **A new instance variable reaches the objects that exist** (§28.3; D274; ADR-021's amendments of 2027-01-01). Write it
  into the class's header and press Save: the browser says "Saved Account: 12,408 objects have the new
  variable currency", and each of them holds `nil` in it. What the objects had stays, no method of theirs runs, and the class stays
  the one that it was. Until now such a header was refused, and a new version of the class left the objects as they were.
  - Claude does the same with `define_class`, which takes the `methods` that use the variable along, and a program with
    `PackageManager apply: (ClassUpdate className:definition:comment:methods:)`. Header and methods take effect together or not
    at all. Several classes change in one event with `Behavior primReshape:`. In an evaluation of Claude's neither takes a value from an object.
  - An object gets the variable wherever it is, also if it is lent, in a sealed unit, in an actor or in a shared region.
    A transaction that is open at that moment begins again. Everything waits while the change is made, about as long as one
    garbage collection of the whole memory takes: with 30,000 classes and 50 million objects, 2.4 GB, a quarter to a third of a second on
    half of a Linux machine with 128 processors. The change needs room for a copy of these 2.4 GB meanwhile.
  - A method that used a class variable or a global of the same name means the variable from then on, and a warning names it.
  - **Variables go, change places and get other names too,** and the browser asks before something is lost. Each object keeps what it has in every
    variable that stays.
    - Leave a variable out: "412 objects have a value in `limit`. Remove it, and the values are gone." The browser asks this before it saves, and
      not where no object has a value. Methods that use the variable, those of classes below too, come along corrected: the browser
      shows them under the question, and `define_class` takes each in `methods`, with its `class` if it isn't the changed one. Otherwise the change is refused with their names.
    - What you agree to is what goes. If more objects have a value by the time of the save, the browser asks again with the new number, and if
      somebody else has saved one of the methods, it shows theirs beneath yours and replaces nothing. What you have written into the question is
      kept for the class until it is saved, also when you cancel.
    - Claude needs your yes for this, whoever wrote the class and made the objects: a dialog, or the browser's Approvals, says "54 objects
      have a value in `limit`, which would be gone." The number is ManyTalk's, counted at that moment, and your yes is good for that many. A grant to
      replace code without asking doesn't include it, and code that Claude evaluates can't do it: a `ClassUpdate` there is refused and names `define_class`. Before that Claude has to say with `removed`, `{ "limit": 54 }`, that it knows the number. Without it
      `define_class` is refused, and the refusal has the number, and the source and the base of each method to correct. A program isn't asked, unless
      it says what was agreed: `ClassUpdate …removed: { #limit -> 412 }`.
    - Write a new name in the place of an old one: "Is `limit` the new name of `ceiling`?" Yes keeps the values, and the new name comes
      into the source of every method that uses the variable. Nobody guesses. `define_class` and `classify_class` take `renamed`, `{ "ceiling": "limit" }` or
      `{}`, a program `ClassUpdate className:definition:comment:methods:renamed:`; without it the header is refused, and the sentence shows what to send. Nor
      does a variable take over the name of another one that the class still has, whose contents would be lost.
    - Afterwards the page and the answer's `report` say what has happened: what came, went, moved or is called something else, and to how many
      objects of each class.
    - A method in `methods` with a key that `define_class` doesn't know is refused. A `class` was passed over until now, and the method landed in the
      changed class.
  - **A file that leaves a variable out, or calls it something else, is asked about too,** when it was changed outside ManyTalk and you load it. **Load from
    disk…** asks the same two questions, one file after the other, before it loads anything. A file whose question you cancel is left out and stays
    listed. `adopt_changes` is refused with the numbers until Claude says with `renamed` what you want and with `removed` that it knows them, and the dialog
    that asks you for the files says what becomes of how many objects. If there are more by your yes, it asks again. Where no object has a value and no name is open, nothing is asked. The header brings along what the
    files have of the methods that use the variable; until now it was refused because of their old versions. Afterwards the page and the answer say
    what has happened to how many objects. If a new name has to come into a method whose file has other changes on disk, both files are taken in
    together or none is, and the refusal names the one that is missing. Two classes, one below the other, may get new names in one load, also
    where one method uses both.
  - Code that runs while its variable is removed gets a `FieldRemoved` error at the access, and nothing else happens to it.
  - An exception class that has an escape schema still needs a new version. The classes of the packages `Kernel-…`, `System` and `SUnit` get no variable, nor does a
    subclass of `RemoteObject`, whose sentence says what to do.
  - `classify_class` answers `layoutChanging`, about how many objects there are, and `changes`: what becomes of each variable, how many objects have
    a value in one that goes, and which methods it concerns. The journal keeps the methods and the other names with the
    change, so that `replay_entry` makes the whole of it again. `RuntimeDiagnostics collections` counts these collections as
    `byLayoutChange`.
  - **Version 0.11 stops reading a change journal at a line of such a change that has methods or other names with it**, and sets the rest of the
    journal aside: it recovers nothing that follows. The project's files stay as they are. Think of it before you go back to 0.11.
- **`manytalk lint --loop-variables`** lists the `var` temporaries that all rounds of a loop shared before this version. See "What
  to change in a program of 0.11", item 11.
- **`manytalk new <path>` makes the folder of a new project** (ADR-035 B.2). `manytalk new bank` makes `bank` with
  `project.st`, the package `Bank`, the package `Bank-Tests` for its tests and a `.gitignore` for `build/`, and prints
  the commands that open it and test it. No class is in it. It refuses a folder that has something in it and a name that
  no package can have or that is the kernel's (`Kernel-…`, `System`, `SUnit`), and leaves nothing behind when it fails. Step 10 of
  [Learn](docs/learn/10-your-own-application.md) and the guide for Claude Code use it.
- **The owner of a task scope waits for whichever child settles next** (§10.3, §10.5; F-34.3-871 to
  F-34.3-883; ADR-018's amendment). `scope nextSettled` answers the children one after the other in the
  order in which they settled: the same `ScopedResult` that the fork answered, each once, also of a child
  that failed or was cancelled. With no child left it answers nil.

  ```smalltalk
  TaskScope run: [ :scope | | result |
      scope keepSettled.
      scope fork: [ self searchQuickly ].
      scope fork: [ self searchThoroughly ].
      result := scope nextSettled value.
      scope cancel.
      scope join.
      result ]
  ```

  `keepSettled` stands before the first fork. From then on the scope keeps every settled child, with its
  result, until `nextSettled` has answered it or the scope has exited, whether or not the program holds the
  handle. Such a scope grows if its owner stops asking. Without `keepSettled` a scope keeps nothing, as
  before, and `nextSettled` is a `ScopeStateError`. The first child to settle may have failed: the class
  comment of `TaskScope` has the loop for a first success. The wait is a cancellation point and signals the
  offers of supervised children. In a transaction both are a `TransactionEffectError`.
- **An evaluation can wait at its error until somebody chooses how it goes on**, in the tools' protocol (the
  administrator's decisions D243 and D267; ADR-035's notes). `eval.evaluate` with `waitAtError` answers `waiting` at an
  error that leaves a choice, with the error, its stack and what there is to choose; `eval.choose` goes on with a
  restart, with a value, with the message sent once more, or gives up. Nothing is unwound before the choice. The value
  is the literal of a number or a String, or an object that the workspace holds; nothing that is typed in is evaluated.
  The wait ends by itself after 600 seconds: `Smalltalk at: #EvaluationWaitSeconds put: 1800` sets another limit, from
  1 to 86,400, and `EvaluationWaitSeconds` reads it. An error with nothing to choose ends the evaluation at once. An
  error that leaves a transaction has its work undone before the question comes (§18.2), and the program's own
  handlers inside are asked as always (§18.1). A reload shows the wait again. Without `waitAtError` nothing is
  different. The box "Wait at errors" and the MCP tools below ask for it: [the web tools'
  page](docs/understand/architecture/web-protocol.md#an-evaluation-that-waits-at-its-error) describes the operations. The change journal has a
  new kind of line, `choice`. **An older version stops reading a journal at the first such line** and recovers
  nothing that follows it, so think of the journal before you go back to 0.11 with a project in which such a choice
  was made.
- **The workspace has a box "Wait at errors"** (D243, D267). With it, an evaluation stands still at an error that leaves
  a choice, and below the error there is a button for each way on: the restarts that the program offers, a value typed in or
  the object that is open in the Inspector, the message sent again once you have written the missing method in the Browser,
  giving up.
  **Do it**, **Print it** and **Inspect it** all take part. The box is off by default, and without it nothing on the page or
  in its requests is different. [How to use it](docs/use/web-tools.md#when-an-evaluation-fails-wait-at-errors).
- **A coding agent keeps an evaluation at its error and chooses how it goes on** (D243, D267). The MCP tool `evaluate`
  takes `waitAtError`: at an error that leaves a choice the call answers `waiting` with the error, the stack and the
  choices, and no call stays open. The new tool `answer_evaluation` goes on with a restart, a value, the message once
  more, for instance after `save_method` of the missing method, or gives up; it answers as `evaluate` does, the next wait
  included. The toolset stays 2, and replies without `waitAtError` are as before, byte for byte. Meanwhile the workspace
  counts as busy and refuses what needs its evaluator with `evaluationWaiting`; that refusal and `image_info` name the
  choices, so an agent that lost the first reply can go on. The notice gate holds an answer as it holds an evaluation,
  but never giving up. A cancel that comes after its call was answered, or that is another call's, leaves the evaluation
  waiting. An agent's evaluation cannot set `EvaluationWaitSeconds`, which is the image's own (D143): a person does, in the
  browser. The plugin's workflow skill teaches when to ask for the wait and when not, with examples that
  `tools/plugin_check.py` runs against a server; [Claude
  Code](docs/use/claude-code.md#an-evaluation-that-waits-at-its-error) has a paragraph for people.
- **`MessageNotUnderstood >> sendAgain`** sends the message once more, at the place where it failed, and its answer is
  the value of the send. A handler that has seen to the missing method uses it in place of `resume:`. After it the
  handler is asked again if the message is still not understood.
- **`RuntimeDiagnostics leasesIssued`** counts what the running process has lent and not got back (§31).

- **An archive for Linux on x86-64** (decision D269; ADR-021's amendment). `scripts/package.sh` makes
  `manytalk-<version>-linux-x86_64.tar.gz` for every distribution with glibc 2.28 or later. The program is linked in an older system for
  that, and a check refuses one that asks for more. `scripts/try-package.sh` tries the archive on a clean system.
  [What is missing on Linux](docs/use/installing.md#the-archive-for-linux).
- **Compiled code on Linux on x86-64** (ADR-036's amendment). Methods are compiled there as on macOS and Windows, and by default with `run` and
  `serve`. Until now ManyTalk interpreted on Linux, and a loop took ten to eighteen times as long. Where the system forbids code that is made while a
  program runs, `--jit on` says which call it refused, and the program is interpreted.
- **Checks that run at GitHub, on Linux, macOS and Windows** (decision D269). Every push to `main` and every pull
  request runs `scripts/check.sh` in parts on GitHub's machines, where everybody sees the result: everything on
  Linux, the image suite on macOS and Windows too, and the JIT's gates on Windows. Nothing is measured there, and a green run is
  no release gate.
  `scripts/check.sh --part NAME` runs the same part on your machine
  ([the development guide](docs/maintain/development.md#the-checks-at-github)).

- **Fourteen well-known benchmarks as ManyTalk programs** (the administrator's decision D269), in the repository's
  folder [`examples/are-we-fast-yet`](https://github.com/bojingler/ManyTalk/tree/main/examples/are-we-fast-yet): the programs of "Are We
  Fast Yet" by Marr, Daloze and Mössenböck, and a harness that prints its lines. `AwfyHarness run: 'Queens 10 1000'` runs one. Richards and
  DeltaBlue are ported from Sun's Strongtalk release, since we could not read the licence of that comparison's versions: their times
  don't belong beside its figures. `scripts/check.sh` runs all of them with small sizes and checks their results. No results
  are published yet; the downloads don't contain the folder.

### Changed

- **An evaluation that a script pipes into `manytalk mcp` is answered, though the input closes right behind it.** So is a test run. Each goes to its end or to its own limit
  (`timeoutSeconds`, 60 seconds by default), and then the image stops. Before, it was cancelled at the end of the input and answered `closed`. A signal still ends it at once, and so does a client that
  is gone. What writes, such as a save, is finished first.
- **Nothing of a file that no build takes is taken in,** neither by `adopt_changes` nor by *Load from disk…*. Where one method of a file didn't parse, its other changes came in so far. Now they wait until the
  file is mended: the answer has the file, the line and what the build says to it. Other files don't wait.
- **`list_packages` and `list_classes` answer in pages,** as `implementors` and `senders` do: 100 at a time, or as many as `limit` says, from
  the one that `from` names. `total` says how many there are, and `next` where to go on. A package of 5,000 classes was a reply of 805,000
  characters, which Claude Code puts into a file. All five lists end a page where the reply would be longer than Claude sees.
- **A branch switched in git is one message for Claude.** Where more than 30 files changed on disk at once, each workspace of Claude's that had read some of them is told
  once, with the number of files in each package. For 300 files it was told of some fourteen changes in each of 22 calls that were refused meanwhile. `adopt_changes` isn't held back by changes on disk any more,
  since it shows them to you itself. More than 30 changes that came in from the disk are one message too.
- **Taking in thousands of changed files takes its time once.** After a branch was switched, `adopt_changes` needed 449 s for 2,000 files and 1,779 for
  4,000; now 36 and 93. And one yes takes in all of them. Before, it asked about all and took in only those that it had compared already, 96 of 300 in a new
  workspace; the others were left for another call. Its answer names the files that did not come in, and counts the others by package.
- **The question about many changed files begins with what matters.** For more than 50 files `adopt_changes` names first what goes, what loses variables or values,
  and where the file's version replaces a change made in the image. Then come the first 50 files, and the rest as numbers for each package. It had named everything
  in the files' order, 222,000 characters for 2,000 files. Of a class whose file went to another package's folder it no longer says that the class is removed.
- **`image_info` names at most 50 of the files that changed on disk.** If there are more, as after a branch was switched in git, it has the number of
  files and changes of each package, in `divergedByPackage`. An `export_tonel` of more than 190,000 characters is refused as `tooLong`, and says
  where Claude can read the text: in your files, or class by class.
- **A `SharedQueue` waits without work, and `SharedQueue new:` is for several on each side** (ADR-011's and ADR-019's amendments). `next` of an
  empty queue and `nextPut:` of a full one look a few times and then sleep until the other side has done something. Such a wait
  is part of a deadlock report, which names the queue: `deadlock: process 1 waiting for an element of a SharedQueue (its reference's
  identityHash is 3308810567)`. It is none as long as somebody sleeps, waits for the network or serves: an idle `manytalk serve` or
  `mcp` goes on. A `Generator` waits for its next element in the same way. With `new:` two processes that put at the same time could
  lose an element. Now each operation is a transaction, unless you say `producers: #one consumers: #one`. Inside a transaction of
  yours a queue still looks again and again. See "What to change in a program of 0.11".
- **The failure of a group of processes says what failed first.** `the parallel collection failed: 1 child failure(s), 0 operation
  failure(s)` goes on `; in child 2: Error: no number: x`, and a `ScopeFailure` for the block of the scope itself has the text of its error
  too. If a parallel collection or reduction had an answer plan for this error that didn't fit, the text says why: `the answer plan
  chooses #value, and offered was #useValue`, the wrong number of arguments, the wrong kind, or that the entry had served already. A
  `FailureDescription` prints the restarts that were on offer.
- **No message has a section of the specification any more**, as `a task's priority is an Integer from 0 to 2 (§8.11.6)` had. The
  documents say which rule it is. What is refused inside a transaction is called by the message that the program sent:
  `#new: is not available inside a transaction`, for `SharedDictionary new: 4`, and not `#managedSize:initial:`.
- **Sets, Bags and Stacks are compared by what they hold** (the administrator's decision D278). Two are equal when they have one class and
  the same elements, a `Bag` each as often, a `Stack` in the same order. That is the rule for lists and dictionaries, and `hash` goes with
  it. Two of different size are compared without a look at an element. An `IdentitySet` compares the objects themselves.
  `WeakIdentitySet` and the shared collections equal only themselves, as before. A home of TESSERA finds a `Set` that is a key by what it
  holds too, at each replica. See "What to change in a program of 0.11".
- **Letters and upper and lower case go by Unicode, for every script** (the administrator's decision D278). `'été' asUppercase` is
  `'ÉTÉ'`, and `$é isLetter` is true. The rule is Unicode's without a language, as Rust's standard library has it: `'ß'` becomes `'SS'`, `i` and `I`
  belong together everywhere, and a Greek word ends with its own sigma. `sameAs:` and `includesSubstring:caseSensitive:` take for the same what is
  the same in small letters and then in capitals. A text of A to Z takes one primitive where it took a block for each character.
  Digits, vowels and separators are as before, and so are `asSymbol`, selectors and the printed form of a symbol.
  `RuntimeDiagnostics unicodeVersion` names the version of Unicode, 18.0.0 in a build with Rust 1.100: it is the toolchain's. See "What to
  change in a program of 0.11".
- **An extension of `DeepCopies` finds a place by the variable's name.** This concerns only whoever extends the walk of `deepCopy`
  (`defersCopyOf:`, `afterWalk`). A `#slot` record of `deferred` has as its fourth element the name of the instance variable, a
  Symbol, or the number of the indexed slot, counted from 1; it was one number over both. `store:inSlot:of:` of `DeepCopies` takes it
  as it is. A class's variables may change between the walk and `afterWalk`, and a number would then be another variable's. A
  `deepCopyInto:` of your own goes on with `copyOf:inSlot:of:`; for indexed slots there is `copyOf:inElement:of:`.
- **`manytalk run` and `manytalk serve` use all cores but one, and compiled code, without an option** (the administrator's
  decision D269; ADR-011 and ADR-036 as amended). So does the endpoint of `serve --mcp`. Compiled code is there on macOS on
  Apple Silicon and on Windows on x86-64. `--reference` runs a program on one core, interpreted, in an order that repeats, and
  so does `--seed N` alone. `--workers N` sets the number of workers, `--jit off` leaves the compiled code out, and `--parallel`
  still works and changes nothing for these two. `test`, `mcp` and `verify --fixpoint` keep the order that repeats. The start
  takes a few milliseconds more: `run --eval '3 + 4'` 63 instead of 59 on a Mac with 16 hardware threads. [What a program sees
  of it](docs/use/cli.md#executors-seeds-and-the-clock), and "What to change in a program of 0.11".
- **The browser and Claude answer in a large project.** Who implements a selector took minutes where thousands of classes have it, and `mcp` started
  the image again meanwhile: with 20,000 classes it takes 1.4 s the first time. Each call goes over the files
  once, where it went twice, and a save there takes a third of the time. It no longer looks through a list of all packages for each of them
  either: where a project has 2,000 packages a save took 0.6 s over MCP and takes 0.16 now, and the list of the packages takes half the time.
  The export of a package finds the methods that it adds to other packages' classes in an index and not in all classes, and what Claude reads
  of a class with 5,000 methods comes after 0.6 s, and not after 4.
- **An idle server costs next to nothing** (ADR-011's amendment). With several workers each looked for work every 2 ms, also
  when nothing happened: 7 % of a core for a `serve --parallel` on a laptop, 60 % with 127 workers. A worker without work
  looks for some 32 ms now and then sleeps until there is something to do. An idle `serve` takes 0.25 % of a core with 15
  workers and 0.4 % with 127.
- **`manytalk run` lets a program run until it ends** (the administrator's decision D271; ADR-011's amendment). The limit of
  200 million steps, which compiled code reaches in a fraction of a second, holds with `--reference` or a `--seed` alone,
  where a run repeats and ends in the same place each time. `--no-step-limit` lifts it there and changes nothing elsewhere.
  With `--parallel`, in 0.11.0 and before, the limit also came late or not at all when an evaluation had waited for a future:
  only the steps counted that the first worker had run.
- **Messages speak to whoever writes a program** and name no architecture record, decision or work slice any more: those of
  the command line with its help, of the compiler and the reader of class files, of the build, of the browser and the
  MCP endpoint, and the errors that the runtime signals. Many say now what to do: `#future inside a transaction: it could
  not be undone, so nothing was done; do it after the transaction, with its answer`, where an effect without a
  transactional variant was refused. The clock, a random number's seed or a future's value `is not available inside a
  transaction, so nothing was done; do it before and use its answer inside, or do it afterwards`. Error classes, tags, exit codes and keys are as
  before. See "What to change in a program of 0.11".
- **A range that cannot be registered says what can** (§4.13.3, §4.14.1). `registerRangeOf:from:length:` said `cannot register the
  range 1/2`. Now it goes on: a range must lie within an Array of this region and overlap no registered one, and an object
  of another kind is lent with the whole region. The registrations of a shared storage say their rule in the same way.
- **The report of an error names what went wrong, and who receives it** (§8.3; ADR-011's amendment). `manytalk run --eval
  'nil foo'` said `Unhandled MessageNotUnderstood`; now `Message not understood: foo` follows. So it is for `ZeroDivide`,
  `KeyNotFound` and `SubscriptOutOfBounds`, in `run`, in `test` and in the transcript, and in `run` and `test` for a
  class of your own that makes its text in `description` or `messageText`. An error in a future, a `Task`, a child of
  a task scope, a call of a parallel operation's block or a request to an actor no longer reads `Unhandled …`, for the
  program may handle it where it arrives: `A future ended with ZeroDivide: division by zero`, and in the next line `(the error
  arrives where its value is asked for)`. The error of a one-way message is `Unhandled`, as before: nobody else learns of
  it. See "What to change in a program of 0.11".
- **A port that is taken is said in one line** by `serve` and `mcp`, with what to do: `cannot listen on port 8765: another
  ManyTalk has it already. … or add `--port 0` to start a second one`. It was the image's error with its stack. The exit
  status is 1, as before.
- **`manytalk` and `manytalk --help` say where to begin.** `manytalk` alone prints only that and how to list the commands, no
  longer the whole help.
- **The browser speaks to people.** Its empty pane says where to begin, until somebody has worked. The line at the bottom
  has no epochs, operations and error tags any more (`Defined Account in Bank`); a tag is in the line's `data-tag`. A new
  class's comment begins empty, and one that nobody writes is saved as none; it was saved as `I am MyClass: …`.
- **A project without any test is no failure for `manytalk test --project`.** It says `0 tests` and that the project has
  none yet, and ends with 0, where it said `no test matches` and ended with 1. A `--filter` that keeps no test still ends
  with 1.
- **The documents have moved into four layers** (D264, D268): `docs/learn/`, `docs/use/`, `docs/understand/` and `docs/maintain/`;
  [docs/README.md](docs/README.md) says what is where. A short page at each well-known old address names the new one, until 1.0.
- **ManyTalk is learned in eleven short steps** (`docs/learn/`, D264, D268), in place of the one long *Getting started*: from the first
  expression to an application with tests, and to Claude Code. Three of them are new, on everyday words, on errors and on actors. What the old page held for
  looking up is in new references, [the language](docs/use/language.md) and [the library](docs/use/library.md), and in the pages on installing,
  the command line and the browser tools. The language has pages on source text, classes, value classes, class-side state and packages, each
  rule with an example and with what ManyTalk says when it is broken. The library has new pages on
  collections, numbers, text, streams and JSON, exceptions, reflection, time and randomness, files and the network. They name what somebody
  from Pharo meets otherwise. For several processes there are new pages too: [which one do I take?](docs/use/library/which-one.md), shared
  collections, answer plans and a look at the running program. Those on plans, task scopes and futures now cover lending parts,
  lending on, `ChildAuthority`, `nextSettled`, priorities and pools. `scripts/check.sh` runs every
  example of the steps and the references (`tools/page_examples.py`), and `tools/docs_check.py` keeps dates, decision numbers and the
  like out of them.
- **Four pages say why ManyTalk works as it does** (D264): [Ownership](docs/understand/ownership.md),
  [Processes and tasks](docs/understand/processes.md), [Transactions](docs/understand/transactions.md) and
  [Errors and restarts](docs/understand/errors-and-restarts.md). Each has the trouble that it is there for, what other languages do about it, what it
  costs and where it still hurts, with examples that run and a figure. [Credits](CREDITS.md) names the works.
- **The guide to Claude Code is divided by reader.** [Developing applications with Claude Code](docs/use/claude-code.md) is the short way: what to
  expect, the setup, the first question, undoing. Below it are [setting it up](docs/use/claude-code/setting-up.md), [one image for you and
  Claude](docs/use/claude-code/shared-image.md), [what Claude may do](docs/use/claude-code/permissions.md), [several writers, and going
  back](docs/use/claude-code/changes-and-recovery.md), [the tools](docs/use/claude-code/tools.md), each with its arguments from the image, its
  answer and the errors, and [when it doesn't work](docs/use/claude-code/troubleshooting.md). The plugin's parts, its check and its evals are [a page
  for maintainers](docs/maintain/claude-code-plugin.md). The sections lost their numbers; the address of the guide stays.
- **The page on the web tools is divided by reader.** [Web tools](docs/use/web-tools.md), with [the browser](docs/use/web-tools/browser.md) and
  [looking inside](docs/use/web-tools/looking-inside.md), is for whoever works with them. Whoever writes a client finds
  [the protocol](docs/understand/architecture/web-protocol.md), and [the server, its sessions and the sources](docs/understand/architecture/web-server-and-sessions.md),
  as two new parts of the architecture. [Developing and verifying the page](docs/maintain/web-tools.md) is under *Maintain*.
- **A failed assertion in a child is a failure of the test, and the message names the child** (the administrator's decision
  D245; ADR-018's amendment). This test was an error with the text "the task scope failed: 1 child failure(s), 0 operation
  failure(s)", and now it fails with `in child 1: Expected 3 but was 4`:

  ```smalltalk
  testInAFork
      | tests |
      tests := self class.
      TaskScope run: [ :scope |
          scope fork: [ tests new assert: 3 equals: 4 ].
          scope join ]
  ```

  So it is in a callback of a parallel collection or reduction (`in child 2 of the parallel collection: …`), in a future, in a
  transaction, and in any of these inside another. The test fails when every failure in it is a failed assertion, skips
  beside it allowed. It is skipped when its children only skip. It is an error when anything else failed too, an `Error` in a
  cleanup for instance, and the message lists all of it: `…; in child 1: Error: no ink; in child 2: failed assertion: …`.
  That holds as well for an assertion in the body of a scope beside a child's error, which counted as a failure. Children
  that were cancelled don't count. The rule is the same for `manytalk test`, `run_tests` and `TestRunner`. Only they look
  inside: in the test it is a `ScopeFailure` as before, and neither `on: TestFailure do:` nor `should:raise:` takes it for an
  assertion.
- **A division by zero can be resumed from outside its process, and a supervised child waits at it** (§19.12.2,
  §19.12.3; ADR-041 C; D244). The escape schema of `ZeroDivide` declares the kind of its resumption value, `#scalar`: a
  number, a character, `nil`, `true` or `false`. An answer plan gives the division its value, and no restart is needed
  around it: `[ 1 / 0 + 1 ] futureAnswering: (AnswerPlan on: ZeroDivide choose: #resume with: { 41 })` answers 42, where it
  failed. A supervised child in which nobody handles the error now waits for the process that created it, and
  `offered answer: #resume with: 41` lets it go on. It failed by itself before, so this program ended and
  doesn't any more:

  ```smalltalk
  child := [ 1 / 0 ] futureSupervised.
  [ child isPending ] whileTrue: [ Processor yield ]
  ```

  Whoever creates a supervised child must wait on it, since it may wait for them. Write `child value`,
  `child awaitOutcome` or `child awaitOutcomeOrOffer`, or handle the `ZeroDivide` inside the child. Without an answer
  `value` and `awaitOutcome` let it fail as before. If only another process waits for the child, the program ends with a
  deadlock report that names the child. Nor may the creator wait for something that a cleanup block of the child
  does: the block runs only once the child has been answered or has failed. `#resume` comes first
  among the restarts of such an offer, and the failure of a division by zero has a `lapsedOffer` even if the program
  offers no restart. A subclass of `ZeroDivide` offers `#resume` only if it declares a kind itself.
- **An answer plan that chooses `#resume` for every exception applies to a division by zero too** (§19.12.6; D244). With
  the plan `(AnswerPlan onEveryExceptionChoose: #resume with: { 41 }) , (AnswerPlan on: ZeroDivide choose: #useValue
  with: { 7 })` the first entry never fitted a `ZeroDivide`, and the second gave 7. Now the first applies, and
  `1 / 0 + 1` is 42. Put the entry for `ZeroDivide` first to keep the 7.
- **The name of a process is a label, and no transaction takes it back** (§4.9; F-34.3-906; ADR-019's amendment). A
  process may name itself inside a transaction, as before, and others see the name at once. An abort or a retry gave
  it its old name again; now the new one stays, for a member of a transactional collection too.
- **The text says what a process does whose memory is exhausted** (§27.6.8, §27.6.10; F-34.3-908, X-27.6.10-11).
  The program is as before: the process ends without its cleanup blocks, its creator gets `ResourceExhausted`, and
  what it had borrowed is accessible again. [The command line](docs/use/cli.md) says so too.
- **The text says what a handler around the read of a write-once binding may do while the rule runs** (§4.9.4, §4.9.5;
  F-34.3-911). Its block, its exception selector and their children are not held to the rule's limits, unless a rule or a
  transaction around the handler holds them. The children are part of the evaluation all the same. Only a child in a task
  scope entered before the read is not, nor are its own children: they evaluate the rule themselves. In 0.11.0 the
  other children did so too (see Fixed); the rest is as before.
- **The text says how the block of a keyed request treats what it has captured, and an answer that may not cross**
  (§1.12). What it has captured crosses as an argument does, an `Array` included. With such an answer nothing that the
  block changed is kept, and the request is recorded as rejected; where the answer passes a bound of the home, for
  instance the one on nesting, nothing is recorded, and its key is free. The program is as before.
- **A cleanup block of a failing task scope body keeps the handlers and restarts that it has set up while the body is
  left by a transfer** (§10.8; F-34.3-904; ADR-003's amendment). When a handler or a restart outside the scope takes
  over within such a cleanup block, a further cleanup block inside it still reaches them, as it did where a further
  task scope lay between or the body was not failing. In 0.10.0 to 0.11.0 they had ended. The failure of a parallel
  collection that is left on this way is offered to them as well. If one of these handlers completes, or one of these
  restarts is chosen, that replaces the transfer, and the body goes on failing with its own failure. What the body had
  set up before it failed stays ended, and an `Error` that leaves the cleanup block ends all of it, as before. See
  "What to change in a program of 0.11".
- **A `^` that an exception selector performs is one of its handler** (§10.8; F-34.3-909; ADR-003's amendment). It
  matters where a cleanup block of a failing task scope body signals and a handler outside the scope is asked. A `^` in
  that handler's block leaves the scope there. One in a block that its selector evaluates while it is asked did not, in
  0.11.0 and before: the cleanup block ended, and the scope failed. Now it leaves the scope too, once the children have
  settled. Only a non-local return is meant, a `^` in a block that was created outside `handles:`. A `^` in the method
  `handles:` gives its answer, as before. The selector of a handler that the cleanup block has set up still doesn't
  leave that block, and nothing changes in the cleanup of a transaction, of a cancellation or of a process that ends.
  See "What to change in a program of 0.11".

### Fixed

- **Many callers no longer end a TESSERA node.** When callers had taken every file and connection that the operating system allows a process, about 1,000 on Linux and 230 on a Mac with the usual limits, a node could not open its own log,
  and its process ended. Now it keeps enough for itself, takes as many callers as are left, and says at its start how many that is: with the usual limits 864 on Linux and 96 on a Mac. If you have more, allow it 1,184 files (`ulimit -n`);
  then it takes 1,024 ([deploying.md](tessera/docs/deploying.md), "Callers at a time"). With fewer than 176, which would leave less than 16 callers, a node and the authority no longer start, and say what they need.
- **`rewind_image` no longer ends the image where it can't start again.** With a file on disk that no build takes, the image ended, three starts failed at that file, and Claude Code heard of a crash alone. Now
  `rewind_image` is refused with the file, the line and the reason, and so are `checkpoint { accept: true }` and a change of that class. With `force: true` the files go back to the unit, this one too. Where a
  start fails, the answer has the error itself, where it said that it was on standard error.
- **A server on a busy Linux machine no longer stands still as its connections grow in number.** When a process went past 64, 128, 256, 512 or 1,024
  open files and connections, Linux could let it wait for seconds, up to five on a machine with 128 busy processors, and it took no connection meanwhile. Now
  `manytalk serve`, `mcp` and `run`, and so a TESSERA node, make room for them as they start. That takes at most 0.2 ms. It was seen in a test, and with a program made for it, and not on a server in use.
- **A script that pipes its calls into `manytalk mcp` and closes the input gets every answer.** It has to go on reading until the end: one that pauses for more than half a second as the server stops can still lose the last ones. On Windows it can meet a line with MCP's `ping` between the answers, each second after the end of the input: a line with a `method` is a question and no answer. If the last call took longer than five seconds, it was cut off without an answer. The five
  seconds are for the stop, and count from the moment when every call before the end of the input is answered, an evaluation and a run of tests too. What a stop still cuts off, after a signal or
  because a call stands still, is answered as well, with the tag `stopped`: that it was not begun, or that nobody can say how far it came. Standard error names it.
- **An image ends with its supervisor after the end of the input too.** If the supervisor of `manytalk mcp` or `serve --project --mcp` was killed while its image was still working through the last calls, the image
  went on without it, and the next start could take the project meanwhile. Now it ends at once, as it did before the end of the input.
- **A call that hangs right after a long start is noticed in time.** The supervisor of `manytalk mcp` doesn't count the time of a call while the image builds, loads or
  collects. To a call that came during such a time it gave back all of it, also what had passed before the call. So it asked that much later whether the image was alive.
- **Classes whose files were removed or moved to another package come in completely, and fast.** After such a branch was switched, `adopt_changes` and
  *Load from disk…* needed more than a minute for 300 classes that go; now 9 s. A removed class of which an object was still there was asked about each time anew. One that had
  moved stayed in its old package, so that its next save wrote a second file into the old folder.
- **A class whose file is gone and that can't go keeps its methods.** Where a class was removed on disk and a subclass of it stayed, `adopt_changes` and *Load from disk…* said that it can't be
  removed, and had removed its methods already.
- **What a build reads, *Load from disk…* and `adopt_changes` take in, and nothing differs afterwards.** A class whose file went to another package's folder by `git mv` alone stayed in its old
  package, and a method without a line for its category, or a comment that was deleted, counted as changed for ever: saves of such classes were refused until the image was started anew.
  The folder decides which package a class is in, as in a build; a `#package` that names another one is said, and the next save puts it right. A file that no build reads is refused, `{#category:#x}` for instance, where the colon belongs to the key.
- **A file that is written in another form, and says the same, is no change.** Git on Windows can give every file other line ends, and somebody may sort the keys of a header. Saves of such classes
  were refused, `adopt_changes` found nothing to take in, and only `checkpoint { accept: true }` helped. Nobody is asked now and no save is refused. A save keeps the line ends of its
  file, where it wrote LF into a file with CRLF. A line break within a string is a part of its value, so there a change of line ends is a change.
- **Nothing of a class that has files in two folders is taken in,** and the question says so before the answer. `adopt_changes` refused the class and took the methods of the second file; when
  that file was deleted, the image kept them until its next start. It names now, too, a file that extends a class whose own file is gone, for no build takes the project with it.
- **A save says what it takes out of a file:** other keys than `#category` before a method, a comment after them, and keys of a class header that the image doesn't keep, such as `#traits`.
- **A line of a server's log stays in one piece.** The MCP server and the web server wrote some lines in several pieces, between which another process's output could come.
- **More class headers are recognized as unchanged:** with the pairs of `#constraints`, `#escapeSchema` or `#exportProjection` in another order, and with the `#tag` and `#package` that
  other Smalltalks write. So are methods whose category stands in quotes, `#'accessing'` or `'accessing'`. Saves of such classes were refused after *Load from disk…*.
- **The MCP server says what it doesn't know.** Where a part of the image or the host didn't answer, it went on as if there were nothing: files that could not be
  compared counted as matching the image, a package whose record nobody could read as absent, and `rewind_image` asked nobody when it could not tell whether an
  application serves. Now a call that writes code is refused and says why, no unit closes over such files, and the question says what isn't known.
  Each has a line in the log. A read whose later changes can't be told says so in its reply.
- **Many files that are edited a second time are shown as they are now.** Where more than 16 files differed from the image and were changed again, `adopt_changes` and
  *Load from disk…* could show some of them with their version before. Nothing was taken in from it, and the question came a second time.
- **A class header that somebody has written in another form can be taken in.** Where the file had its keys in another order, or the category as a Symbol, the header
  still counted as changed on disk after `adopt_changes` or *Load from disk…* had taken it in, and every save of the class was refused until the image was
  started anew. Headers are compared by what they say now, as the package files are.
- **A tool call that takes minutes no longer ends the image.** Under `manytalk mcp` and `serve --project --mcp` a call that took longer than
  a minute, such as `adopt_changes` after a branch with 2,000 changed files was checked out, counted as hung: the image was restarted, and every workspace with its objects
  was gone. Now such a call is at work. Meanwhile pings are answered, other workspaces go on, a cancel is heard, and
  progress is reported to a client that asks for it. Beside a call that writes code no new evaluation begins, and its cancel leaves it to its end, which the
  next reply says. What really stands still is found within about two minutes ([a call that takes long](docs/use/cli.md#a-call-that-takes-long)).
- **No false notice while code is being changed.** If a reply was made while another workspace's evaluation or test run was in the middle of a
  change, every workspace was told "1 changes could not be told", and its next write was held. Now the change itself is told, once it is made.
- **An actor whose receiver is a stand-in for a remote object sends its home one message a turn, and no longer two.** Before each turn the
  runtime asks the receiver whether it takes the message (`acceptsActorMessage:`), and that question went to the home as well. The stand-in
  answers it now, unless the object's class has a method of its own for it.
- **The rule of a class-side variable may hold a byte array in its block:** `'once Sizes := [ #[1 2] size ]'` was refused, by `manytalk build` and in
  the image, since the byte array's bracket was taken for the block's end.
- **The export of a package has no file of a class's old version any more.** Where a class has methods that another package adds to it, and got a new version
  while objects of the old one lived, `export_tonel` and the browser's export gave two files of the same path, the second with the old methods. It still gave one
  after the class had been removed.
- **While a shared region is selected, an actor can be created with its handle, and what the kernel makes for the process itself is no longer refused**
  (§4.14.5). `Actor createWith:arguments:` and `createFrom:` signalled `BoundaryViolation` after the actor had begun to exist, so that its handle was
  lost, and a unit with it. `asSortedCollection` and `SortedCollection new` were refused for their own order, and so was `aStream reject:`, and
  `collect:` or `select:` with an ordinary block: such a stream belongs to the process now. And `anException tag:` was refused for as long as the process
  lived, if it had used a tag for the first time while the region was selected. A `SortedCollection` with an ordinary block of yours is still refused
  there; give it `aBlock asSafeCallable`.
- **`shallowCopy` into a selected region asks for the region first, and again when it has read** (§28.2). Into a sealed or lent region it signals
  `RegionSealed` or `AccessSuspended`, whatever becomes of the object it would read. And a shared region that is lent while a copy is being made
  gets no new object any more.
- **A reference into a region that you have handed over may be sent to its new owner,** if that is an actor (§15.11.4): in a message of its
  own, in a value, or in another unit. To you it is no use any more, and the actor can use it like everything that it owns. Until now
  the message was refused with `BoundaryViolation`. Any other actor still gets none.
- **The repairs of 0.11.3 are here too: what is saved is in a file, and in one alone, or the save says that it isn't.** [Its section](#0113---2027-01-02) has them. In these points 0.12 goes further:
  - A method that comes with its class, in a category whose star names no package (`define_class` with `methods`, `*Nowhere-x`), is refused. 0.11.3 takes it into the image alone and says so.
  - A save finds a method in a folder that the tools don't write too, a link or one named `Café`, and waits. In 0.11.3 it can come to stand in two files.
  - Where a method is in two files, the build also says which one to keep of a class's own file and the extension file beside it. Where a file `Order.class.st` has the class ORDER, it says what has happened there, and how to get Order back.
  - A change of the variables of a class with thousands of methods, which ended as hung after a minute over MCP, takes 2 s.
- **A method that you remove while its file can't be written is gone from it later.** If another method of the same file was waiting to move, the removal was forgotten: the
  file had the method still when it could be written again, and the next start brought it back.
- **A folder without a `package.st` is named.** No build reads it, so what is in it was in no image, and nothing said so. The start names such a folder with its files on
  standard error, and `image_info` lists them as `filesNotRead`. Define its package, and the answer says which files lie there. They count as new on disk then, and Load from
  disk or `adopt_changes` takes them in, with its question. They counted as known, so that only the next start had them, or did not take the project: where one of the files has
  a method or a class that another file has too, the `package.st` waits now, and the answer says what to delete. Files that you move or delete in such a folder hold up no save.
- **`adopt_changes` asks you only about what it will take in.** The question said that a method's version in the file is taken, and then it was
  refused. What stays out stands apart now, with the reason, and if nothing would come in, you are not asked.
- **A replay that is refused shows where the two texts differ.** It gave the first line of then and of now, which is the same for most
  methods. If it is, you see the first line that differs, with its number.
- **`-0.0 abs` is `0.0`,** `rounded` of a `Float` is the nearest integer for every number, and `Float nan sign` is 0, as its comment says.
  See "What to change in a program of 0.11", 33.
- **A fault of the runtime in a worker thread ends the program,** with the message of the panic and the status 101, as one in the main
  thread does, or as an abort (134 in a shell) where compiled code called it. Until now it ended the thread alone: the process that ran
  there was lost, whoever waited for it waited for ever, and `manytalk test` could report success all the same. This holds for `serve` too,
  which says then what is saved and that you can start it again.
- **No worker waits for ever to stop the world.** A collection, `RuntimeDiagnostics` and a change of code stop all workers for a moment. With several
  workers on one processor, a process that asked for this again and again could get every turn, and another one that asked for it once never
  got its own. That needed `--workers`, since a program on one processor has one worker by default. It was so in every version from 0.3.0 on, at the
  least. Now each of the others has one more turn at most.
- **`manytalk test --timeout` ends a run whose test doesn't come back from an operation.** The limit was looked at between the steps of the test
  alone, so an endless operation held up the run for ever. Now the run ends some time later, names the test, and has the status 1
  ([`test`](docs/use/cli.md#test)).
- **A limit on steps holds in the rule of a write-once binding too** (ADR-019 B.12). The first read of such a binding evaluates
  its rule in the process that reads, and inside `Transaction stepLimit:during:` the steps of the rule counted, but nothing
  ended it: an endless one went on for ever. The transaction ends at its limit now, and the next read evaluates the rule.
- **A cancelled consumer leaves the element in the queue.** With several consumers at a `SharedQueue`, one that was cancelled could take an
  element with it that `next` had not answered yet. Now it has the element or hasn't taken it. Whoever is cancelled with an element in its hand
  still loses that: [what to do](docs/use/library/shared-collections.md#sharedqueue-one-after-the-other).
- **Errors of every day say what is wrong.** `3 + nil` said `Message not understood: adaptToInteger:andSend:`, and says `+ takes a number, not
  nil`. `'pen' , 3`, `'pen' < 3` and `Base64 encode: 'hi'` named an inner message in the same way, and have a sentence of their own. `Error signal: 3`
  has `its text is a SmallInteger, not a String` in the workspace. `Json parse:` says at which byte its text is wrong. See "What to change in a
  program of 0.11", 22.
- **`Json render:` writes `null` for `NaN`**, as for an infinity. It wrote `NaN`, which its own reader refuses.
- **A number that is too long for `Json parse:maxDigits:` is an error.** It became an infinity without a word.
- **A process without a name can be printed.** `Processor activeProcess printString` signalled `Message not understood: do:`. It answers `a Process`.
- **Every character can be made text** (§1.11). A surrogate, `Character value: 16rD800` for instance, is a code point and so a character, and UTF-8 has
  no form for it. The text has `�` in its place; an error spoke of the buffer of a `StringBuilder`.
- **A `WriteStream` on a `ByteArray` is refused at once,** with what to take in its place.
- **A page that is opened at `localhost` goes to `127.0.0.1` before it connects.** The server listens there alone, and a browser asks `[::1]` first for
  `localhost`. So the page would have shown its token, at each new connection, to a program that listened there by then.
- **`adopt_changes` no longer says that the files differ** when it has just taken them in.
- **`cancel_evaluation` of a process that runs no evaluation** answers `notFound` and where the right number stands, over standard input and output as
  over HTTP. It spoke of a listener that the session lacked.
- **An evaluation of Claude's has no way around your approval by name any more.** `PackageManager apply:` refused it another writer's code. Sent
  with `PackageManager request: … withArguments:` instead, or through `PackageManager service`, the same change met no check, in 0.11.1 and before: it
  could replace your method, remove your class, and sign as a tab of the browser. Now `PackageManager` knows who sends, whichever way
  the change comes, and signs it with that. The services that keep the list of changes, the journal and your approvals do the same. A change that an
  evaluation only claimed, with a message of its own to the list of changes, made Claude the last writer of your method; now nobody hears of it. An
  evaluation still runs in the image and can do harm if it means to; this way none does by mistake.
- **What your own evaluation saves through `PackageManager apply:` is yours.** ManyTalk signed it as nobody's, so that Claude could replace it
  without asking you. Now it has the name of your tab's session, as what you save in the browser has.
- **`rewind_image` asks you before it takes back what somebody else has changed.** It rebuilt the image from an older unit and took along what you
  had saved in the browser since, or another session, and told only Claude where to find it again. Now the question names these changes, and how many objects go.
  It asks as well if you have only run code in the browser, for what that made in memory is in no file.
  And it asks while an application in the image serves, whoever started it, and names its port: people may have entered something there.
- **A change that `replay_entry` can't make again, for objects have values in a variable that goes,** is refused with the call of `define_class` that makes it
  and asks you. It said to send the replay again with an argument that a replay doesn't take.
- **Claude needs your approval again for some methods that it didn't write.** When Claude changed the header of a class that came with the image,
  the class's methods counted as nobody's afterwards, and it could replace them without asking you. So could it after a `rewind_image`, with a
  method that one of your evaluations had installed, and after `replay_entry` of such an entry. A method that you had corrected together with a
  class's variables was nobody's after a restart. Who wrote a method last stays that now, also where a variable's new name came into it by itself.
- **A page that is still open when ManyTalk is started again says so.** It said "Disconnected, reconnecting" for ever, since each start
  has a new token. Within seconds of the new start it now says what has happened and stops trying. A running evaluation is given up, so that
  everything that was typed can be selected and copied, and a field takes the new address and opens a fresh page in a tab of its own, with the
  Workspace's text. [What to do](docs/use/web-tools.md#when-manytalk-was-started-again).
- **An agent's workspace has one name in the page**, *Claude, workspace 5*, where the Processes view, the Changes view and the approvals had
  three. The protocol has `server.workspaces` for it, which gives the number to a handle.
- **The question for an approval says how long ago** the other writer's change was, *4 minutes ago*, in the page and in Claude Code's dialog. It
  gave the time in UTC.
- **The bar of a read-only page speaks to whoever works with the page**: who is writing the project, what can be done here, and what makes
  this page the writer. It named the MCP endpoint and a command for its token. A refused save points to it.
- **The Changes view names the method that was changed on disk**, and not only its class, and a package as a package.
- **The Browser's status line says "above"** of the reason of a refusal and of the two versions to compare, which stand above it.
- **Print it in a line that holds only a comment** evaluates the lines above it too, up to an empty one, if the comment is an example's answer
  or ends its paragraph, and so do **Do it** and **Inspect it**. An example that was pasted with its answer, `"=> 70"`, printed nil. In a comment
  that stands over code nothing is evaluated, and the workspace asks for a selection.
- **A transfer is judged by every member of its unit, whoever holds it** (§4.17.4, §4.12.4; F-34.3-267 and 21 more rows; ADR-011's
  amendments). It was judged by what its root reaches, in 0.11.0 and before. So a unit went through with an object that refers to
  storage of its former owner, if the root didn't lead there; now it is refused if somebody still holds that object: the sender,
  or a process or an actor that had the unit before.
  And it was refused because of a weak reference in it to an object that nobody holds; now it goes, and the reference is cleared.
  Whether a collection came before no longer makes a difference.
  A unit may have any size: with more than 65,536 objects it was refused as too large. See "What to change in a program of 0.11"
  and "Known limits".
- **A unit goes to an actor only when nothing of it is lent** (§15.11.3; ADR-017's amendment). A region can be lent after its
  `TransferUnit` has been defined, and the send did not ask, in 0.11.0 and before. Now it signals `BorrowConflict`. See "What to
  change in a program of 0.11".
- **`MANYTALK_LOCAL_VERIFY=1` no longer slows down with the time that a program runs** (ADR-037's note of 2027-01-01). At every
  end of a process these checks read all that is global. Where a program allocates locally for a long time, no global collection
  comes, and what was garbage long ago was read again and again. The checks ask for a collection now once they read
  mostly that, and check every process before it, so that it hides nothing. Half of the image suite took 503 s with them on a Mac,
  and takes 168 s.
- **A method means a new class variable and no longer the global of its name** (§28.3; ADR-021's amendment of 2027-01-01). Since class
  variables can be added in place, in 0.11 and before, a method that used the global went on with it, without a warning, until somebody
  saved the method or built the image from the files. It is compiled anew with the variable now, as for a new instance variable, and the
  answer names it. A new version names the methods for which a name means something else, for instance because a variable was left out
  whose name a global has. And two headers are refused that were taken: a class variable whose name a class below has for one of its
  own, for no image could be built from such files, and one whose name the rule of another variable uses, which needs a new version.
  See "What to change in a program of 0.11".
- **One rule for a class variable and a class-side instance variable of one name** (§28.3, ADR-014). Two classes of one line may have
  them where the forms go together. The image builder took some that then read wrongly, and a running image refused some that the
  builder takes rightly. All three, the builder, a class defined in the image and a changed header, go by the same rule now.
- **The refusal of a replay names what has changed** (ADR-035 J.4). `replay_entry` called everything a method, also a class or a
  package. It names the target now, says what it was and what it is, and that the earlier entries come first. The answer to
  `rewind_image` says that the image's objects are gone, with what was stored in them.
- **A class variable by the name of a class is no reference to that class** (ADR-021 C.6). If it held the class, the browser's
  Class references listed the methods that read it as using a removed class.
- **A `TransferReceiver` lets go of what has been claimed** (§4.12.4). In 0.11.0 and before it kept the root of the unit after
  `claim`, which answers it only once. So a program that kept the receiver kept everything behind the root alive too. In those versions, let go of
  the receiver once you have claimed.
- **No owned object gets into a shared region through `parallelCollect:`** (§4.21.2, §11.6; ADR-018 F.4). While a shared region is
  selected, the result collection lies in it. The runtime stored the results there without the check that every other store
  into the region makes, in 0.11.0 and before, outside a transaction and inside one. See "What to change in a program of 0.11".
- **Each round of a loop has its own variables, a `var` too** (§4.12.4; ADR-004's and ADR-012's amendments). Blocks that were kept
  from `1 to: 3 do: [ :i | | var t | t := i. all add: [ t ] ]` shared one `t`, unless another block in the loop happened to mention
  `i`. What a program answers no longer depends on whether the compiler merges a block into the method; only `thisContext` and
  the stack of an error still show that. See "What to change in a program of 0.11".
- **A transfer that has been replaced does not come back** (§10.8; F-34.3-910; ADR-003's amendment). While the body of
  a task scope fails, a handler or a restart outside may take over and leave. A cleanup block on its way may replace that
  transfer: it raises an `Error` with which a scope within fails, or a handler within the cleanup block of the failing
  body completes. In 0.11.0 and before, a `^` that came after this, out of a further cleanup block or from a handler that
  takes a signal of it, brought the first transfer back. Now a `^` that leaves the cleanup block of the failing body ends
  that block, and the scope fails with its own failure; one that stays within the block is performed. The text has a new
  sentence for the `Error`. See "What to change in a program of 0.11".
- **An error of an exception selector goes to the handlers further out** (§5.5.5; F-34.3-907; ADR-040 C). `[ Error
  signal: 'x' ] on: nil do: [ … ]` never came to its end, in 0.11.0 and before: `nil` does not understand `handles:`,
  and the same handler was asked for that error, again and again, until the process had used up its stack or was
  cancelled. Now a handler around the `on:do:` gets the `MessageNotUnderstood`, or the process fails with it. The same
  holds for what a `handles:` method of a program signals. Handlers between the `on:do:` and the signal are not asked,
  as for an error in a handler's block. A block that signals nothing still answers its value.
- **So does an error of an exception selector that `isNested` asks** (§5.5.5; R-5.5.5-01; ADR-040 C). `isNested` asks the
  handlers further out whether they would take the exception. When the `handles:` of one of them signalled an error, a handler
  around the `isNested` was asked for it, and then the handler of that very `on:do:`, in 0.11.0 and before. Now `isNested`
  is a search like that of `outer`, which runs no handler, so the rules for a selector that is asked for a signal hold for
  it too. A `^` in the selector is one of its handler (§10.8), the rule of a write-once binding that asks does not
  restrict it (§4.9.5), and an answer that is no Boolean means that the handler does not take the exception; it was an error.
  Where it asks a selector outside the block of a `Transaction uncounted:key:`, the step limit counts again from there on:
  the steps of the selector, and those of the rest of the block.
- **A structured child is part of the evaluation of a rule whoever creates it** (§4.9.4; F-34.3-478; ADR-021's
  amendment). When the rule of a write-once binding signalled and a handler around the read, or its exception
  selector, read the binding again in children of a parallel collection or a task scope, each child evaluated the rule
  once more, in 0.10.0 to 0.11.0. Their read signals `RecursiveInitialization` now, like one of the handler itself. A child
  that the handler forks into a task scope opened before the read still evaluates the rule itself: it need not settle
  before the rule completes.
- **All runners know a failed assertion by its class.** `run_tests` and `TestRunner isolated` went by the name of the tag in
  the escape schema, in 0.11.0 and before: a subclass of `TestFailure` was an error there, and an `Error` whose schema had the
  tag `#TestFailure` was a failure.
- **The result of `manytalk run` is the last line, on a line of its own.** With `--parallel`, in 0.11.0 and before, other processes
  could still write after it. A line that `Transcript show:` left open is ended before it, and before what is said of a deadlock
  or a spent limit ("What to change in a program of 0.11", 12).
- **A plain `run` says nothing about compiled code** where the system allows none, a virtual machine for instance. The notice
  that the JIT is off is for those who asked with `--jit on`, and says that the program runs interpreted.
- **A deadlock report says "waiting on an offer" and "waiting on an access"** (§19.12.8, §4.14.2; ADR-011 A.1). It said
  "a offer" and "a access", in 0.11.0 and before.
- **ManyTalk's own tests leave nothing in the temporary directory.** One run of the Rust tests left 124 directories
  there, 3.5 GB, most of them with an image in it. A test's directory goes now when the test has passed (`crates/mt-scratch`), and the
  check and the gates give everything they start a directory of the run's own, which they remove (`scripts/own-tmp.sh`). If you
  ran the tests of an earlier version, `manytalk-*` and `mt-*` directories may still be in yours.
- **`scripts/check.sh` runs through on Linux.** Three of its lanes failed there, in 0.11.0 and before, because of the tools
  and not of the program: `clippy` for Windows needed two targets that a Linux system seldom has, the packaging script gave
  `tar` an option that only macOS's knows, and one of the TESSERA tools' tests took the machine for a Mac. A fourth step, the
  comparison of `THIRD-PARTY-NOTICES.txt`, compared nothing. At its end the check now lists what the system can't run.

- **A host that runs a process in very long quanta no longer reserves room for all of their steps** (ADR-003's amendment "the
  bound of a process's stacks"). `Interpreter::run_for` with a budget of 2^32 steps asked the system for 640 GiB as soon as
  the process had a deep recursion, and where the system refused, the process got a `ResourceExhausted` with hardly any memory
  used. Now such a quantum ends after 8,192 steps with a yield. The program `manytalk` has no quantum that long.

- **A change journal that could not be read to its end says so** (ADR-035 J.3). A start that finds a line that it doesn't know sets it aside
  with all that follow, and no rewind and no replay offers them. Only standard error said that. Now the first reply does, and
  `image_info`'s `journal` has `linesSetAside` and `setAsideIn`.

### Known limits

The limits of 0.11.0 below hold here too, but for these two:

- **An answer plan can resume a `ZeroDivide`** (see "Changed"). It cannot resume a `MessageNotUnderstood`: a plan and a
  supervised child see `#resume` only where the class's escape schema declares a resumption value, and of ManyTalk's own
  classes `ZeroDivide` alone does. `AnswerPlan on: MessageNotUnderstood choose: #resume with: { 0 }` is accepted and never
  applies. Offer a restart around the expression, `[ item price ] withRestart: #useValue offering: { #value -> #scalar }
  do: [ :value | value ]`, and choose that. A handler in the process itself resumes it as before.
- **A `Fraction` divided by zero can be resumed** (see "Fixed").

One belongs to the changed class layouts:

- **One save changes one class.** To move a variable to the class above, with what the objects hold in it, use `Behavior primReshape:`, which
  takes several classes at once.

Two more are new, and concern a unit that is handed over (see "Fixed"):

- **A variable of a loop's body, or of the block of an `ifTrue:`, holds its object until the method returns** or the variable gets
  another one, if the compiler has merged the block into the method. So a send after the loop can be refused because of it.
  Assign `nil` at the end of the block, or build the unit in a method of its own.
- **A message with a unit can take longer the more its sender holds.** As a rule only the region is looked through. Everything that
  the sender holds is looked through as well if an object lies in the region that may not go along, if a collection has come
  since the region was filled, or if children or a transaction have allocated in it. So make helpers that refer to the sender's
  own objects outside `allocateDuring:`. A future or a callback that ends with its unit has no such cost.
  Of a unit that had another owner before, an object that may not go along asks for more: everything that all processes and
  actors hold is looked through, and they stand still meanwhile.

One more was there before. It concerns tests:

- **An error is lost where a cleanup block fails after it** (§5.4). Of `[ Error signal: 'no ink' ] ensure: [ tests new fail:
  'not tidy' ]` the failure of the cleanup block alone is left. In a child of a test, and under `manytalk test` in the
  test itself, the test fails with `not tidy`, and nothing says that there was an error. Assert after the `ensure:`, not in its
  block.

## [0.11.3] - 2027-01-02

ManyTalk 0.11.3, the 0.11 series' third patch release (decision D286), for everybody who saves code in the browser or lets Claude Code save it. In
the versions before there were cases in which a saved method or class was gone after the next start, or stood in two files so that the project did
not start, and mostly nothing had said so. They are mended, but for one under Known limits: what is saved is in a file, and in one alone, or the save says that it
isn't. Projects with thousands of classes start, search and save in seconds. Programs run as they did, and no option and no default is another.

**Build your image again** with `manytalk build`, from the `corpus/` that comes with 0.11.3: most of the repairs are in the kernel's classes, which an
image carries. With a project, every start of the plugin's server does that by itself. The image format stays 4 and the runtime layout 16. It keeps
0.11.0's baseline (D286).

**What behaves otherwise:**

- A build warns of methods whose category names another package than their folder. Your project builds and starts as before; the next save puts such a method where its category says.
- Defining a package that would take methods from another one is refused in the browser and for Claude, and the refusal says what to do. A program may do it.
- **Before you go back to 0.11.2,** stop the server cleanly. It can't read all of the project's record that 0.11.3 keeps for the time after a crash.

### Fixed

- **What you save in the browser or what Claude saves is in a file, or a warning says that it isn't.** In these cases it was gone after the next start, or nothing started, and mostly nothing had said so:
  - A method in a category whose star names no package, `*Nowhere-x`, or under a project a package of the kernel. It is in the image alone, as before, and each save of it says so,
    with what to do. *To find what was lost:* under `mcp --project` and `serve --project --mcp` the project's record has the source, in `build/journal/journal.jsonl` and in
    `build/journal/previous/`. Search for the method's name.
  - Everything in a package whose folder has no `package.st`. Each save says so.
  - Everything in a package that an evaluation had defined: its folder got no `package.st`. It gets one now, and so do the packages that it requires. *It is still there:* define the package again with the
    browser or `define_package`, and the next start reads the folder.
  - A method that was saved in another category, and so went to another file, if the new file couldn't be written or the process ended between the two: it had been taken out of the old one already. It
    stays there now until the new file is written. A process that ends between the two leaves it in both, and the next start says where, and what to delete; with a journal it puts the files back by itself.
  - Whatever could not be written, in a read-only folder for instance. The next save of the class succeeded without it. Every save writes now what is still missing, or says it again.
  - A class whose superclass only an evaluation had defined. It had a file, and its superclass had none, so the project did not start. The superclass is written first now.
- **No save writes a method into a second file.** The tools write a method into the file that its category names. But a category can come to name another file without a save: an evaluation changes it, or
  somebody defines the package that it names, or one with a longer name, for with a package Shop-Core `*Shop-Core-accessing` is that one's and not Shop's. The next save there wrote the method into the new file as
  well, and the project did not start. So it was with a class that was removed and made again, with a package that was removed and whose folder stayed, and with files that were written by hand. Now a save looks
  where a method is before it goes into another file. The method goes over, into the new file first and then out of the old one, and the answer says which ones went. If the old file can't be written, the new one waits.
- **A new class no longer takes the file of another one whose name differs in capitals alone.** On a Mac and on Windows, where capitals in file names don't count, a class ORDER was written over `Order.class.st`:
  Order was in no file, and the project did not start. ORDER is in no file now, and the save says so: give it another name. On Linux each gets its file, and the save says that the project can't be opened on the
  others. So it is with two packages whose names differ in this way.
- **Packages whose names begin alike no longer take each other's methods.** With Shop and Shop-Core, a method in `*Shop-Core-accessing` went into the files of both, in an
  export and when the browser saved, and the next build found it twice and did not start. The longest name of a package that is there counts now, everywhere.
- **A method that you remove does not come back.** If it was in another file than its category said, it stayed there, and after the next start it was in the image again.
- **The removal of a class names every file to delete:** those with its methods in other packages too. Whoever deleted the class's own file alone had a project that did not start.
- **After a class is removed and its files are deleted as told, its name is free again.** A new class of the name was refused until the next start, with a conflict about the deleted files, and Load from
  disk and `adopt_changes` did not help. If the class had methods in files of other packages, Claude may have to ask you once whether the files may stay as they are (`checkpoint` with `accept`).
- **The removal of a package names the methods that go with its folder:** those on classes of other packages, which stay in the image until it ends.
- **An export has all methods of a class that was moved into the package that had added methods to it.** Those stand under that package's star, in its extension file,
  which the export left out.
- **A clean stop writes what earlier saves could not, or says what is missing.** The last word is on standard error, or on the page whose button stops the server. `image_info` lists it as `writesOwed`, and
  `checkpoint` names it.
- **`image_info`, `checkpoint` and a clean stop name what no start would find:** the methods whose category names no package, or one of the kernel, and what is in a folder without a
  `package.st`. The save alone had said so. What has been put right since is not named.
- **A new package that would take methods from another one is refused** in the browser and for Claude: Shop has a method in `*Shop-Core-accessing`, and you define Shop-Core. The refusal names each method
  and the category to save it in first. A program's definition goes through, and so does one of a package that you have just removed; the answer says then which methods go over.
- **A program may define its package again.** A script that defines a package at each start of `mcp` or `serve` finds it there once a class was saved into it, for it gets a `package.st` now. The same
  definition again is no refusal for a program, nor is that of a class that is there with the same methods.
- **A build says when a method's category names another package than the folder it stands in.** A method on a class of another package is in
  `*Package` or `*Package-protocol`, and with Shop and Shop-Core `*Shop-Core-accessing` names Shop-Core, the longest name of a package that is there. Where the
  category names another package, or none, the next save of the browser or of Claude left the method in no file or wrote it into a second one. `build`, `run`,
  `test`, `serve` and `mcp` warn of the first ten such methods with the category to write, and say how many more there are; `lint` names all. All go on as before.
- **Where two files define a method, the build says which one stays:** the one whose folder is that of the package that its category names. The message names both files, and the one to delete it in.
- **The start says when a package's folder has another name than the package.** What you save in the browser or what Claude saves goes into the folder of the
  package's name. Where the `package.st` lies in another one, no build read it, and it was missing after the next start without a word. `mcp --project`, `serve
  --project` and `serve --sources-dir` name the folder to rename as they start, and what was saved before is still in the other one. A second `package.st` for such
  a package is not written any more, since no build takes two packages of one name.
- **A hand edit after a crash no longer tears a change apart.** A method that is saved in another category goes from one file to another. If the process
  was killed and you edited one of the two before the next start, your file stayed and the other one was put back: the method was in both, and the project did not
  start, or it was in none. The files of one change stay together now, and the start says which change that was.
- **After a crash your files go back to the last unit together, or not at all.** If the project's record had lost what one of them was, the others went back without it,
  and nothing but a field of `image_info` said so; so it was if one could not be written. Now they all stay as they are, and standard error says which one it is and why.
  If you edit a file while that goes on, your edit is kept, where it vanished before: in the file, or beside it as `<file>.edited-1`, and the start says so.
- **What the project's record can't read at a start it keeps.** If one of its files was closed to you or on a disk that failed, the contents that it alone named
  were cleared away, and with them the way back to a unit.
- **Starts that end at once no longer use up the kept sessions.** Five of them, killed before they had served anything, replaced the four earlier sessions in the
  project's record.
- **A large project starts in seconds with `mcp` and `serve --mcp`** (ADR-035's note of 2027-01-02). The first start of one with 20,000 classes answered after
  112 s on a Mac, and now after 4. Each source file was copied into the project's record and forced to the disk by itself; now they
  are copied into one file. *If you go back to an earlier version, stop the server cleanly before.* After a crash it can't read that file and puts back only
  a part of what it should: a method that you had just moved to another category may then be in no file, and only be offered to Claude again. If it has crashed,
  start this version once more and stop it.
- **A start that takes long is not taken for hung** (ADR-035's amendment). `mcp --project` and `serve --project --mcp` watch their image and
  start it again when it hangs. The work on the files of a large project had 120 s for all of it, and now has them for each file, with 1,800 s
  in all (`work` in [the limits](docs/use/cli.md#mcp)).
- **The first question for the senders or implementors of a selector no longer takes minutes in a large program.** With 20,000 classes it took 17 s, and
  where all of them define the same selectors more than five minutes. Now it takes 1.4 s in both. The names were copied for each class that came.
- **A save into a class with many methods no longer takes the longer by the square of their number.** Under a project it took 1.5 s in a class of 1,000
  methods and 5.3 s in one of 2,000, and takes 0.2 and 0.4 now. What is written is the same.
- **An extension of a class that 2,000 packages extend, `Object` for instance, is saved in a second.** It took more than a minute, so that the image was taken for hung and started anew.
- **`manytalk test --project` chooses the tests of the right package** where one's name begins as another's.

### Known limits

- **The rule of a class-side variable reads the other ones by `value`.** In `'once Verbose := [ Level = 3 ]'`, where `Level` is declared with `once`, `local`, or `dynamic`,
  `Level` is not the value but what holds it, so that the comparison answers false, whatever the level is. Write `[ Level value = 3 ]`, or ask by a method, `[ self level = 3 ]`. It has been so in
  every version with such rules. 0.12 will read the value, and `Level value` has to become `Level` there again.
- **Methods in folders that are links, or whose names have an accent, can still come to stand in two files** when they are saved in another category. The project does not start then, and the message names both files.

## [0.11.2] - 2027-01-01

ManyTalk 0.11.2, the 0.11 series' second patch release (decision D280): 0.11.1 with four repairs: two for whoever works
with Claude Code, one of a rare fault of the runtime, and one of TESSERA. Programs run as they did, and no option and no default is another.

**Build your image again** with `manytalk build`, from the `corpus/` that comes with 0.11.2: two of the repairs are in the
kernel's classes, which an image carries. With a project, every start of the plugin's server does that by itself. The image format stays 4 and the
runtime layout 16. It keeps 0.11.0's baseline (D280).

### Fixed

- **`adopt_changes` takes nothing into the image without your yes.** The tool asks you before it takes in files that were changed
  outside ManyTalk. When Claude called it a second time with the same arguments while the question was still open, it took them in
  all the same, and the question stayed open. This was so in every version from 0.6.0 to 0.11.1. It wrote nothing to your files: what the image
  got was what stood in them, before you had agreed to it. Now a second call asks again. The other tools that ask you, and
  `checkpoint` with `accept`, did that already; each of them has a test of it now.
- **The methods that come with a new class belong to whoever wrote them.** Claude asks you before it replaces a method that you, or
  another session, wrote last. For a method that was defined together with its class, or with a new version of it, ManyTalk noted nobody,
  so another session could replace it without asking, by a tool or in an evaluation. This was so in every version from 0.6.0 to 0.11.1. Now it
  notes whoever sent the class. A class stays one entry in Changes, and one notice for a session that listens, however many methods it has.
- **What the runtime notes about the storage of a child goes with that storage** (§4.3; ADR-022). If a child of a parallel operation that had
  children itself settled, and the process that had started it ended at the same moment on another worker, the note could stay a little
  longer than the storage. Its number was then free for the storage of another process, and the late note took away what the runtime knew of
  that. By reading, a program would have got `OwnershipError` for storage of its own; no run has shown it. This was so in every version from
  0.2.0 to 0.11.1.

## [0.11.1] - 2027-01-01

ManyTalk 0.11.1, the 0.11 series' patch release (decision D275): 0.11.0 with repairs alone, cut from its tag. No option and
no default is another, and programs stay as they are, but for one case that was never safe:

**A unit of which a part is lent can't be sent to an actor.** This concerns a program only where a child of a task scope borrows a
part of a region whose `TransferUnit` is defined already, and the owner sends the unit while the child runs. The send was
accepted, and the child wrote on into what was the actor's. Now it signals `BorrowConflict`, as `TransferUnit define:` does
while something is lent, and the unit stays with its sender. Send it once the child has settled, after `scope join` for example.

**Build your image again** with `manytalk build`, from the `corpus/` that comes with 0.11.1. An image of 0.11.0 runs on as it is,
but half of the repairs are in the kernel's classes and in the browser's page, which an image carries. The image format
stays 4 and the runtime layout 16. It keeps 0.11.0's baseline (D275).

**Whoever runs a TESSERA group should update.** Stop one machine, start it again with the new version and the same files, and
go on to the next when it says that it is ready: the group answers all the while. It can go back to 0.11.0 in the same way.

### Fixed

- **A TESSERA group no longer falls silent for a home after its leading machine has changed**, which could happen on a slow
  machine or network and did not end by itself. Three rarer faults are repaired too: a power failure at a certain moment no
  longer looks like damage, the loss of a checkpoint file no longer passes to another machine, and a machine that keeps several
  homes shortens its log in time. TESSERA's own CHANGELOG, `tessera/CHANGELOG.md` in the repository, has each.
- **A unit goes to an actor only when nothing of it is lent** (§15.11.3; ADR-017's amendment). A region can be lent after its
  `TransferUnit` has been defined, and the send did not ask. See above.
- **A `Fraction` divided by zero can be resumed with any value** (§5.5.5). `[ (1/2) / 0 ] on: ZeroDivide do: [ :e | e
  resume: 5 ]` signalled `MessageNotUnderstood: reduced`, and `e dividend` was 1. The expression answers 5 now, and the
  dividend is `(1/2)`. The same goes for a division by a `Fraction` that is zero and for its `reciprocal`, and
  `0s2 raisedTo: -1` can be resumed with a value that is no number.
- **`serve --parallel` and `mcp --parallel --web-port` hold their port to its rule** (ADR-011's amendment; ADR-035 C.5). A
  connection reaches the image only once it has sent a request, and a fixed number of others may wait. With `--parallel` or
  `--workers` the port was often open before that rule was set. Then a local program that connected many times and sent
  nothing took the server's file descriptors, and the browser got no answer any more.
- **`Transcript cr` ends the line in the browser too.** The transcript in the page ran the lines together; the terminal
  showed them right. And what is selected in the page has colours that can be read, also on a dark page and while the
  keyboard is elsewhere.
- **A reloaded page shows the end of its evaluation however fast it comes.** When the evaluation ended just as the page
  loaded, its result or its error could arrive before the workspace was there, which then went on saying "Evaluating".
  And where the outcome was lost with the connection, the page waited for it for ever and evaluated nothing more. It says
  so now.
- **The browser keeps the warnings of a saved or removed method.** They were gone as soon as they came, since the page shows
  the method again after the save. Among them is that a file was not written, with `--project` or `--sources-dir`: the
  page said `Saved`, and the change was in the image alone.
- **The description of a failure says what failed in a parallel operation that is one of its causes** (§19.11.9; ADR-011's
  amendment). When a parallel collection fails in the body of a scope, the scope's failure is caused by the collection's. In
  the outcome of a process, and after a transaction, the description of that cause had empty `causes`, and `isTruncated`
  was false. Now `[ TaskScope run: [ :scope | #(1 2) parallelCollect: [ :i | Error signal: 'no ink' ] ] ] future awaitOutcome
  failureDescription causes first causes` has the failures of the collection's children. Together with those of the
  outermost failure they are at most sixteen, and a description that lacks some says so. `isTruncated` is also true now where
  a failure of the operation itself is left out, and in what `FailureDescription of:` answers for a failure with children,
  which it leaves out.
- **`manytalk run` loses no output beside processes that go on** (ADR-011's amendment). With `--parallel`, a program whose
  evaluation ended while other processes never did could lose the last lines of its Transcript, with exit status 0, when
  their reader was slow. A large result could be printed as `an Array`, without `--parallel` too. And with `--parallel`
  other processes could still write after the result; they stop before it now, as they always did without it. A
  large result takes longer to print beside many processes that never end, since it is printed whole now.
- **`tearDown` hides no error and no failed assertion of its test.** When a test had ended by an error and its `tearDown` then
  failed an assertion, `manytalk test`, `run_tests` and `TestRunner` counted a failure, and where `tearDown` skipped, a skip,
  also after a failed assertion. Now the error counts, or the failure, and the message names both: `Error: no ink; in
  tearDown: failed assertion: …`. So a run whose
  `tearDown` skipped after an error can end with exit status 1 where it ended with 0: it had hidden the error.
- **`TestResult >> runCase:` counts a test once.** A test whose `tearDown` failed after it, or whose assertion failed in the body
  of a scope while a child of the scope failed too, was counted as two.

## [0.11.0] - 2026-12-31

ManyTalk 0.11.0 brings **TESSERA**, persistent objects that several machines keep together, as an experiment in the
repository, and what a program needs for such a thing: secured connections to other machines, files of its own and runs
without an end. An owner can lend **parts** of a shared collection instead of the whole. And a long list of faults and limits
of 0.10 is gone, those of 0.10.2's repairs that went only halfway among them.

**Rebuild your images.** The image format is 4 and the runtime layout 16. An image of 0.10 is
refused with the command to run, `manytalk build`; and 0.10 refuses an image of this version.

For macOS on Apple Silicon and Windows 11 on x86_64. Built with rustc 1.100.1 (20ddd0171 2026-11-25) on both
platforms; the archives `manytalk-0.11.0-macos-arm64.tar.gz` and `manytalk-0.11.0-windows-x86_64.zip`, which
replace 0.10.2's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `CREDITS.md`, `THIRD-PARTY-NOTICES.txt` and the documents, each with
its SHA-256 beside it.

### What to change in a program of 0.10

What a point calls *without an error* gives another result and says nothing, so look for that first:

1. **Rebuild your images, from the `corpus/` that comes with 0.11.** *With an error:* every command refuses an image
   of 0.10 and names the remedy, `manytalk build`. A `corpus/` of 0.10 is refused too ("the kernel's sources in …
   belong to another version of ManyTalk"). A command takes the one in the working directory first, so remove an old
   one there, or name the new one.
2. **A transaction lost to an exception that nobody handles signals `TransactionFailure`; it answered nil.** For
   example `Transaction atomic: [ [ Warning signal: 'low' ] on: Warning do: [ :w | w pass ]. 5 ]`. *Without an error:*
   an `on: Error do:` around it runs now, and a cancelled task whose cleanup loses a transaction ends as failed. *With
   an error:* otherwise the process ends. To keep what was written, handle the exception inside: `w resume: nil`
   instead of `w pass`. The `Warning` is not shown then, and nobody outside is asked. `w signal` shows it and keeps the
   transaction as well. To go on without the transaction:
   `[ Transaction atomic: [ … ] ] on: TransactionFailure do: [ :e | e return: nil ]`.
3. **What a handler block signals no longer reaches the handlers that its exception has passed over.** *Without an
   error:* `[ [ KeyNotFound signal ] on: Warning do: [ :w | w resume: #yes ] ] on: KeyNotFound do: [ :e | e return:
   (Warning signal: 'take the default?') ]` answered `#yes` and answers nil. *With an error:* an inner
   `on: ZeroDivide do:` no longer takes a `1 / 0` of the block. Put the inner handler around the whole, or into the
   block: `do: [ :e | [ 1 / 0 ] on: ZeroDivide do: [ :other | 0 ] ]`. Into the block does not help for what a default
   action signals; that is the next point.
4. **What a default action signals after `pass` asks the handlers from the first signal on.** Let `Asking` be an
   exception of yours with the default action `(Notification signal: 'which?') ifNil: [ #default ]`. *Without an
   error:* `[ Asking signal ] on: Asking do: [ :e | [ e pass ] on: Notification do: [ :q | q resume: #answered ] ]`
   answered `#answered` and answers `#default`. And an outermost `on: Exception do: [ :e | log add: e messageText.
   e pass ]` logs `'which?'` too, where it logged the `Asking` alone. *With an error:* an `on: Error do:` around the
   `pass` no longer takes an `Error` of the default action. Put the handler around the whole expression:
   `[ [ Asking signal ] on: Asking do: [ :e | e pass ] ] on: Notification do: [ :q | q resume: #answered ]`.
5. **When a handler leaves a `TaskScope run:` whose body is failing, its first exit counts.** *Without an error:*
   `[ TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ Warning signal ] ] ] on: Warning do: [ :w |
   [ ^ #first ] ensure: [ ^ #second ] ]` answered `#second` and answers `#first`. And a restart that leaves two failing
   scopes, one within a cleanup block of the other, is no longer lost to a `^`
   between them that cannot be performed; until now the outer `ScopeFailure` came. Put the value that you mean into the
   first exit.
6. **`target` and `parts` of a footprint answer only whoever may have the object now.** *Without an error:* after
   `region unregister: range` they are nil, where they still gave the object. Keep the object itself. *With an
   error:* `[ footprint target at: 1 ] future value` is an `OwnershipError`. Pass `control readOnly` to the child, or
   the object of a shared region, `[ table at: 1 ] future value`.

Rarer, and *without an error* too:

- Registering a range beside one that is lent, objects that children have built, or the members of an unregistered
  subregion is accepted, and descriptors of an owned region's ranges, subregions and unions cross to a child. All of
  this was refused.
- The runtime signals its own class, also after `Smalltalk at: #InvalidPriority put: MyError`. Give yours another name.
- `failures first messageText` is nil if a child signals an exception that lies in borrowed storage and returns the
  loan in its cleanup. Signal an exception of the child's own.
- `lapsedOffer summary messageText` is the text at the signal, and not what a cleanup block has made of it.

These now signal an error, or another one than before: registering a range that is lent at the time
(`BorrowConflict`, was `InvalidFootprint`; name both), `whenUnreachableDo:` (`CapabilityUnavailable`, was
`MessageNotUnderstood`), `asSafeCallable` and `future` of a block in the storage of a returned lease
(`OwnershipError`; make the safe callable before the return), a store into a union's Array by reflection
(`ImmutableError`), and `pass` or `outer` out of a transaction once the handler's signal has ended
(`TransactionFailure`, was `CannotReturn`), and a recursion deeper than a process's stack may be, some millions
of calls (`ResourceExhausted`, in 0.10.2 already; write a loop with a collection of its own). Each has its entry below.
`manytalk build` refuses an application that adds `whenUnreachableDo:` to `Object`, or a variable `bodyFailure` to a subclass of `StructuredFailure` (such as
`ScopeFailure`, `CollectionFailure` and `ReductionFailure`), since the kernel has them now: rename yours.

### TESSERA: remote objects

- **Persistent objects that live in one place and are used from many: TESSERA**
  (`tessera/README.md`; the [specification](spec/TESSERA_foundation_specification.md),
  version 1.6). Objects are grouped into homes. Each home has one serial history, which a replicated log
  keeps on three machines. A request runs at most once under its key, whatever is lost or tried again, and
  an answer says honestly what is known. Phases 0a to 0c are claimed in three
  conformance reports (`tessera/docs/conformance-0b.md`), under a profile (`tessera/docs/profile.md`) that
  states every difference from the specification. Machines prove who they are, and everything between them
  goes over TLS 1.3 with keys that stand up to quantum computers.
- **It is an application project in this repository**, `tessera/`, built over the kernel with `--project`.
  A kernel image holds none of its classes. The release archive holds TESSERA's specification and design
  record, and `manytalk` the parts under the hood, but not the project itself: that is in ManyTalk's
  repository on GitHub, in the directory `tessera/` under the release's tag. Its README
  (`tessera/README.md`) tells how to install it, the first steps and which guides there are; its changelog
  (`tessera/CHANGELOG.md`) how it came about, and its roadmap (`tessera/ROADMAP.md`) what is left. A Claude
  Code plugin of its own, `tessera`, stands beside `manytalk`.

What it needed under the hood is part of ManyTalk (the design record
[ADR-T01](docs/maintain/adr/ADR-T01-tessera-remote-objects.md), whose table F names each item). It brings new classes
into the kernel: `RemoteObject`, `RemoteStandIn`, `RemoteRouteMissing`, `DeepCopyRefused`, `CleanBlockError`,
`LocalDeepCopies`, `RemoteDeepCopies`, `RemoteLevel1Copies`, `RemoteCopyPlaceholder`, `Sha384`, `SystemData`,
`SystemDataError`, `SystemTrust` and `SystemTrustError`, and the classes of their tests. An application's class
with one of these names is refused when its image is built: give it another name.

- **`RemoteObject`, a third root under `Object`** beside `ValueObject` and `IdentityObject` (§1; H1). Its
  instances are identity objects of their home. Anywhere else a remote object is a *stand-in*: a small
  immutable object of the same class that knows the object's identity and goes to any process, as an
  `ActorReference` does. A stand-in answers a few messages itself (`class`, `isNil`, `printString`, `hash`,
  `==` and their kin), and every other one goes to its class as `remoteForward:arguments:to:`. With a stand-in
  on either side `=` is `==` (§1.12): two stand-ins are equal when they name the same object. The `=` and
  `hash` of a class decide within the home alone, so two objects with the same content can be `=` there,
  and a `Set` outside holds both. To compare by content from outside, give the class a selector of its own.
  Whoever makes a reference with `RemoteStandIn class >> for:oid:timeline:` gets what the class makes of the
  new stand-in (`RemoteObject class >> objectOfStandIn:`, H15): the stand-in, or at the object's home the
  object itself.
- **What a message to a remote object may carry, and its answer** (§1.12; F-34.3-903): values, stand-ins, and an
  `Array` of such, in one another as deep as the encoding of a home allows. An `Array` arrives as a copy, and one
  that stands in two places as two. As an argument it is read-only at the home, a store into it is refused, and
  `Array withAll:` makes one to write into. As an answer it is yours to change, which changes nothing at the
  home. Anything else is refused, an instance of a subclass of `Array` and an `Array` that holds itself among it.
- **`deepCopy` where remote objects are reached** (T53 to T57; D174, D180). A stand-in's `deepCopy` and
  `level1Copy` go to its class. A local deep copy that meets a stand-in copies a deeply immutable remote
  object in and refuses another with `DeepCopyRefused`, which says why and whether to try again;
  `deepCopyIfRefused:` answers a block instead. A graph without stand-ins is copied as before.
- **Transactions tell what they did, and take a limit.** `Transaction writtenObjects` answers the objects
  that the running attempt has written (H2), and `recordReads` with `readObjects` those that it has read
  (H14). `stepLimit:during:` ends a transaction that takes more steps than it may, with a
  `TransactionFailure` whose reason is `#stepLimit` (H3); the holder of a key can pause such a limit and
  charge it (`stepLimit:key:during:`, `uncounted:key:`, `chargeSteps:key:`). Private
  messages for TESSERA's home let one number or byte string outlive the end at such a limit (H16), and give a
  remote object the identity hash of its ID from its allocation on (H17).
- **Blocks that can travel** (H10). `BlockClosure >> cleanParts` takes a block apart that depends on nothing
  but the values it has captured, and `CompiledMethod >> cleanBlockAt:copying:` makes an equal one,
  also in another actor.
- **Bytes.** `Float >> ieeeBytes` and `Float class >> fromIeeeBytes:` (H9); `Sha384 class >> digest:` and
  `hexDigest:` (H6); `ByteBuffer >> replaceFrom:to:with:startingAt:` and `ByteArray >> copyFrom:to:` in one
  step: a mebibyte takes less than a millisecond, where the loops took 0.5 and 2.2 seconds (H11).
- **`manytalk run` for programs that stay up** (H12; [docs/cli.md](docs/use/cli.md#a-long-running-process)).
  `--no-step-limit` lets an evaluation run until it answers or is stopped, and `--build-dir` gives each
  process an image file of its own.
- **Files of its own for a process** (H5): `run --data-dir <dir>` grants one directory, and `SystemData`
  appends with sync, reads ranges, lists, replaces and truncates in it. One process holds a directory at a
  time, and no link leads out of it.
- **Connections out, and to other machines** (H4, H7, H8; ADR-008). `NetSocket class >>
  connectToPort:timeoutMillis:` reaches the ports that `run --connect` names. `--listen` and `--connect`
  take literal addresses beyond loopback too, and nothing passes there before the connection is
  secured. One wait serves up to 1,200 connections (`readyAmong:timeoutMillis:`). `serve` and `mcp`
  stay on loopback.
- **Signatures and TLS** (H8; ADR-007). `SystemTrust` signs and checks with ML-DSA-65 beside Ed25519, and
  with SLH-DSA; `NetSocket >> secureAs:` carries a connection over TLS 1.3 with a hybrid exchange of keys.
  Private keys are files that `run --keys-dir` and `--secrets-dir` grant, and an image names them without
  seeing them. This brings the first third-party crates into the shipped program, all in pure Rust and in
  the crate `mt-trust` alone; [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) lists them.
- **`SystemClock class >> continuousMicros`** (H13): microseconds since the machine's start on a clock that
  goes on while it sleeps.

### Performance

With the JIT on, 0.11.0 held its two ratified checks on the release machine. Each compares an inline sequential arithmetic loop
with a `parallelCollect:` operation of the same arithmetic on 15 workers: pieces of 10 µs ran 10.11 times as fast as the loop
(at least 8), and pieces of 100 µs inside one transaction 8.82 times (7). Pieces of 10 µs inside one transaction ran 3.84 times
as fast (at least 2.5; D263). 0.10.2 read 10.08, 8.66 and 3.70 in the same night.

- **As fast as 0.10.2:** ordinary programs with the JIT on, though every send now asks whether its receiver is a remote object:
  sends and small whole programs stand at 1.00 of its time, `perform:` at 1.03. Interpreted programs take 1 to 3 % longer.
- **Slower:** a program starts 4 ms later (1.09 times), for the kernel has grown. A signal under a hundred handlers that each
  signal a new error takes 1.23 times as long, under a thousand 1.41 times, and what a default action signals after many
  handlers have passed 2.2 to 4.4 times. A method whose blocks nest deeper than 64 levels compiles 5.4 times as slowly in
  `manytalk build` (0.09 ms more for each) and 1.27 times in the image.
- **Faster:** copying bytes (64 KiB in 0.05 ms, not 32), unions of ranges (1,000 formed, lent and returned in 0.38 of the time),
  equality of values (0.82), arithmetic with Floats (0.81), and an interpreted loop on several workers, which could take up to 1.6
  times as long in 0.10.

`RESULTS.md` has all readings (D262, D263).

### Added

- **[CREDITS.md](CREDITS.md)** names the research, the software and the earlier work of others that ManyTalk stands on, and the
  [README](README.md) is written anew for whoever sees ManyTalk for the first time. Installing, the releases and the list of the
  documents have pages of their own.
- **The slots of a `SharedStorage` are registered in ranges** (§4.14.1, §4.13.3, §4.13.5; F-34.3-853;
  ADR-018's amendment). `control registerDisjointRanges: #( #(1 4) #(5 4) )` registers all of the
  ranges or none and answers a descriptor for each. `registerRangeFrom:length:` registers one,
  `unregister:` ends a registration, `registeredFootprints` lists the valid ones. Only the manager of
  the storage may do this, and not inside a transaction. A range's descriptor tells its first slot and
  its length. It has no region and no target, and nothing in it leads a program to the storage.
- **A part of a `SharedStorage` is lent** (§4.14.1, §4.15, §4.16.3; F-34.3-434, F-34.3-854 to F-34.3-858;
  ADR-018's amendment on the loans of a part). Each invocation gets a slot of its own:

  ```smalltalk
  control := SharedStorage managedSize: 3 initial: 0.
  storage := control readWrite.
  slots := control registerDisjointRanges: #( #(1 1) #(2 1) ).
  #(1 2) parallelDo: [ :i | storage at: i put: i ] under: (BorrowRequest exclusiveEach: slots).
  ```

  Until the first invocation has ended, slot 1 belongs to it alone: `storage at: 1` is `AccessSuspended`
  for the second and for everybody else. Slot 3 stays everybody's, and an access to it waits for no
  lock. The holder of an exclusive loan that permits it (`delegation: #partition`) lends a range on
  and gets it back. A waiting access waits for the loans of its own slot alone. `FootprintDescriptor
  unionOf:` takes ranges of one storage. Before, only the whole storage could be lent.

  The same plan works inside a transaction (§16.6, §20.13). There slot 2 is an `OwnershipError` for the
  first invocation, since the second one has it, and the second one reads what the first has written. An
  access from outside waits for the loan of its own slot, and goes on at once at any other slot.

  A transaction that has written one slot of a storage begins again when another slot of it is lent to a
  child, or given back, before it commits. It completes all the same: whoever keeps lending waits in the
  end (§16.8). A loan inside another transaction does not make it begin again.
- **An owner lends in parts what its children have built** (§4.13.2, §4.13.3; F-34.3-863, F-34.3-864;
  ADR-018's amendment). `registerSubregionContaining:` takes objects that were allocated under an
  allocation lease: those of several children, of a grandchild and of a parallel collection, beside the
  owner's own.

  ```smalltalk
  nodes := region allocateDuring: [ #(1 2 3 4) parallelCollect: [ :i | Array with: i ] ].
  left := region registerSubregionContaining: { nodes at: 1. nodes at: 2 }.
  ```

  The second line was `InvalidFootprint` until now, although the nodes are the region's: only what the
  owner had allocated itself could be named. While a lease covers one of the objects the registration
  signals `BorrowConflict` and changes nothing; it is accepted once the outermost lease over the object
  has returned, so after the join, or after the child's `lease return`.
- **The members of an unregistered subregion can be registered anew** (§4.13.2, §4.13.5; F-34.3-867,
  F-34.3-868; ADR-018's amendment on the members of an ended registration). A program divides its data anew
  for each phase:

  ```smalltalk
  parts := { region registerSubregionContaining: { a. b }. region registerSubregionContaining: { c. d } }.
  "lend each to a child, and join"
  parts do: [ :each | region unregister: each ].
  parts := { region registerSubregionContaining: { a. c }. region registerSubregionContaining: { b. d } }.
  ```

  The last line was `InvalidFootprint`: an object could join one subregion only. The new subregions have new
  descriptors, and the old ones stay invalid. A range registered within a member stays registered through
  both steps. While it is lent, a registration that names the member is `BorrowConflict`. The Foundation makes
  a subregion within a subregion an optional capability (§4.13.1), and ManyTalk leaves it out: a member of a
  subregion that is still registered is `InvalidFootprint` as before. The work of a phase does
  not grow with the number of phases before it: of an ended subregion whose members have all been registered
  anew the runtime keeps no more than a number, one of 2³². The numbers come back when the region's owner has
  ended, those of a shared region when the program ends.
- **A `ScopeFailure` describes the failure of its body: `bodyFailure`** (§10.8, §19.12.11; ADR-041 H.4). It is a
  `FailureDescription` with the offer that the body made, like those of failed children in `failures`:

  ```smalltalk
  [ TaskScope run: work ]
      on: ScopeFailure
      do: [ :failure |
          failure return: (TaskScope
              run: work
              answering: (failure bodyFailure lapsedOffer planChoosing: #skip)) ]
  ```

  `failure cause` is the exception itself, as before. Use `bodyFailure` for what is to work in every case. A cleanup
  block can return the storage that the exception lies in, and then `failure cause lapsedOffer` signals
  `OwnershipError`. And if the exception is signaled again, its own offer is gone, while `bodyFailure` keeps it. The
  outcome of a child that ends with the `ScopeFailure` has the description, too, where the exception may not be read;
  before, cause and offer were both missing. Everywhere else the outcome tells the offer of its own scope now, and no
  longer that of a scope which the same exception has ended later. `isBodyFailureOmitted` says that there was no memory for the description.
  `StructuredFailure` has one more instance variable for it.
- **`Object >> whenUnreachableDo:`, which refuses** (§28.4; R-21.1-11). The Foundation's revision of 2026-12-26
  makes finalizers, code that runs once nothing reaches an object any more, an optional capability.
  ManyTalk leaves them out, as before. The registration signals `CapabilityUnavailable` now, for every
  receiver and argument, inside a transaction and outside one; it was a `MessageNotUnderstood`. Nothing is
  registered. **What to write instead**: `[ … ] ensure: [ aResource close ]`, or an actor that owns the
  resource and is terminated. `StagedConformance current` lists finalizers under `leftOut` and no longer
  under `deviations`. Weak references stay required of every implementation.
- **The specification says what becomes of an actor that nobody refers to any more** (the Foundation's
  revision of 2026-12-26: §4.12.4, "Collection of actors", with §§4.17.4, 15.7, 15.8, 15.12.2, 16.9.3, 16.9.8,
  28.4, 28.7.2, 29, 33.1 and 36). ManyTalk behaves as before: a collection takes an idle actor to which
  nothing holds a reference or a control handle, with everything that only it holds, and also groups that
  refer only to one another. No code runs and nothing is reported. A turn that runs or waits, and a message
  that has been accepted, keep their actor. **What to rely on**: an actor that is to be there later is kept
  by a reference, in a global binding for example, and one whose end must release something is terminated.
  So "idle actors" is no known deviation any more. `StagedConformance current paths` names the path
  `collection timing: actor collection`.
- **A programming-model example** (E-33.6-61): [an actor that is let go after one request, beside one that a
  global binding keeps](docs/understand/programming-model/61-actor-nobody-holds.md).

### Changed

- **Rebuild your images: image format 4, runtime layout 16** (ADR-005's note on it). Every command refuses an
  image of 0.10 or older and names the remedy, `manytalk build`, or `manytalk build --project <dir>` for an
  application's. 0.10 refuses an image of this version by the same number. An image brings its own
  kernel, and that of 0.10 reads the object of a footprint from a slot that is empty now: `target` would
  answer nil, without an error, where there is an object. `run`, `test`, `serve` and `mcp` also
  refuse an image of this format that has another runtime layout or bytecode version; until now they
  opened it without comparing.

  Build from the `corpus/` that came with this version. If one of 0.10 or older lies in the working
  directory, where the commands look first, they refuse it now, also under `--project`, and name the
  folder and the way out; they would have built a wrong image from it. The kernel's sources name
  their runtime layout for this, in `corpus/Kernel-Objects/runtime-layout.st`, and 0.10 refuses
  these sources because it does not know that file.
- **What a handler block signals no longer asks the handlers that were passed over** (§5.5.5; ADR-040 C). In
  `[ [ KeyNotFound signal ] on: ZeroDivide do: [ :e | 0 ] ] on: KeyNotFound do: [ :e | 1 / 0 ]` the inner handler
  took the error of the outer one, and the expression answered 0. A signal of a handler block now asks the
  handlers that the block sets up and then those around its own `on:do:`, as in standard Smalltalk, so this
  error goes further out. To handle it, write the handler into the block,
  `do: [ :e | [ 1 / 0 ] on: ZeroDivide do: [ :other | 0 ] ]`, or around the whole expression. The same holds for
  an exception that a handler signals again with `signal`, and `isNested` answers accordingly. What the default
  action of a passed exception signals asks the handlers from the first signal on, as if nobody had passed it:
  the one that did so is asked as well, and one around the `pass` is not. Where the handler has entered a task
  scope and passes the exception in its body, an `Error` that the default action signals and does not handle itself
  fails that body, and an `on: ScopeFailure do:` around the scope gets the failure, as before (F-34.3-886). Only
  where the exception has left a transaction in the body first, a handler in the body around that transaction takes
  the `Error`. Unchanged: a cleanup block that runs
  as the handler leaves asks the handlers around itself; restarts are seen from the signal point; and where the
  handler lies outside a task scope whose body has signalled, an error of its block still fails that scope.
- **A transaction that is lost no longer passes for one that has answered nil** (§18.1, §18.2; ADR-019 L.1,
  L.6). An exception leaves the transaction, nobody outside handles it, and its default action returns. Up to
  0.10.2 `atomic:` answered the value of that action, and the program went on without what the transaction had
  written. Now the expression signals `TransactionFailure`. For `Exception new signal`, and for a class of your
  own without an escape schema, its `tag` is the name of the class, its `reason` is `#descriptive`, and it has no
  `cause`. An exception that leaves the transaction as itself, such as a `Warning`, is its `cause`, and the
  `reason` is `#defaultActionReturned`.

  ```smalltalk
  Transaction atomic: [ cell at: 1 put: 1. Exception new signal. 5 ]
  Transaction atomic: [ [ Warning signal: 'low' ] on: Warning do: [ :e | e pass ] ]
  Transaction atomic: [ [ MyNote signal ] on: MyNote do: [ :e | e pass ] ]    "a Notification without a schema"
  ```

  | | Up to 0.10.2 | Now |
  |---|---|---|
  | The first | nil, and the write is gone | a `TransactionFailure`; unhandled, it ends the process |
  | The second | shows the message, then nil | shows the message, then a `TransactionFailure` whose cause is the `Warning` |
  | The third | nil | a `TransactionFailure` with the tag `#MyNote`; unhandled, it ends the process |

  To go on without the transaction, say so with a handler around it:
  `[ Transaction atomic: [ … ] ] on: TransactionFailure do: [ :e | e return: nil ]`. To keep what it has
  written, handle the exception inside. In a nested transaction the default action does not run at all: the
  exception leaves the transaction around as well, and only the outermost expression fails. A handler that
  has entered a transaction and forwards its exception out of it with `pass` or `outer` meets the
  same: a handler around that transaction gets the failure. This is so even if the signal that the
  forwarding handler was handling has ended in the meantime; until now that was `CannotReturn`. A
  cancelled task whose cleanup block loses a transaction so fails with it, as after any other error
  there; it ended as cancelled. Unchanged: an exception whose default action ends the process, such
  as `ZeroDivide`, ends it under its own name, and a `Warning` that nobody forwards stays in the
  transaction.
- **Where a handler or a restart takes a task scope out of a failure, a later `^` no longer changes that**
  (§10.8; ADR-003's amendment of 2026-12-25). The body of the scope is failing, and a handler outside takes a
  signal of its cleanup block and leaves, by `^`, `return:` or a restart. A cleanup block that this transfer runs
  within the scope may have a `^` of its own. It is dropped, and the transfer goes on, in more
  places than before:

  ```smalltalk
  [ TaskScope run: [ :scope | [ ZeroDivide signal ] ensure: [ Warning signal ] ] ]
      on: Warning
      do: [ :e | [ ^ #first ] ensure: [ ^ #second ] ]
  ```

  In a cleanup block of the handler itself: this answered `#second` up to 0.10.2 and answers `#first` now, also where
  a further handler, set up within that cleanup block, has the `^` (F-34.3-885). If the
  other value is meant, put it into the handler's own `^`. So it is in a cleanup block of a handler that has
  passed the signal on to that one with `pass` or `outer`. And in a cleanup block within a further
  `TaskScope run:` that the cleanup block of the body has opened: there the handler's transfer was lost, and
  the `ScopeFailure` came. And between two failing bodies, the inner scope in a cleanup block of the outer one
  (F-34.3-870): a restart leaves both, and a handler within that cleanup block takes a signal of the inner body
  and has a `^` that would leave the block. 0.10.2 dropped the `^` and the restart with it, and the
  outer body's `ScopeFailure` came. The restart goes on now, and its block is evaluated. Unchanged:
  where no body is failing, and once the scope has been left, the later `^` replaces the earlier
  exit; a `^` that stays in a method which the cleanup block calls is performed; and so is the `^`
  of a handler outside the cleanup block that takes a signal of it.
- **What is lent beside a range no longer keeps it from being registered** (§4.13.3; ADR-018's
  amendment). A range of an object is `BorrowConflict` when a live borrow covers one of its own slots,
  and only then; a loan of another range of the object refused it before. The borrow is now the reason
  before an overlap with a registered range, which is `InvalidFootprint`. **What to change:** a program
  that finds out by `InvalidFootprint` that a range is registered already gets `BorrowConflict` while that
  range is lent, so its handler names both:

  ```smalltalk
  [ region registerRangeOf: table from: 1 length: 4 ]
      on: InvalidFootprint, BorrowConflict      "until now: on: InvalidFootprint"
      do: [ :e | e return: nil ]
  ```
- **The descriptor of a footprint grants nothing, and crosses every boundary** (§4.11.2, §7.5, §19.12.3;
  ADR-018's amendment on what a descriptor holds). The descriptors of ranges, subregions and unions can
  be captured by a child, answered by a future and stored in shared storage; they were a
  `BoundaryViolation`. A child lends on the union that it was lent as it is. `target` and `parts` answer
  the owner, the manager, and whoever has a live loan of the footprint. For everybody else they are an
  `OwnershipError`, but for the `parts` of a union, which are descriptors themselves. The Array in a
  union is read-only now: storing into it by reflection is an `ImmutableError`. **Two kinds of
  programs change:**

  - Whoever had the footprint of a whole `SharedStorage` could read the storage by its `target`. Pass a
    reference instead:

    ```smalltalk
    reader := control readOnly.
    [ reader at: 1 ] future value.          "until now: [ footprint target at: 1 ] future value"
    ```

  - Whoever had the footprint of a range in a `SharedRegion` got the object by its `target`, and with it every
    slot. Pass the object itself, which may cross:

    ```smalltalk
    [ table at: 1 ] future value.           "until now: [ range target at: 1 ] future value"
    ```

  When a registration has ended, by `unregister:`, by a `basicResize:` that cuts the range, with its
  owner, or with the session whose image is opened, `target` and the members of a subregion are nil, and
  whoever still has the descriptor keeps nothing alive by it. Reflection no longer finds them in the
  instance variables of that name.

  The summary of a lapsed offer keeps the descriptor of every registered footprint now (ADR-041 H.2), not
  only that of a whole region; 0.10.0 names this as a known deviation.
- **`evaluate`, `inspect` and the browser's workspace tell an Integer of more than 100,000 digits by their number**, "an
  Integer of about 1,204,120 digits", instead of printing it, which can take hours. `printString` is unchanged, and so
  is the text of a collection that holds such an Integer.
- **The release gate runs the tests of its soaks side by side** where a machine has the processors, one session for every 16
  (`tools/machine.py soak-jobs`; `manytalk test --jobs`), every test over every seed as before.
  The soaks with injected faults have the time for each test that the others have.

### Fixed

- **The pages for readers say what 0.11 does.** They were read whole against the program (D264).
  [What is different](docs/understand/what-is-different.md) and the glossary name the third kind of object, `RemoteObject`. The
  guides from which Claude learns ManyTalk know restarts, answer plans, supervised children, the parts of a shared storage that
  can be lent, and what becomes of a transaction that a handler leaves; until now Claude was told that a future takes
  no answer plan. Numbers, lists and "not built yet" are put right in
  [Getting started](docs/learn/getting-started.md), [Security](SECURITY.md), [Web tools](docs/use/web-tools.md),
  [Claude Code](docs/use/claude-code.md) and the overviews.
- **With `--level0`, a program could end with "unexpected object layout: oop without a class"** (ADR-022's
  amendment), very rarely and only on several workers. A send that ran ahead on another worker, and that was no longer
  wanted just as it ended, could clear the result of the next such send, and the program went on with no object at all
  in its place. The switch is an experiment and off by default. The fault was there since 0.2.0; the
  checks of this release found it.
- **On macOS the memory of a deep recursion goes back to the system** (§27.6.1; ADR-003's amendment), once its process
  has left it or has ended. 0.10.2 keeps it for the next deep recursion: about 1 GB after one that has reached the
  limit, and after several at once about as much as ran at the same time. Here some 80 MB are left after 24 of them.
  The most that one takes meanwhile is about a tenth more than in 0.10.2.
- **Source text that nests deeply no longer ends the whole system** (§28.3; ADR-004's amendment). Some thousand
  strings joined with `,` in one expression, or as many parentheses, blocks or literal arrays one in another,
  overflowed the stack of the thread that compiled them, and with it every process and every open workspace was gone:
  from about 550 levels on a worker, and from about 2,200 on the main thread, a chain of messages from 2,400 and
  10,000. It took one `Compiler evaluate:`, from a page or over MCP too. Now such a source compiles and runs. More
  than 32,768 levels, or 4,096 blocks one in another, is a `CompilationError` with its position, "nested too deep",
  and a compile error of `manytalk build`; both are more than any stack held before. "Too many captured variables" is
  one too: the blocks of a method capture at most 1,048,576 together, each variable counted in every block that
  captures it, for half a megabyte of source could take 12 GB. That refuses methods that 0.10.2 compiled: more than
  1,448 blocks one in another whose innermost uses an argument of each, or fewer blocks with many arguments each. A
  `MethodModel` whose literals nest compiles as well, and `disassembly` shows it; one that shares its parts so often
  that they would fill the memory written out is refused. A header in a source file nests at most 256 arrays and
  dictionaries. A save in the running image is held to the same bounds, with the same error, so that the project still
  builds.
- **Find references sees blocks of any depth.** A class or a global that is read more than 64 blocks deep in a method
  was not found there, and nothing said so.
- **A number with very many digits holds up the others for a much shorter time** when it is compiled, saved or
  shown by `disassembly`. Each of its digits went through the whole number, in one primitive that no cancellation
  interrupts and that a garbage collection waits for. A save or a `disassembly` with 40,000 digits took nearly two
  seconds, a million would have taken a good quarter of an hour. Now nine digits are taken at a time, and a save takes
  them without arithmetic. A scaled decimal such as `123…9.5s2` took longer still. In 0.10.2 and before.
- **A method with a very long name and very many blocks no longer takes all memory.** The compiler kept the selector and
  the name of the class in every block, and the name of a variable in every block that captures it. A selector of
  100,000 letters over 16,000 empty blocks, 148 KB of source, took 1.9 GB, and a megabyte of source could take 80. Names
  of more than 64 bytes that the code keeps take 32 MiB together at most now. Beyond that a save and `Compiler evaluate:`
  signal a `CompilationError`, and `manytalk build` a compile error: "names too long", with the position. The save
  refused such a method already, in other words and without a position. A name of up to 64 bytes is not counted, and the
  corpus' own method with the most long names keeps one kilobyte of them. In 0.10.2 and before.
- **A loop without an end can be returned or assigned in a block,** as in `[ ^ [ self serve ] repeat ]` or
  `on: Error do: [ :e | answer := [ e retry ] repeat ]`. Until now both compilers refused the method with an internal
  error, "generated code failed verification". At a method's top level it compiled. `answer` is declared `var` here, as
  for every assignment within a block; without it the usual error says so now. In 0.10.2 and before.
- **`disassembly` of very many blocks one in another no longer takes gigabytes.** Each line was indented by the depth of
  its block: 4,000 blocks with 10,000 sends in the innermost, 66 KB of source, made 370 MB of text. Now a line is indented
  by at most 40 levels, and a deeper one names its own level behind them, `[41] code`. Up to 40 levels the text is letter
  for letter what it was. In 0.10.2 and before.
- **The names in a method are names** (§28.3). `disassembly` writes them as they are, so one with white space, a control
  character or one of `( ) ; ' < >` made its text ambiguous. In a source only a `primitive:` pragma can have such a one,
  behind `primitive:`, `module:` or `error:`; it is a compile error at the pragma now, from the build and from a save. And
  a method that is assembled from a `MethodModel` is refused with a `CompilationError` if the name of a temporary, a
  captured variable, a binding, a primitive or a pragma is empty or has such a character; a binary pragma may have `<` and
  `>`. In 0.10.2 and before.
- **A `CapturePlan` in a `MethodModel` keeps what it says or is refused.** One with an answer plan or with supervision was
  assembled without either. No compiler makes one. In 0.10.0 to 0.10.2.
- **Loops one in another compile in time.** The compiler, and the one in the image, looked through the body of an
  inlined loop two or three times, and at each level again: 20 loops with a temporary each took 12 seconds, two more
  took a minute and a half, and collections waited as long. Now 1,000 take a tenth of a second. And a save in the
  running image compared every variable that a block captures with every other one; it looks them up now.
- **The answer plan of a block is asked for a passed exception also when its signal has ended** (§19.12.4; ADR-041).
  A cleanup block in the failing body of a task scope signals, a handler outside takes that, and the body fails
  again in the handler, which ends the signal. If the handler then passes the exception out of a transaction, the
  plan of the scope is asked for it, with the restarts around that transaction. It was asked only while the signal
  lasted; the specification asks where it was raised.
- **A program that binds the name of a kernel class to something else, or removes it, no longer harms the
  runtime** (§28.3; ADR-014's amendment). The runtime looked up more than thirty classes by name each time it
  needed one. After `Smalltalk removeKey: #RegionSealed` an allocation into a sealed region ended the run
  with a fatal error, after `Smalltalk at: #Warning put: Object` a transaction could run without end, and
  after `Smalltalk removeKey: #BorrowConflict` the conflict was reported as `InvalidFootprint`, in 0.9.3 and
  before too. The runtime and the compiler now take the kernel's own class, whatever its name is bound to.
  After `Smalltalk removeKey: #Float` a text with `1.5` in it did not compile, and an application that had
  removed `Float` as it was built had an image that no session could open. The kernel's own Smalltalk code
  follows the name as before: whoever binds `Interval` to `Object` breaks `1 to: 3`. Changed on purpose: a
  class of your own under such a name is not the runtime's any more. After `InvalidPriority` is removed and
  defined again by hand, `on: InvalidPriority do:` names the new class and misses the runtime's error, which
  is an instance of the kernel's class.
- **An actor manages the shared storages it has made in every turn** (§4.14.4). Their control answered
  `readWrite`, `readOnly` and `footprint` only in the turn that had made the storage, and
  `OwnershipError` in every later one.
- **The records of a shared storage's footprints end with its manager** (ADR-018 G.3). One record for
  each `control footprint` stayed until the program ended. A storage has one now, however often it is asked
  for, so a loop that lends it no longer grows, and those of a process or an actor that has ended are freed.
  `isValid` keeps the answer it had.
- **A footprint descriptor from a saved image is invalid for good** (§4.13.4; ADR-017 H). No registration
  lives on in an image. The numbers of the footprints began at 0 again after a load, though, so that an
  old descriptor could answer `true` to `isValid` when a new registration had taken its number.
- **Accesses that wait for different slots of a storage no longer wait for each other** (§4.14.2;
  ADR-019's amendment on a turn for each slot). `awaitAt:` and `awaitAt:put:` wait until the borrows
  that suspend them have returned. The order in which they began to wait was kept for the whole
  storage: an access that could go on but had not yet, since a schedule script held it or a transaction
  that conflicts keep discarding held its write back (§16.8.2), kept the accesses to every other slot
  waiting. Now each slot has an order of its own, and a borrow that returns lets the first access to
  each slot go on. For one slot nothing changes. An access whose wait cannot be recorded for lack of
  memory signals `ResourceExhausted` before anything has changed. The known deviation "waiting order
  for each slot" is gone.
- **Nothing is made of a block in the storage of a returned lease** (§4.21.9, §6.8.11; ADR-018's
  amendment). A child that has returned an explicit allocation lease may no longer reach what its own
  settled children left there: `block value` signals `OwnershipError`. `block asSafeCallable`,
  `block future`, `Task execute: block`, `scope fork: block` and a parallel collection with that block
  still took it. They signal `OwnershipError` too. Make the safe callable before `lease return`; it stays
  usable.
- **A failure's description no longer tells of an exception that its process has given back** (§19.11.5, amended;
  F-34.3-865, F-34.3-866; ADR-011's amendment; 0.10.2 and before too). A child can signal an exception that lies in
  storage it has borrowed, and return the borrow in a cleanup block. It may not read the exception any more, and
  yet its outcome had the text:

  ```smalltalk
  region := OwnedRegion create.
  theirs := (region allocateDuring: [
      #(1) parallelCollect: [ :each | KeyNotFound new messageText: 'secret'; yourself ] ]) first.
  [ TaskScope run: [ :scope |
      scope
          fork: [ :authority | [ theirs signal ] ensure: [ authority leases first return ] ]
          under: (BorrowRequest exclusive: region control wholeRegionFootprint) asCapturePlan.
      scope join ] ]
          on: ScopeFailure
          do: [ :e | e failures first messageText ]     "was 'secret', is nil"
  ```

  The child fails as before. Its description names the class and is `isDescriptive`, `isOmitted` and `isTruncated`.
  A child that leaves the return to its end is described in full. Where only a cause lies in such storage, the
  cause alone is missing.
- **The summary of a lapsed offer says what was signaled** (§19.12.11; ADR-041 H.3). For an offer that nobody was
  asked about it was made after the cleanup blocks, and showed what they had made of the exception. It is made at the
  signal now, as for an offer that is posted. **What changes for a program:** if a cleanup block changes
  the exception's `messageText`, `failure lapsedOffer summary messageText` is the text at the signal, and
  `failure messageText` the later one. An offer that leaves a transaction is described at its boundary, as before.
- **A report in a `#projection` field no longer gets lost at a second abort boundary** (ADR-016's amendment).
  When a failure left an `atomicNested:` and the transaction around it (0.9.3 and before too), or an invocation
  of a collection and the transaction, the handler found an empty description, marked `#noProjection`, that named
  the class `ProjectedDescription`. Now it says the same after every boundary:

  ```smalltalk
  [ Transaction atomic: [ Transaction atomicNested: [ (ImportFailed report: aReport) signal ] ] ]
      on: ImportFailed
      do: [ :e | e report fieldAt: #source ifAbsent: [ 'lost' ] ]     "was 'lost', is the source"
  ```

  A reference in it that does not survive the outer transaction is described there, and counts under the
  `#limits` of the projection that holds it, as if the object had been made in the inner one: a list of a
  hundred behind a projection with `#sequenceLength : 3` shows three elements and `#truncated`. So a handler
  outside can see something cut that one inside saw whole. What does not fit is still named by its own class.
- **The order of the directories given to `manytalk build` and `manytalk verify` doesn't matter** (ADR-035
  B.3). `manytalk build application/src corpus -o app.mtimage` ended in `fatal interpreter error: selector
  #doesNotUnderstand: is not in the symbol table`, because the first directory was taken for the kernel's, and
  `verify` found a mismatch in a right image. The kernel's corpus is now the directory that defines the
  class `Object`, wherever it stands. A directory after `--kernel` that doesn't define it is refused with that
  reason by every command that takes `--project`. In 0.9.3 and before too.
- **An injected shortage reaches an allocation under `--low-latency` too** (F-34.3-689; ADR-040, question 4).
  In a development binary with the cargo feature `fault-injection`, `RuntimeFaultInjection` missed the
  objects that a process allocates in its own space under that switch, so that `#transferPerform` could fail
  nothing there. The binary that ships has no fault injection and is the same as before.
- **The control of a region forgets the registrations that have ended** (§4.13.1, §4.13.5; ADR-018's amendment
  on the members of an ended registration). It kept the descriptor of each until the region's end, so a
  program that registers and unregisters in many phases became slower with every one: a collection and
  `registeredFootprints` went through them all. Now it keeps about as many as are registered at
  once. A shared storage's control does the same. `registeredFootprints` answers what it did. In 0.10.2 and before.
- **`wholeRegionFootprint` may be asked for as often as a program likes** (§4.13.4; ADR-018 B.3). Each call
  left a record in the runtime for as long as the region was there, for a shared region until the program's
  end. A region has one now, and each call still answers a descriptor of its own. In 0.10.2 and before.
- **A child starts under the plan that was accepted** (§4.15.3, §6.8.4, §4.15.6; ADR-018's amendment to B.3).
  `fork:under:`, `forkAll:under:` and the parallel operations read their plan again after they had accepted
  it, and did not ask whether the caller may read it. A plan from its constructors cannot change. But if a
  program had made one with `CapturePlan basicNew`, and an Array in it lay in a shared region or was lent,
  another process could change it in between: the child got something that nobody had checked, or the whole
  program ended with `unexpected object layout`. An operation reads its plan once now, before anything
  else. While a part of the plan is lent exclusively, the operation signals `AccessSuspended`. The same holds
  for futures, tasks and safe callables. In 0.9.3 and before too.
- **A future or a task that cannot start for want of memory fails** (§27.6.7; ADR-011's amendment to C.4).
  Where the memory ran out just after `future` or `Task execute:` had accepted the child, the process that
  created it ended, the main process with the whole program, and the child was never settled: it kept its
  place in the ledger for the rest of the session. Now the child fails, `value` signals `ResourceExhausted`,
  and its creator goes on. A fork and a parallel operation did so already. In 0.9.3 and before too.
- **An object longer than any may be is a shortage like any other** (§27.6.1; ADR-011's amendment to C.3). A child or an
  actor's turn that asked for one, `ByteArray new: (1 bitShift: 44)`, ended with an `IndependentFailure` of reason `#vmFault`,
  as if the runtime were at fault. Its creator gets `ResourceExhausted` now, as where an object has merely no room. In the
  main process both still end the program. In 0.10.2 and before.
- **A future or a task refuses a block that takes arguments** (§6.8.2, §4.11.4; ADR-011's amendment to C.4).
  `[ :x | x ] future`, `futureSupervised`, `Task execute:` and their other forms signal `InvalidArgument` in the
  process that sends them, before there is a child: "a future or a task takes a block of no argument". In 0.10.2
  and before this ended that process, the main process with the whole program, and no handler and no `ensure:`
  block ran. `parallelSort:` refuses a block that does not take two arguments in the same way, however many
  elements there are. It failed with a `CollectionFailure`, or not at all where there was nothing to compare.
  Forks, scopes, transactions and the other parallel operations asked already.
- **The context of a block has a selector and prints** (§28.1; ADR-011's amendment on what identifies an
  activation). `thisContext printString` inside a block, and `selector` of such a context, ended in "Message
  not understood: selector". `selector` answers that of the method the block is written in now, and the context
  prints as `[] in OrderedCollection>>collect:`, in a future, a fork and a parallel callback too. The context of
  a method prints as before. In 0.10.2 and before.
- **When a cancel has ended an `inspect`, nothing more of it begins** (ADR-035 E.4). A call of several requests, `inspect` or
  `release`, could begin its next one in the moment after its cancel had ended the running one, by the client, by the
  limit or by `cancel_evaluation`. Printing an object of yours then began once more and was stopped at once.
  In 0.9.1 to 0.10.2.
- **Every progress that an MCP call reports is above the one before** (ADR-035 E.4), as the protocol wants it, also where two
  reports come within one second. They come five seconds apart, so nobody will have seen two alike. In 0.10.2 and before.
- **No progress is reported for an MCP call that its client has cancelled** (ADR-035 E.4). An `evaluate` whose cleanup
  block went on after the cancel could still send `notifications/progress`, and so could a `run_tests` that had ended a
  test just before. A call past its limit reports until it is answered, as before. In 0.10.2 and before.
- **The MCP endpoint looks at the length of what a request names before it uses it** (ADR-035 E.6). A request's `id` is a
  string or an integer, as MCP has it, of at most 64 bits; any other is refused as an invalid request (-32600) under
  `id` null. A tool's numbers have the same limit, and its names, of classes, selectors, packages, paths and handles, at
  most 4,096 characters; the tool's error says so. Source text, definitions and comments may be as long as a message.
  A number of more than 100 digits is not read at all (`Json parse:maxDigits:`, new; `Json parse:` has no limit still).
  The endpoint answers one request after the other, so that a request with less to look up and repeat keeps the others
  waiting for less.
- **A process that runs for long does not run out of numbers for its connections** (ADR-008). Every listener and
  every connection has one, by which the image's `NetListener` and `NetSocket` name it. They had 32 bits and began
  again after 2³², which a thousand connections a second reach in 50 days; a new connection could then take the
  place of one that was still open. They have 64 bits now.
- **`manytalk convert --initialised` converts a first statement whose value has a first statement of its own to fold**
  (ADR-012), as in `| a | a := [ | b | b := 1. b ] value. ^ a`. It ended with a panic and wrote nothing; the value takes
  along now what is folded within it, however deep. In 0.10.2 and before.
- **A failure that leaves a transaction tells nothing that a borrower writes into the signaled exception** (§19.11.5,
  §4.15.4). 0.10.2 asks for the objects that the exception refers to, and names the exception itself as still open.
  Where that lies in a region which is lent exclusively at that moment, the description now has its type tag or the
  name of its class and no text, field or cause, and says that it is incomplete. Of a `TransactionFailure` whose `tag`
  and `origin` a further one takes over, it tells the class alone then.
- **The report of an unhandled exception shows a completed text alone** (§8.3, §4.15.4; ADR-018's amendment on
  what a verdict rests on). It showed whatever bytes `messageText` held, also those of a buffer in a region that
  another process had borrowed exclusively. Now it asks first whether the process may read the exception, and
  then shows a String or a Symbol, which nobody can change any more. With anything else, a `ByteBuffer` for example,
  also one of the process's own, it names the class alone: `Unhandled Error`. In 0.10.2 and before.
- **An actor's environment stays as its init turn has declared it** (§13.3; ADR-017's amendment on the declared
  environment). The runtime compared the pairs that `Actor class >> declareEnvironment:` hands to it with those of
  the spawner, but then kept the Array that it had been given, which could still change. It reads the Array once now,
  with the turn's authority, and keeps a copy of what it has compared. In 0.10.2 and before.
- **A failure that reflection has changed no longer ends the whole program when it leaves a transaction**
  (§19.11.5; ADR-019 L.6). In 0.10.1 and 0.10.2 it could, where a collection came at one moment of its description.
  Now it is described like any other.
- **The poll of the sources root takes a list in a shared region** (§4.14.2; ADR-002's note on primitives), and one
  with a path there. The host is given a copy. 0.10.2 refuses such a list with an `Error`. While the region is lent,
  the refusal is `AccessSuspended`. And a Symbol that is still under construction is asked for like any other storage
  where it names a value class, or a method's category for the compiler. In 0.10.2 and before, it was read without
  asking.
- **The definition or update of a class with a very long Array no longer holds up every other process** (§27.2;
  ADR-002's note on primitives). It is read in one go, up to 65,536 slots; beyond that it is refused with
  `InvalidDeclaration`, as 0.10.2 does it for `ValueClass named:fields:`. In 0.10.2 and before, numbers and `nil` in
  it were not counted.
- **Lending large unions no longer holds up every other process** (§4.16.3; ADR-018's amendment on what a large union
  costs). A plan that lent two unions of n footprints compared each with each, twice, while others that registered, lent or
  returned waited: nine million comparisons for two unions of 3,000, three times as many for empty footprints. Whoever had
  borrowed a union and lent it on made half as many, and so did whoever borrowed a union of ranges for reading while another
  read it. Each footprint is looked up now. In 0.10.2 and before.
- **A child reaches what it has borrowed in many ranges without going through all of them** (§4.15.4; the same amendment).
  Each access to an object of which a range is lent went through the whole loan twice, so a child with a union of 3,000 ranges
  that wrote each slot once took eighteen million steps, and others that registered, lent or returned waited. In 0.10.2 and
  before.
- **What a child captures of a large union is looked up once** (§6.8.7; the same amendment). Starting a child that captures
  two Arrays, each lent to it in 1,000 ranges of one union, took two million steps, and one that captures 1,000 objects, a
  range of each lent to it, 500 million. In 0.10.2 and before.
- **The return of a loan does not search the others** (§4.16.1; the same amendment). It went through all the loans of its
  region, or all those over shared storages, so 3,000 that lived at once took two million steps to return. In 0.10.2 and
  before.
- **`FootprintDescriptor unionOf:` takes time in proportion to what it names** (§4.13.1; the same amendment). It compared each
  footprint with each, four and a half million times for 3,000, and went through a union anew for every part that names it. It
  is one step for the rest of the program, which waits for it when memory is collected. In 0.10.2 and before.
- **A union of footprints can be lent however deep unions lie within it** (§4.13.1; ADR-018's amendment on the parts of a
  descriptor). A program that collects footprints one by one, `FootprintDescriptor unionOf: { union. next }`, had a valid
  union, and from the tenth footprint on a borrow of it was refused with `InvalidFootprint`. In 0.10.2 and before.
- **Nothing is kept for a region that is gone because something in it was once lent** (ADR-018 G.3, ADR-022's amendment on
  the range index). Each such region cost some 70 to 100 bytes until the program ended, and each object of which a range was
  lent an entry of its own. In 0.10.2 and before.
- **The numbers of the regions and the footprints no longer run out** (ADR-018 G.3). A session had 4,294,967,295 of
  each. Every actor takes a region number, and so does each future and each task that allocates, and each region that a
  program creates; every footprint takes a number, a registered range for example. At 100,000 a second they lasted
  twelve hours. 0.10.1 and 0.10.2 end the session with a message then. In 0.10.0 and before the numbers began again at 0: the
  region of everything shared then belonged to one process, and an old descriptor could be valid again.
- **A method is installed under the Symbol that sends use** (§1.1, §28.3; ADR-039). `addSelector:withMethod:` with a
  completed Symbol that the program has built itself installed a method that no send found. Installing, looking up
  and removing go by the characters now.
- **`perform:` and `ChildAuthority >> allocationNamed:` go by the characters of a Symbol** (§1.1). With a completed
  Symbol that the program has built, one signalled `MessageNotUnderstood` and the other `KeyNotFound`, although it
  is `==` to the literal. And a `perform:` of `==`, `=` or `class` to a remote object was sent to its home with such a
  Symbol; it is answered here now, as with the literal.
- **`perform:` refuses a Symbol that is still under construction** (§1.3), with the error that a wrong number of arguments
  gives. It was sent before, to the home of a remote object too, and when its characters had changed the method of
  the old ones could still answer.
- **Arithmetic with numbers of a megabyte or more takes less memory beside the heap** (§27.6.1). As in 0.10.2, the
  system is asked before such numbers are copied. It is asked for up to seven times their length for a shift, where
  0.10.2 asks for ten, and for four times for `+`, `-`, `*` and the divisions, where 0.10.2 asks for five. So one of
  these can go through that 0.10.2 refuses.
- **Two numbers are compared for `=` where they lie**, without a copy, whatever their length and their kinds. So `=`
  has its answer however little memory there is. In 0.10.2, `=` copies numbers of a megabyte or more, and the process
  ends where the system refuses the memory for that.
- **An Integer operation without room says so** (§27.6.1). `//`, `\\`, `quo:` and `rem:` signalled `ZeroDivide` then,
  `bitAnd:`, `bitOr:` and `bitXor:` named a wrong argument, and the others said that a primitive had failed. A product
  longer than the whole heap is refused before it is computed.
- **A power without room is refused at once** (`raisedTo:`; §27.6.1). It squared its way up for hours first, a negative
  exponent likewise.
- **A shift by more bits than a SmallInteger counts answers where no room is needed** (`bitShift:`): to the right 0 or
  -1, and 0 shifted to the left 0. In 0.10.2 and before, both were refused.
- **An Integer of very many digits is read and printed without a long multiplication or division for each digit**, by
  `asInteger`, `asNumber`, `readFrom:`, `Json parse:`, the in-image compiler and `printString`. With 100,000 digits each of
  them took about 17 seconds, and four times as long for twice as many. In 0.10.2 and before. No step of it takes
  longer than some milliseconds however long the number is, so other processes and a cancellation don't wait for it.
  `Integer class >> readFrom:` reads a stream once and keeps nothing of it, so it puts the number together in more and
  smaller steps: with a million digits it takes several times as long as `asInteger`.
  A limit on steps (`Transaction stepLimit:during:`) meets other counts now: `asInteger` takes up to two fifths more
  steps than before, `Json parse:` of a short fraction up to a quarter more, `printString` of a long number a third fewer.
- **A message with more than 4,096 arguments no longer ends the whole program** on a Mac with Apple silicon when it runs
  as compiled code. An instruction there holds 12 bits of that number, so the program ended with "immediate 5000 not
  encodable" unless it was a multiple of 4,096; now it takes two instructions. Under `--jit off`, on the reference
  executor and on other machines such a message always ran. In 0.8.0 to 0.10.2.
- **Compiled code's table of methods is as long as it needs to be when many workers run new methods at once.** A
  worker that had waited while another one doubled the table doubled it again, and that made others wait and do the
  same. 16 tasks that ran 250 new blocks each on 16 workers left a table of 4 MiB where 64 KiB do, larger programs one
  of 32 MiB and more. It lies in the heap, counts against `--heap-limit`, is gone through at each collection and is never
  given back. Now the table doubles only when it is full. In 0.10.2 and before.
- **`RuntimeDiagnostics actorCounts` counts an actor that has ended as soon as `actors` no longer lists it.** For a moment
  another worker could find it neither listed nor counted. In 0.10.2 and before.

### Known limits

- **The descriptor of a shared storage's footprint keeps the storage in memory** until the storage's manager has ended
  (§4.12.4), one in the summary of an old offer as well. Let go of it, or of the offer, when it is no longer needed.
- **A program that registers subregions of a shared region without end runs out of the numbers for them** (§4.13.5; see the entry on
  the members of an unregistered subregion): at a thousand registrations a second after about fifty days. In 0.10.2 too. Keep a
  division registered as long as it stays the same.
- **An object that dies as a member of a subregion that has ended keeps the runtime's record of that subregion** for as long as the
  region is there (ADR-018's amendment on the members of an ended registration). It is small, and it goes when every member has
  been registered anew. Up to 0.10.2 the record of every ended subregion stayed.
- **A child that writes into many borrowed subregions goes through its loan at each write**: with a union of n subregions, n
  writes take time in proportion to n², and others that register, lend or return wait meanwhile. Borrow one subregion that
  contains all the objects, or ranges of one Array (ADR-018's amendment on what a large union costs). In 0.10.2 too.
- **Thousands of accesses that wait for one shared storage go through each other**, those for other slots included: whoever
  comes, looks again or leaves goes through the queue of the storage. Beside other workers 3,000 of them that wait for as
  many slots take some three million steps to come and go, and others that lend or return wait meanwhile. A hundred
  take a few thousand. In 0.10.2 too.
- **Two transactions that each lend thousands of parts hold up others while somebody waits for one of the loans** (§4.16.6),
  from a transaction of its own or at an object of a region. The parts of the one are compared with those of the other, each
  with each, also where they belong to different storages: 18 million comparisons for two unions of 3,000, and two million for
  1,000. Lend fewer and larger parts within a transaction (ADR-019's amendment on a turn for each slot). In 0.10.2 too.
- **TESSERA is an experiment**; its page (`tessera/README.md`, "State and limits") says what it does not do yet. Three things
  a program may meet. A request that runs out of memory ends, and its caller hears that the outcome is unknown; nothing of
  it is recorded, but the whole node was short of memory meanwhile, so keep what one request builds small. A request that
  its home does not admit, since its queue is full, is sent three times in quick succession before `TesseraUnavailable` is
  signalled: wait a little before you send it again under the same request ID. And an object that is a key
  in a Dictionary or a member of a Set is found once it has changed only if the collection placed it again: take it out,
  change it and put it back, or send the collection `rehash` (`tessera/docs/modelling.md`).
- **The new specification is not met as a whole**: the 95 known deviations and the facilities left out are in
  [the staged-conformance statement](docs/maintain/conformance.md#the-staged-conformance-statement-of-manytalk-011).
- **A `TransferResult` is taken as the argument of a message** (§7.5, §15.11; a known deviation, noted on 2027-01-01): a one-way
  send and a request move its unit to the actor. The specification has a `TransferArgument` for that, which 0.11 doesn't
  know, and 0.12 refuses the `TransferResult`. Embedded in another argument, or among the arguments of a new actor, it is refused
  with `BoundaryViolation` already. In 0.11.1 too.
- **While a shared region is selected, `parallelCollect:` answers a collection in that region, but the objects that
  its block creates still belong to the calling process**: another process that takes one out of the collection gets
  `OwnershipError` when it uses it. Let the block select the region itself: `shared allocateDuring: [ items
  parallelCollect: [ :each | shared allocateDuring: [ Part from: each ] ] ]`.
- **If the handler of an offer gives away the region in which `parallelCollect:` was called**, which only
  `AllocationRequest private` permits, the operation ends as if nothing had happened, but its result now lies in the
  new owner's region, and reading it signals `OwnershipError`. Don't give a region away before the operation in it has
  ended.
- **A region that a process has released leaves a record** (§4.12), about 1.2 KB, until other processes have ended, 256 of them or an
  eighth of the records there are, or until a collection is asked for. The records of a process that goes on living stay
  until it ends: after a million regions they take 1.2 GB. Let a child or a future make the regions, or use one again. In
  0.10 too, with 0.9 KB each.
- **An answer plan cannot resume an error or a warning of ManyTalk's own classes**, such as `ZeroDivide`: a plan and a
  supervised child see `#resume` only where the class's escape schema declares a resumption value, and none of
  them does. `AnswerPlan on: ZeroDivide choose: #resume with: { 0 }` is accepted and never applies. Offer a restart
  around the expression, `[ a / b ] withRestart: #useValue offering: { #value -> #scalar } do: [ :value | value ]`,
  and choose that. A handler in the process itself resumes them as before. 0.10.0 announced
  for 0.11 that a plan could resume a `ZeroDivide`; it comes in a later version.
- **An error that no entry of an answer plan fits, in a recursion with a `TaskScope run:answering:` at each level, takes
  time with the cube of the depth**: some seconds at 1,000 levels. On the reference executor no other process has a
  turn meanwhile.
- **An exception that a default action signals after many handlers have passed the first one takes long to find its
  handler** (§5.5.5; ADR-040): the time grows with the square of their number. It shows from about a hundred handlers
  on, and some ten thousand take seconds, several times as long as in 0.10.2. Since a handler that has passed may be
  asked again by what the default action signals, each of them is a question more than before. A cancellation and a
  garbage collection get in between two handlers, and other processes have their turn at the end of a quantum. That
  all these handlers end together is one step, in which each is compared with the others.
- **Short pieces of work inside one transaction scale less than we want** (D263): the 0.11 series is held to
  2.5 times the speed of a sequential loop on 15 workers, as 0.9 and 0.10 were; 5 times stays an open target.
- **A worker can still hold up the processes in its queue while every other worker is busy** (§27.2):
  during one long computation in the runtime, such as the product of two very large integers or a long compilation; during
  a call when no other worker is free of such calls, with `--workers 1` for example; and while `serve`
  and `mcp` do their own work between two turns of the program. And a garbage collection waits for a call
  that reads the clock, asks for random bytes, opens a listener, closes a connection, or writes to the
  change journal or to a file under a sources root: if one comes while such a call hangs, every process
  stands still until the call returns. Ordinary network traffic, accepting, reading and writing, holds up
  no worker and no collection.
- **A Fraction of two very long Integers is completed in one step** (`/`, `Fraction numerator:denominator:`). The runtime
  makes sure that it is in lowest terms, with work that grows with the square of the length: 1.9 s for 100,000 digits
  each, 8 s for 200,000. A cancellation, a garbage collection and the processes in the queue wait for it, as in 0.10.2
  and before.
- **Some sources take seconds to compile, and nothing interrupts that** (§27.2). A compilation is one step for the
  scheduler: a cancellation is taken when it is through, and a garbage collection, the processes in the queue and the end
  of a session wait for it. A loop of `Compiler evaluate:` with such a source holds them up again and again. No source
  that is written by hand comes near it:
  - an integer literal of very many digits in a program text, for the work grows with the square of their count: it is
    felt from some 200,000 digits on, a few tenths of a second, and a million digits take 5.8 billion small steps, about
    seven seconds.
    `disassembly` of such a number is a step of that kind too, two or three times as long;
  - one keyword message of tens of thousands of parts: 60,000 take sixteen seconds;
  - a method of tens of thousands of variables: 65,535 temporaries take four seconds, 30,000 with 60,000 uses of a global
    six;
  - some thousand loops one in another: one or two seconds.

  In 0.10.2 too, and there numbers and loops took far longer.
- **A save of a method whose blocks capture very much takes long** in the running image: about an eighth of a
  millisecond for each variable in each block that captures it, ten seconds for 400 blocks one in another whose innermost
  uses an argument of each. Other processes go on meanwhile, and `manytalk build` compiles such a method at once. No
  method that is written by hand comes near it. In 0.10.2 too, and longer.
- **A value under construction that its owner completes while a transaction of another process already holds
  a reference to it** is read as completed there, whatever that transaction read before (§3.4.1, §16.3).
  Pass a value on only when it is complete; one made by its class's constructor always is.
- **A `Fraction` divided by zero cannot be resumed with a number** (§5.5.5): `[ (1 / 2) / 0 ] on: ZeroDivide do: [ :e |
  e resume: 5 ]` signals `MessageNotUnderstood` for `reduced`, and `e dividend` answers 1 and not 1/2. Leave the handler
  with `return:`. Integers and Floats are resumed as they should be.
- **A shared region stays until the program ends**, also when nothing refers to it any more (§4.13): a few hundred bytes
  each, and whatever is registered in it. A server that makes one for every request grows by that. Make it once and
  use it again.
- **The footprints of a shared storage that is gone stay until its manager ends** (§4.14.1): one record of a few hundred bytes
  if `footprint` was asked for, and one for each range that was never unregistered. A process or an actor that makes a
  storage for every request and lends it grows by that. Unregister the ranges, and use a storage again. The storages
  themselves and the regions of a process or an actor go when they are done with.
- **Very deep recursions** (§27.6.1, §8.3): the stacks of all processes together have no bound, so many that recurse without an
  end at the same time can still take the machine's memory. A handler at each level that passes the error on uses up the
  room for handling it, and the process ends without its outer handlers and `ensure:` blocks. And an unwinding is still slow
  where the cleanup blocks fail at each level, or where an error leaves a `Transaction atomicNested:` at each level. In
  0.10.2 too.
- **`on:do:` with something that is no exception class,** such as `nil` or a number, searches for ever as soon as
  an exception is signaled in its block. The process goes on until it is cancelled; the others go on beside it, but
  with a single worker (`--parallel --workers 1`) they wait longer and longer. In 0.10 too.
- **Other processes can read the name that a process gives itself in a transaction before the transaction has
  ended** (`Process >> name`). An abort gives the process its old name back. Whoever has read the new one by then
  keeps it as a String of its own. In 0.10.1 too.
- 0.9.1's, 0.9.0's and 0.8.2's limits below that still hold. 0.10's others are lifted.

## [0.10.2] - 2026-12-28

ManyTalk 0.10.2, the 0.10 series' second patch release (decision D260), repaired two ordinary mistakes that ended the whole
program: a recursion without an end, and a number too large for `bitShift:`. Images of 0.10.0 and 0.10.1 ran as they
were: image format 3, bytecode 2 and runtime layout 14. For macOS on Apple Silicon and Windows 11 on x86_64; built with
rustc 1.100.1; the archives replaced 0.10.1's (D45).

**What to know coming from 0.10.1:** a process's stack ends at the smaller of `--heap-limit` and 1 GB, some 5.8 million nested calls,
with a `ResourceExhausted`; and `Json parse:` refuses a text nested more than 1,024 levels deep.

### Fixed

- **A recursion without an end ends its own process** (§27.6.1; ADR-003), and leaving a deep one takes time with its depth and no
  longer with the square of it.
- **Long numbers**: a shift and an operation with numbers of a megabyte or more ask for room first (§27.6.1), and a decimal number
  with a very long fraction in JSON no longer stops the other processes (§1.11).
- **A `perform:` that performs itself** no longer ends the whole program (§27.2; ADR-011).
- **An append to a `StringBuilder`** that several processes share ends no process and no program (§4.4, §4.14.5).
- **A copy of an object in a shared region** holds nothing that a borrower of the region writes (§4.14.2, §4.15.4; ADR-018).
- **What the host reads of an image's Arrays** is asked for first, and is bounded (§4.1, §27.2; ADR-002).

### Known limits

0.11.0 lifted them, but for those its own entry names.

The release's full entry is in its tag: `git show v0.10.2:CHANGELOG.md`.

## [0.10.1] - 2026-12-28

ManyTalk 0.10.1, the 0.10 series' first patch release (the administrator's decision D258), repaired what the review of 0.11's
first part found in 0.10.0: ways by which something of an unfinished transaction or of another process got out, or by which one
process ended or held up the whole program. Images of 0.10.0 ran as they were. For macOS on Apple Silicon and Windows 11 on x86_64;
built with rustc 1.100.1; the archives replaced 0.10.0's (D45).

### Fixed

- **What the runtime takes is checked where it takes it**: a restart's name, report and block (§5.5.2; ADR-040), an answer plan's parts
  (§19.12.6; ADR-041), a message's selector (§15.1; ADR-017), a process's name (§1.8; ADR-019) and the tag and origin of a
  `TransactionFailure` (§19.11.5).
- **A String or a Symbol made of bytes that are no text** is an error that a program can handle (§1.9.1, §19.11.6).
- **A method's name may begin with any letter**, `änder` or `ändere:zu:` (ADR-021).
- **Methods put together by hand**: one with fewer arguments than its primitive takes runs its body, and the verifier checks the number of
  arguments of every send (ADR-005, ADR-011).
- **Long sessions**: one that has used up its region or footprint numbers ends with a message (ADR-018), and none fails at its
  2,147,483,649th task scope (ADR-011).
- **`manytalk serve` and `manytalk mcp` come up with a large project** whose sources take long to store (ADR-035 J.6).

### Known limits

0.10.2 and 0.11.0 lifted them, but for those that 0.11.0's own entry names.

The release's full entry is in its tag: `git show v0.10.1:CHANGELOG.md`.

## [0.10.0] - 2026-12-27

ManyTalk 0.10.0 is the first release on the new Foundation Specification of 2026-12-24, which it ships
as a draft. Code around an error can now offer ways to go on, and whoever handles the error chooses one,
within a process, out of a transaction, and between a child and the process that made it. Transactions,
cleanups and cancellations follow stricter rules, and many programs of 0.9 need a look.

**Rebuild your images.** The image format is 3 and the runtime layout 14; an image of 0.9 is refused with
the command to run, `manytalk build`.

ManyTalk does not meet the whole new specification yet. `docs/conformance.md` names what it leaves out and
where it deviates; `StagedConformance current` answers the same in the image.

For macOS on Apple Silicon and Windows 11 on x86_64; built with rustc 1.100.1; the archives replaced 0.9.3's (D45).

### What to change in a program of 0.9

These changes give another result **without an error**, so look for them first:

1. **An array literal is a value and equals no mutable Array.** `#(1 2) = { 1. 2 }` is false now, and so is
   `(#(1 2) collect: [ :each | each ]) = #(1 2)`. Compare with `#(1 2) asArray`, or send `asLiteralArray` to
   the answer. `python3 -B tools/literal_arrays.py <your sources>` in the repository lists the places.
2. **A handler that enters a transaction and leaves it with `return:`, `retry`, `resume:` or the like
   discards what the transaction wrote.** It used to be kept. Let the transaction end first:
   `[ … ] on: LedgerBusy do: [ :e | e return: (Transaction atomic: [ … ]) ]`.
3. **A cleanup no longer saves what is failing**, be it a process, a transaction or the body of a task
   scope. `[ … ] ifCurtailed: [ ^ nil ]` and a `^` in an `ensure:` block used to stop an error that nobody
   handled, and committed a transaction that it was leaving. Now the cleanup runs and the error goes on.
   Handle the error instead: `[ … ] on: Error do: [ :e | e return: nil ]`.
4. **A warning that a handler signals again with `signal` stays in its transaction**, which goes on and
   commits. To give the transaction up send `pass` or `outer`.
5. **When a cancelled process's cleanup fails, no handler outside the cleanup is asked**, and the process
   ends as failed. Handle a cleanup's error inside the cleanup. A `join` there ends the cleanup block that
   waits in it: put what has to run in an `ensure:` of its own, `[ scope join ] ensure: [ file close ]`.
6. **`=` of an identity object is not asked about a value**: `wrapper = 42` is false, whatever its class
   defines. Compare the contents, `wrapper contents = 42`.
7. **A value class that inherits fields compares them too.** Two values that differed only there were equal.
   Files that the browser or MCP of 0.9 saved hold a short `#equalityKey` that counts as meant now: look for every
   value class whose key lacks one of its fields, its own or inherited, and delete the line where that was not
   intended. Look for abstract value classes whose file has lost its `#fields` and `#constraints`, too.

These now signal an error, or another one than before: reading a `once` binding that has no value
(`UnboundBinding`), a `once` rule with an effect outside (`TransactionEffectError`), an Integer literal with
an exponent above 10,000, returning a lease that something still depends on, allocating into a region that is
lent as a whole, `return:` or `retry` of an exception whose handler has ended (`CannotReturn`), and a class of
yours that defines `~=`. The release's full entry says of each what to write instead.

### In short: what is new

- **Restarts**: `[ … ] withRestart: #useValue do: [ :value | value ]` offers a way on, and a handler takes it
  with `invokeRestart: #useValue with: 3`.
- **Answer plans** choose a restart in advance for what runs in parallel: `lines parallelCollect: [ … ]
  answering: (AnswerPlan on: ParseError choose: #skip with: #() times: 100)`. `atomic:` and `TaskScope run:`
  take one too. A plan can't resume ManyTalk's own errors yet, such as `ZeroDivide`: offer a restart around
  the expression and choose that (0.11.0's "Known limits" say how).
- **Supervised children** wait at an error and ask the process that made them, instead of failing:
  `parallelCollectSupervised:`, `futureSupervised`, `forkSupervised:`.
- **`TaskScope >> cancel`** stops the remaining children, and the owner goes on: take the first result and
  stop the rest.
- **A failure tells what could have been done**: `lapsedOffer`.

### Added

- **Restarts and answer plans** (§5.5, §19.12; ADR-040, ADR-041): `withRestart:do:`, a restart that declares its
  arguments with `offering:`, `restarts`, `hasRestart:`, `invokeRestart:with:`; `AnswerPlan`, for futures, tasks, forks,
  parallel collections, transactions and the body of a task scope; `lapsedOffer`, which tells what a failure had on
  offer.
- **Supervised children** (§19.12.8 to §19.12.12; ADR-041): a child, or the producer of a transfer result, waits at its
  error and asks the process that made it.
- **`TaskScope >> cancel`, `isCancelled` and `recordedOutcome`** (§10.5, §10.9); `CapabilityUnavailable` for an optional
  capability that is not there (§16.9.1); `FailureDescription >> retainsCancellation`; `asLiteralArray`.
- **Examples of §33.6**, each with a page in `docs/programming-model/`.

### Changed

- **The Foundation Specification and the Companion of 2026-12-24**, as a draft. ManyTalk no longer claims full
  conformance: the staged-conformance statement lists the known deviations.
- **An array literal is a value**, a `LiteralArray` (§1.11; ADR-042), and with it the image format 3 and the runtime
  layout 14.
- **What a handler may do is decided by its signal** (§5.5.5, §5.5.6; ADR-040): `pass` does not come back, `outer` of an
  exception that can't be resumed is `pass`, `resume:` works in a default action, `isResumable` is asked once and is
  false for an exception that has crossed a boundary, and the others signal `CannotReturn` where no handler is running.
- **Cleanups, cancellations and failures** (§5.4, §8.3, §8.9, §10.8, §18.4, §18.5; ADR-003, ADR-019): a cleanup saves
  nothing that is failing, a cancellation asks no handler outside its cleanup, and a handler that leaves a transaction
  it has entered discards it.
- **Write-once bindings** (§4.9.4, §4.9.5, §6.4): `UnboundBinding`, `RecursiveInitialization`, a rule without external
  effects, and `once` without a rule.
- **Regions, leases and footprints** (§4.12 to §4.21; ADR-018): no return of a lease that something depends on, no
  allocation into a region that is lent as a whole, an empty footprint overlaps nothing, a sealed region may be
  selected, and an exception is never a member of a region.
- **Values at a boundary** (§1.4, §19.8; ADR-016): their depth is no limit, and a size counts what a value is, not how it
  was built. Blocks of other processes with a `^` are refused before they begin (§6.8.11).

### Fixed

- **Transactions**: a commit by a `return:` in a cleanup, a refused access beside the same access made, a commit while a
  borrow suspends what was read, a transaction starved by writes next to its data, and others that failed beside the
  commit of a very large one (ADR-019).
- **Task scopes and children**: children left running or waited for without end after a forwarded exception, an owner
  that ended as cancelled for its body's failure, a producer whose claimant had ended (ADR-011, ADR-018).
- **Isolation**: imitated protocol objects, footprints that changed after they were made, objects lent twice, what a
  registration or an `ActorSpec` had not checked, and causes that a failure's description told too much of.
- **Equality**: a value class compares and constrains its inherited fields, and an identity object never equals a value
  (§1.7; ADR-004). `asFloat` of a Fraction and a ScaledDecimal is the nearest Float.
- **Level 0** (`--level0`): a process that waited for itself, and a stop of the runtime by a count.
- **Waiting output**: a full pipe holds up only the process that writes (ADR-011).

### Known limits

0.10.1, 0.10.2 and 0.11.0 lifted them, but for those that 0.11.0's own entry names.

The release's full entry is in its tag: `git show v0.10.0:CHANGELOG.md`.

## [0.9.3] - 2026-12-25

ManyTalk 0.9.3 fixed defects of earlier releases that the comparison of the specification with the code went
on to find (the administrator's decision D217). Images of 0.9.0 to 0.9.2 ran as they were: image format 2,
bytecode 2 and runtime layout 12. For macOS on Apple Silicon and Windows 11 on x86_64; built with rustc
1.100.1; the archives replaced 0.9.2's (D45).

### Fixed

- **A `^` in a nested block of a child signals `CannotReturn`** (§5.4, §6.8.8, §11.5, §18.4; ADR-011): it had
  ended the child as if it had succeeded, and a transaction committed what was written before it. End the
  child's block with the value, or put the loop with its `^` into a method that the child calls.
- **Shared storage that a borrower lends on returns to its lender alone** (§4.15, §4.16.1; ADR-018), and a
  transaction notices the return (§3.4.1, §16.3).
- **Accesses that wait for borrowed storage** (§4.14.2, §4.16.6; ADR-019, ADR-020) are woken when the borrows
  they wait for have returned, keep their turn, and no longer wait for each other in a circle.
- **A very large transaction no longer makes others fail while it commits**, and two large shared objects in
  one transaction no longer get in each other's way (ADR-019).
- **A number with a huge exponent is read at once, and every number as the nearest Float** (ADR-008).
- **Output that nobody reads no longer holds up a collection**, a selected domain and a dynamic binding end
  with their call, a copy of a range checks it before it allocates, a `#boundedSequence` takes an Array
  alone, a `Warning` forwarded inside `atomicNested:` aborts the enclosing transaction too, a cancelled test
  run loses no test, and two replies of the tools for removed classes and one-block methods.

### Known limits

0.10.0 lifted them, but for those its own entry names.

The release's full entry is in its tag: `git show v0.9.3:CHANGELOG.md`.

## [0.9.2] - 2026-12-24

ManyTalk 0.9.2 fixed what a comparison of the specification with the code found (the administrator's
decision D215). Its one addition is `AllocationDomain reporting:`, with `admitsAllocation`, for a
handler that reports a failure. Images of 0.9.0 and 0.9.1 run as they are: image format 2, bytecode 2
and runtime layout 12. For macOS on Apple Silicon and Windows 11 on x86_64; built with rustc 1.100.1;
the archives replaced 0.9.1's (D45).

### Fixed

- **A transaction no longer combines what it read with storage that came back to it later** (§3.4.1,
  §16.3, §16.4; ADR-019; WS-RA): the return of a borrow and of an allocation lease, and an actor's
  acceptance of a transfer unit, move its view past the event or run it again.
- **A closed child's failure no longer keeps its transaction running for ever**, and a stale range
  specification runs the transaction again (§16.5, §4.23.4; the same slice).
- **Allocation under a selected region that is sealed or was handed over is refused** (§4.12.2,
  §4.17.1; ADR-018; WS-RG) with `RegionSealed` or `OwnershipError`; a nested `allocateDuring:` gives
  the outer region back whatever became of it, and a failure there is reported as itself.
- **Primitives take only the runtime's own regions, units, footprints, receivers, actor controls,
  messages and processes** (§4.17.1, §28.2; the same slice), not objects made to look like them.
- **Comparing values whose parts are shared or nest deeply** (§1.7.3, §1.7.4; ADR-001; WS-EQ) takes
  time linear in their stored size and no native stack.
- A test of a cancelled test run, and the low-space tests' bound.

### Known limits

What its entry named, all but the one on completed values lifted since, by 0.9.3 or 0.10.0:
- **Transactions and storage lent to others** (§3.4.1, §16.3): a transaction that handles
  `AccessSuspended` and then makes the same access again, after the borrow returned, commits having
  seen both. A value that another process completes while a transaction already holds a reference to
  it is read as completed, whatever the transaction read before.
- **A `^` out of an `ensure:` block commits a transaction that an error was aborting** (§18.2,
  §18.4). End the block without `^`, or test for the error inside the transaction.
- **An owner can still allocate into a region it has lent as a whole** (§4.15.4).
- **An error whose payload shares its parts more than 12 levels deep leaves a transaction as
  `TransactionFailure`**, not as its own type: the export copies a shared part once for each path
  and stops at 4096.
- **Returning an allocation lease inside a nested `select:during:`** signals `OwnershipError` at the
  end of the inner block, and the inner region stays selected until the outer block ends.
- 0.9.1's limits below that still hold.

The release's full entry is in its tag: `git show v0.9.2:CHANGELOG.md`.

## [0.9.1] - 2026-12-23

ManyTalk 0.9.1 fixed what 0.9.0 left (the administrator's decision D213): cleanups run whole, a
cancelled process stays cancelled, limits answer beside a cleanup that never ends, and six references
that a collection could leave stale are held. Images of 0.9.0 run as they are: image format 2,
bytecode 2 and runtime layout 12. For macOS on Apple Silicon and Windows 11 on x86_64; built with
rustc 1.100.1; the archives replaced 0.9.0's (D45).

### Fixed

- **`ensure:` runs its cleanup whole when a cancellation waits** (D209; ADR-003; WS-EN), however its
  receiver ended; a wait in a cleanup is no cancellation point.
- **A handler outside a cancellation's cleanup no longer ends the cancellation** (D212; ADR-003;
  WS-CX): it runs, and the cancellation goes on after it, inside a transaction too; a `ScopeFailure`
  tells of the cancellation (`cancellation`).
- **A cleanup that never ends keeps no caller waiting** (ADR-035 E.4; WS-LIM): `evaluate`, `inspect`,
  `run_tests` and a browser tab answer 5 s after a cancel at the latest, a cancelled test after 2 s,
  and name the process in `stillRunning`; the workspace answers `evaluatorBusy` until it ends.
- **Six stale references across a collection** (ADR-018 E.6, ADR-037 C.4): a task scope's exit, a
  turn's outcome under `--low-latency`, a minimal failure's `cause`, `run --eval`'s result, a super
  send onto a primitive that parks, and a projected stream.
- **A wake for nothing** ends neither a `ScheduleScript`'s hold nor a candidate's wait for its turn
  (ADR-011, ADR-020 J.3; WS-WK), and `manytalk test` no longer reports its own flush as a leftover.
- About thirty tests that looked twice, a heap test's fixed limit, and the browser check's `--edit`
  leg.

### Known limits

What 0.9.2's entry carries over, as it was:
- **A cleanup that never ends cannot be cancelled** (§8.3). Its process goes on until the image stops,
  and its workspace or tab refuses evaluations until it ends; one more than 5 s slow is answered in
  the same way.
- **A cancel at the very end of an evaluation or a test run** can be answered `evaluationCancelled` or
  `timeout` while the change journal says `succeeded`; the journal is right.
- **The browser can say that the stream of changes had a gap just after a class was defined** or
  versioned, in place of the class's own status (ADR-035). Nothing is lost.
- **What `ensure:` costs now was not timed** (D211); it is read with the next full baseline.
- **The search for stale references is no proof**: the Rust tests were not all run under that stress.
- 0.9.0's limits below that still hold.

The release's full entry is in its tag: `git show v0.9.1:CHANGELOG.md`.

## [0.9.0] - 2026-12-23

ManyTalk 0.9.0 opened the 0.9 series (the administrator's decisions D198 and D204). Its theme is
size: loading a class, making a Symbol and finding a method no longer cost more because the image is
large. **Images of 0.8 have to be rebuilt**: the image format is 2 (D201). For macOS on Apple
Silicon and Windows 11 on x86_64, with image format 2, bytecode 2 and runtime layout 12; built with
rustc 1.100.1; the archives replaced 0.8.2's (D45).

### Added

- **Low space, the almost-out-of-memory signal** (ADR-032 E.11; D200; WS-LS0 to WS-LS2, WS-LS4): low
  when a collection leaves three quarters of the heap's bound live, critical when five in a row
  leave under 2 % free. A line on standard error, `RuntimeDiagnostics lowSpace`,
  `awaitLowSpaceAfter:` and `watchLowSpace`, a notice to every MCP client and a banner in every
  browser tab; never an error.
- **`--method-cache-sets N`** (ADR-039 I; WS-M2) fixes the sets of every worker's method cache.

### Changed

- **The symbol table and the method dictionaries are hashed** (image format 2; ADR-038, ADR-039;
  WS-S1, WS-M1): a new Symbol moves no other entry, a method cache's miss reads 4.5 slots in the
  reference suite for 43 selectors, and a method's installation costs the same in a class of any
  size. The loader checks both and refuses what a lookup could not trust.
- **The method cache follows the image's size** (WS-M2), 1 024 to 16 384 sets, and is emptied by an
  increment.
- **The symbol table's weak pass runs on the collection's threads** (WS-S3, WS-S3b, WS-S3c), and its
  array no longer counts as words to copy: at 30 000 classes 7 to 11 % of a stop for 27 to 31 %.
- **At 30 000 classes** (WS-M3, `RESULTS.md`), against the tree before: a class loads in 0.25 of the
  time, programs over 4 000 and 16 000 classes take 0.73 to 0.86, a collection's pause is 8 %
  shorter.
- **Trusted slot reads in one locate** (WS-PF6): the reference suite in 0.89 of its time.
- **Resized objects carry their logical size** (D205; WS-PF6), where a world table behind a lock
  kept every one alive; the size survives an image save. `basicResize:` refuses a region-0 object
  and a block closure.
- **The stopped workers sleep through a long stop** (WS-PF7): the system time of the verifying form
  at 15 workers down to 0.13 of its amount on macOS and 0.08 on Windows, the walls level.
- **The §34.4 scaling checks count with the JIT on** (D206), D38's row held to 2.5 times (D208).
- The job slot's compiler defect was reported upstream
  ([llvm/llvm-project#253694](https://github.com/llvm/llvm-project/issues/253694)).

### Fixed

- **A Set or Dictionary filled from another no longer costs the square of its size** (F25; WS-K100):
  a table of more than 64 slots is walked in seven lanes, which changes its enumeration order.
- **Tight heaps lose less of their room to chunk tails** (WS-LS0).
- **A process could wait for ever on a wait that was over** (ADR-011; WS-MW), very rarely, in every
  release since the parallel executor came; no release was seen to hang.
- `scripts/check.sh`'s interrupt tests on Windows (D202), a heap test that hung on a loaded machine,
  and seven tests that could fail by chance.

### Known limits

What 0.9.1's entry carries over, as it was:
- **Images of 0.8 and older are not read** (D201): rebuild them with `manytalk build`. Before 1.0 no
  older image format is read.
- **Short pieces of work inside one transaction scale less than we want** (D208): bodies of about 10
  µs reach about 3.7 times one worker's speed on 15 workers of the release machine, held to 2.5; 5
  times is an open target. On Windows the row varies from about 3.3 to 4.2, a faster and a slower
  mode whose cause is not known (WS-PF7).
- **The scaling checks count with the JIT on** (D206), so they do not compare with the 0.8 series'.
- **Two interpreter loops read 1 to 2 % slower** than before the format change (`ifNotNil:` in a
  loop, large Arrays allocated in a loop), and `do:` over a Set 1.1 to 1.6 % without the JIT.
- **A collection's median pause in today's small image** is about 5 % longer (+0.018 ms), the p99 of
  a run level.
- **Large hashed collections enumerate in another order** (more than 64 slots; §11.2 leaves it
  open): a block that removes *other* elements from the collection it is walking misses some that
  stay and meets others twice. Enumerate a copy, or collect first and remove after.
- **Low space is a signal, never an error** (D200).
- 0.8.2's limits below that still hold, `check.sh`'s interrupt tests, low space, Symbol interning
  and the method cache lifted.

0.9.1 lifted the other: a cancellation that skipped or cut off the cleanup of `ensure:` (D209).

The release's full entry is in its tag: `git show v0.9.0:CHANGELOG.md`.

## [0.8.2] - 2026-12-18

ManyTalk 0.8.2, the 0.8 series' second patch release (the administrator's decision D198): a
process-local young space behind `--low-latency`, off by default (ADR-037), an idle trigger for the
collector, an MCP endpoint that waits without polling, and builds and loads at application size. For
macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout
10; built with rustc 1.100.1; the archives replaced 0.8.1's (D45).

### Added

- **The process-local young space, `--low-latency`** (ADR-037; D193, D195 to D197; slices WS-Y0 to
  WS-Y7): each process allocates its short-lived objects in a space of its own (`--gc-local-budget`,
  1 MiB) and collects it without stopping the others, under every executor, interpreted and
  compiled. On a heavy 1 GB MCP session no global stop over 50 ms falls inside a request. Without
  the switch the interpreter, the JIT and the suite run within 1 % of their time before it (D196).
- **The idle trigger** (ADR-032 E.10; D189; WS-K92): `serve` and `mcp` collect once when an image
  has been quiet, a collection is worthwhile and its predicted pause fits (`--gc-idle`).
- **`manytalk test --jobs N`** (WS-K86): the suite in N sessions side by side, merged as one job's.
- **The System view's pressure counters** (WS-E11): collections by trigger and by pause, the idle
  trigger, the transactions and the JIT, through `RuntimeDiagnostics` and on the page.
- The suite under varied salts (`tools/size_sweep.py --rerun`; WS-K83), and the architecture's parts
  held to the modules they describe (`tools/architecture_check.py`; D194).

### Changed

- **A process's out of memory is `ResourceExhausted` where the process was created** (D199; WS-K96);
  the main process's still ends the program.
- **Identity is the VM's** (D190; WS-K93): `==` and `~~` are answered before any lookup, no class
  but `Object` may define them, and nil, true and false are one instance each. **The `ifNil:` family
  is inlined** by both compilers (WS-K90): the suite allocates 32 % fewer words.
- **The MCP endpoint and its workspaces wait for events** (D189; WS-K89) in place of polling: a
  quiet endpoint wakes 1.2 to 2 times a second instead of 37 to 90, and the median latency falls by
  47 to 80 %.
- **At application size** (D179): the JIT's code region starts at 64 MiB and grows up to
  `--jit-code-limit`, 1 GiB (D185; WS-K80); loading classes at run time stays linear (WS-K81); Level
  0's predictor tables follow the image's size (WS-K82); a safe callable over immutable bindings
  shares one environment (WS-K91).
- **The builds and the check** (D187; WS-K84, WS-K85, WS-K87): the development build at optimisation
  level 1, the release build with thin LTO, cheaper verifiers, and `scripts/check.sh` side by side,
  about 5 minutes where it took 31. `docs/architecture.md` is an index of ten parts.

### Fixed

- **`build --project` of an application of 4 000 classes and more** (WS-K94), which ran out of its
  step budget; 30 000 classes and 300 000 methods build in 10.4 s.
- **A process's fatal VM error is reported** (WS-K96), where it settled without a word.
- **A collection's helper calling through half a published reference** (ADR-032 A.3; WS-K99), an
  LLVM miscompile seen in the heap verifier's build alone; the slot holds two words of its own now.
- **A panic of a world stop's leader ends the process** instead of hanging it (WS-K88), and
  `scripts/check.sh` runs on Windows with its temporary files on another drive and stops what it
  started on a signal.
- The Processes view's Cancel… in a narrow window; the benches under Cargo 1.100; `manytalk test`'s
  knock-ons beside a queued turn (WS-K79); several tests that failed by load or by a lucky hash.

### Known limits

What 0.9.0's entry carries over, as it was:
- **The young space is an experiment**: refused beside Level 0, either form; with the switch on, a
  store costs 2 to 5 % more under the JIT, an object 2 to 4 %, an actor's turn 7 to 8 %, the suite's
  wall 3 % (reference) to 7 % (parallel, the JIT on); Float and LargeInteger boxes stay global, a
  compaction evacuates the local spaces on the leader alone, and a worker's local pages are not
  given back on Windows.
- A one-way actor turn that fills the heap through its own frames reports its line, but its reporter
  gets no `ResourceExhausted`.
- The idle trigger has no effect on an image that polls: a browser tab's session, an MCP HTTP
  exchange in flight, `SharedQueue`'s `next` and `nextPut:`.
- A grown JIT region keeps its pages after a flush; Level 0's tables are sized when the session
  opens; `test --jobs N --parallel` gives each session the default workers.
- The selector index is not kept from change notifications (F16), and a doit's boundary warnings
  walk every class and method (F24).

0.9.0 lifted the others: the interrupt tests of `check.sh` on Windows, the missing low-space signal,
Symbol interning, the method cache and a method's installation in a large class.

The release's full entry is in its tag: `git show v0.8.2:CHANGELOG.md`.

## [0.8.1] - 2026-12-09

ManyTalk 0.8.1, a patch release of the 0.8 series (the administrator's decision D181): the JIT's
quantum as long in time as the interpreter's, the first library slices of round L, copies of shared
objects taken in one moment, and the size audit's first fixes. The JIT, Level 0's two forms and the
collector as in 0.8.0. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10; built with rustc 1.99.1; the archives replaced 0.8.0's (D45).

### Added

- **The everyday protocol of round L** (D168, D174; WS-L0 to WS-L1c; [the library
  audit](docs/maintain/archive/library-audit.md)): objects, reflection, exceptions, numbers and printing, `assert:`,
  then collections, strings and streams; `Random`, `Point`, `Bag`, `SortedCollection` and `Stack`;
  text write streams over strings answer a `StringBuilder`.
- **`ScaledDecimal` and its literal** `1.50s2` (D175, D176; WS-L1a2): an exact fraction whose scale
  governs printing alone.
- [The size-sensitivity audit](docs/maintain/archive/size-sensitivity-audit.md) (WS-K70), and the JIT-on column of
  the §34.4 checks on main (WS-P15).

### Changed

- **The specification admits scaled decimals to the baseline numeric domain** (§1.8.4, a compatible
  revision; D175).
- **The parallel executor's quantum is 8 times the steps under the JIT** (WS-J6, WS-J6b), about the
  same in time for compiled code: G.5 at 15 workers 10.06× instead of 7.39×; a doomed member of a
  transaction still notices within 1 024 steps.
- **`copy` and `deepCopy` read a shared object's state in one moment**, and `deepCopy` copies what
  the caller may read into the region its result goes to (D178, D180; WS-K72, WS-K75).
- **`ZeroDivide` is resumable**; `Exception >> description` answers the signaller's text;
  `Dictionary >> collect:` answers a dictionary with the same keys (D174 (5)); `RuntimeDiagnostics
  seed` answers a LargeInteger for a seed of 2^62 or more; `,` on Strings costs a constant number of
  steps.
- **Global lookups and the tools' walks stay linear at size** (WS-K76): `allClasses` takes 1 ms
  instead of 2.4 s at 30 000 classes. `docs/architecture.md` restructured for reading.

### Fixed

- **A transaction's read set and undo log hold each location once** (ADR-019; WS-K71, WS-K74): two
  colliding locations, re-read in turn, exhausted a parallel child.
- **Level 0's predictor gives every candidate method a record** (WS-K69), whatever the number of
  classes.
- **`manytalk test` keeps what one test leaves running from the next** and sizes its limits to the
  image (WS-K77); a class file of 20 000 methods is read in one pass (WS-K78).
- An invalid family member re-executes only after its owner has passed `#childInvalidated`
  (F-34.3-058, found by the release gate).
- `Float >> integerPart`, `//` and `rem:` by a float zero, `Dictionary >> addAll:`, `String >>
  asNumber` and write streams over new Strings failed or answered the wrong kind of value.

### Known limits

What later entries carry over, as it was:
- **A parallel callback costs more with the JIT** (ADR-036 E.6; D172): about 0.1 µs more an
  invocation, 1.2 to 1.3 times the JIT off's.
- **The JIT's longer quantum**: code that runs interpreted, is bound by calls into the runtime or
  runs compiled inside an attempt gets a quantum up to 8 times longer in time, about 58 to 75 µs.
- **A deep copy into a shared region**: `aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ]`
  raises `BoundaryViolation`.
- **A copy that reads a shared object behaves as a transaction**: it may retry without bound, an
  exception that escapes it arrives reconstructed and not resumable, a `postCopy` may run more than
  once, and a `deepCopyInto:` runs where I/O, actor requests and futures are refused.
- **Rebinding a global the runtime looks up by name stops the VM**: `Smalltalk at:
  #TransactionEffectError put: 3` ends the next use with a fatal error.
- 0.8.0's: what the JIT leaves to the interpreter, the rows it reads slower, what its gates leave,
  and the method cache.

The release's full entry is in its tag: `git show v0.8.1:CHANGELOG.md`.

## [0.8.0] - 2026-12-07

ManyTalk 0.8, the JIT's release (ADR-036; the administrator's decisions D163, D164 and D167): a
baseline JIT compiles each method and block at its first activation into arm64 code on macOS and
x86-64 code on Windows, onto the interpreter's own frames, with the interpreter's answers,
exceptions and step counts. It is on by default under the parallel executor (`--parallel`,
`--workers N`; D164 (2)), `--jit off` the opt-out; the reference executor, every session command's
default, never compiles. The interpreter itself takes about 0.70 of its time on `Plain`'s loop, and
0.7.0's known problems of the MCP commands are fixed. The language, Level 0's two forms and the
collector as in 0.7. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10; built with rustc 1.99.1; the archives replaced 0.7.0's (D45).

### Added

- **The JIT** (ADR-036; slices WS-J1a to WS-J3b3; the crate `mt-jit`): `--jit on|off` and
  `MANYTALK_JIT` for `run`, `test`, `serve`, `mcp` and `verify --fixpoint`. Templates over the
  interpreter's frame records compile slot access with ADR-002's check inline, the special
  selectors' SmallInteger and identity cases, jumps and closures; sends go through a per-worker
  inline cache, returns go on in the caller's code, and code inside a transaction's attempt is
  compiled for the attempt. `thisContext`, non-local returns and global stores stay the
  interpreter's. One code region per process (`MANYTALK_JIT_CODE_BUDGET`, 64M), W^X on macOS, a
  dual-mapped section on Windows. On one worker `Plain` takes about 0.29 of its interpreted time,
  `send` 0.08, the compiler about 0.50 (`RESULTS.md`, the J sections).
- **The JIT's correctness as gates of `scripts/check.sh`** (ADR-036 B.8, B.11), paired outcome by
  outcome with the reference executor (`tools/level0_diff.py`), and **the release gate run as the
  release ships**, the JIT on by default (ADR-036 F; WS-J5a).
- `THIRD-PARTY-NOTICES.txt` in the repository beside `LICENSE` (D161).

### Changed

- **The JIT is on by default under the parallel executor** (D164 (2)): about 64 MiB of address
  space for its code region a parallel session (commit charge on Windows); a Level 0 session and
  `--jit off` make none.
- **A cheaper interpreter step** (D164 (7); WS-T0): `Plain` at 0.70 of its time on the release
  machine, 0.83 on Windows; no row slower.
- **The ownership test inside an attempt made cheap** (WS-J3a): an attempt's own cost over the same
  loop falls from 45 % to 1.6 % on `Plain`; **`String >> at:` in constant time a character** over
  non-ASCII Strings (WS-K54).
- **The §34.4 checks' bodies are sized by their duration** (D171), and **the checks bind with the
  JIT off** (D172), the JIT-on readings recorded beside them; D38's check is 2.5× for the 0.8
  series. 0.8.0's §34.4 baseline in `RESULTS.md` (WS-P14).
- The Claude Code guide says that the plugin's server runs the reference executor and how to get
  more workers (D170); `docs/web-tools.md` in two parts with screenshots (WS-K57).

### Removed

- Support for 0.7.x (D45).

### Fixed

- **0.7.0's MCP problems** (D160; WS-MC5): a method whose source begins with a comment is written
  to a Tonel file the next start reads (wrong since 0.1.0), and the writer refuses text that would
  not read back; the browser tab outlives a rewind; checkpoints close their own unit.
- `manytalk test` honours `isAbstract` and `testSelectors` (WS-K64); a `manytalk mcp` whose input
  ended no longer waits forever for a hung image (WS-K63); on macOS a read of a socket shut both
  ways answers the buffered bytes (WS-K55); several tests made independent of their neighbours.

### Security

- **A killed or crashed server's token files are removed at the next start** (WS-K53), and
  `manytalk mcp header` refuses a dead server's token.

### Known limits

The limits 0.8.1's entry carries over, as they were: what the JIT leaves to the interpreter (the
reference executor and Level 0 never compile; only macOS on arm64 and Windows on x86-64 compile),
the rows the JIT reads slower (an attempt's entry, callbacks entered anew), what the JIT's gates
leave, and the method cache's costs. The rest as in 0.7: the MCP commands' guards are a mistake
guard, not a sandbox (D143, D149); a termination signal that reaches `manytalk mcp` before its
reader has seen the input's end is taken as one before the end, and the calls queued behind the one
under way are not answered (MCP's shutdown, which waits, finishes them); every collection stops the
world, compaction's pauses run 2 to 3 times a copy's, and the frozen code region folds new code in
only at a re-form; what 0.8 leaves out is the staged-conformance statement's
(`docs/conformance.md`). G.5's JIT-on reading below 8× and Level 0's predictor following the
image's layout were lifted in 0.8.1.

The release's full entry is in its tag: `git show v0.8.0:CHANGELOG.md`.

## [0.7.0] - 2026-11-29

ManyTalk 0.7, MCP's own release (ADR-035; the administrator's decisions D136, question 4, and
D148): the MCP commands with which Claude Code — or any MCP client — develops an application in a
live image, a preview in 0.6, are released, and the method cache chooses its sets by the selector's
identity hash (D153); the language, Level 0's two forms and the collector as in 0.6. For macOS on
Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in
0.6. The archives `manytalk-0.7.0-macos-arm64.tar.gz` and `manytalk-0.7.0-windows-x86_64.zip`,
which add `THIRD-PARTY-NOTICES.txt` (D154), replaced 0.6.0's (D45).

### Added

- **A read-only process takes writing over when the writer ends** (ADR-035 K.7; D140; 0.6.0's
  known limit): a second `manytalk mcp --project` or `serve --project` takes the project's lock
  once the writer stopped, crashed or was killed, and opens the change journal before it writes;
  `image_info` names the writer before (`tookOverFrom`).
- **Packages edited in the browser and taken in from disk** (ADR-035 K.3, K.4, K.8): Edit package…
  edits a package's requirements and comment, and `adopt_changes`, on the user's yes, and Load from
  disk… take a `package.st` changed on disk in through the package manager's checks.
- **A third-party notice in both release archives** (D154; ADR-021 G.1 as amended):
  `THIRD-PARTY-NOTICES.txt` beside `LICENSE`, which `scripts/package.sh` generates from the
  toolchain's own records (`tools/third_party_notices.py`), refusing a binary that links a crate, a
  version or a toolchain the notice does not cover. ManyTalk links no crates.io crate.

### Changed

- **The MCP commands are no longer a preview** (ADR-035; D136, question 4): `manytalk mcp`,
  `serve --mcp`, their tools (toolset 2), the plugin `manytalk`, recovery, supervision and the
  several writers as 0.6.0 brought them, with the additions above; the guide [Developing
  applications with Claude Code](docs/use/claude-code.md) is the release's.
- **The method cache: 1 024 sets of two ways, chosen by the selector's identity hash** (ADR-026 B.5
  as amended for 0.7.0; D153, D159), where 1 024 entries were direct-mapped by a hash of the
  receiver's class and the selector's address: on 0.6.0's image the reference suite's misses fall
  from 6.5 to 12.7 million to 1.90 to 1.91 million, and on the release machine the suites run at
  0.979 to 0.988 of 0.6.0's time.

### Fixed

- **The `Plain` loop's cost with the frozen code region** (0.6.0's known limit; D152, D153): the
  loop runs at `on` at 0.995 to 1.010 of its time at `off` on the release machine, where 0.6.0
  read 1.12 to 1.14.
- On Windows a same-size rewrite within one clock tick of the image's own write is no longer
  missed (ADR-035 K.8, J.7; 0.6.0's known limit): a stamp is trusted only when read two seconds or
  more after the file's last write.

### Security

- **On Windows the change journal is its user's alone wherever the project lies** (ADR-035 J.8):
  every start of `manytalk mcp --project` and `serve --project --mcp` checks and repairs its
  access; the guarantee is the journal's own, not the project folder's.

### Known limits

- The MCP commands' problems the administrator's walkthrough found (D155, D160) — among them a
  method whose source begins with a comment, written to a Tonel file the next start could not read
  (since 0.1.0) — and the token files a crash or `SIGKILL` left were fixed in 0.8.0 (WS-MC5,
  WS-K53). The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.7.0:CHANGELOG.md`.

## [0.6.0] - 2026-11-26

ManyTalk 0.6 (ADR-033's stage C, the engine plan's step RZB): the frozen code region — the image's
code laid out at the load in a region no collection copies or traces, on by default — with its
re-form; and, as a preview, the MCP commands with which Claude Code develops an application in a
live image. The language and Level 0's two forms as in 0.5; for macOS on Apple Silicon and Windows
11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.5. The archives
`manytalk-0.6.0-macos-arm64.tar.gz` and `manytalk-0.6.0-windows-x86_64.zip`, which add
`claude-code/`, replaced 0.5.0's (D45); the release was accepted by the administrator (D151).

### Added

- **The frozen code region** (ADR-033 stage C, G.1 to G.10 and H; the administrator's decisions
  D133, D135 and D136): the image's code — its methods and blocks, their literals, the Symbols and
  the completed values, 15.55 MiB for the kernel image — is laid out at the load in a region no
  collection copies or traces, no store barrier added, its code immutable by construction (G.4); on
  the release machine small programs copy 5 to 22 % of the MiB they copy without it at every
  collection. `--gc-frozen-code on|off` chooses; `RuntimeDiagnostics frozenCode` answers its record.
- **The re-form**, `RuntimeDiagnostics collectCodeGarbage` (ADR-033 G.7, H.9; D136), reclaims the
  methods replaced since the load and what only they reached, and folds the code installed since in.
- **The MCP commands, a preview** (ADR-035; D119, D122 and D136, question 4), released in 0.7.0:
  `manytalk mcp` over standard input and output (D127), `serve --mcp` on `POST /mcp`, 37 tools, the
  Claude Code plugin `manytalk` in `claude-code/` with its guide [Developing applications with
  Claude Code](docs/use/claude-code.md), recovery from the change journal and supervision (J, J.6).
- **Several writers on one image** (ADR-035 K; D139, D140 and D142 to D146): every code change is
  named after its writer, a write over another writer's version asks the user (D145), and the
  browser's views follow the image's code, a conflict opening a compare view (K.3; D147).

### Changed

- **The compaction's slide bounds its chains of waits** (ADR-034 A.4 as amended; D132), so that a
  heap that slides nearly whole no longer slides near one thread's rate (0.5.0's known limit).
- **A method is installed only in the class it was compiled for or a subclass of it** (D141;
  §28.3): `addSelector:withMethod:` refuses any other with `InvalidArgument`, before any effect.
- `manytalk serve` checks `Host` and `Origin` on every request before a token is read, and removes
  its token files on `SIGINT`, `SIGTERM` and `SIGHUP` (D134, D139).

### Fixed

- A settlement held at a scripted checkpoint resumes on the hold's release only (slice WS-K28;
  0.5.0's known limit, D128); on macOS a heap made after another was dropped in the same process
  no longer makes its semispaces resident whole (D130); a class whose class side overrides a
  message of the reflective protocol is browsed, edited and saved like any other (slices WS-K43,
  WS-K44; ADR-021 C.4 to C.6).

### Security

- **Trusted primitives take what they trust by identity, never by class or shape** (§28.2, §28.3,
  §4.13.3, §4.14.5; slices WS-K33, WS-K34 and WS-K40), and a request body or a WebSocket payload is
  read in time proportional to its length (slice WS-MC3b), both in every release since 0.1.0;
  connections that send nothing no longer take a server's descriptors or its accept (WS-RJ3).

### Known limits

- The `Plain` loop ran about 14 % longer with the region on the release machine, a collision in
  the method cache (D152; slice WS-PL1), fixed in 0.7.0 (D153). The region's own limits (D138) and
  the others that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.6.0:CHANGELOG.md`.

## [0.5.0] - 2026-11-21

ManyTalk 0.5 (ADR-034's build, the engine plan's step RC): sliding compaction beside 0.4's parallel
copy, the commit charge bounded on Windows, the collector's settings changed at run time and
application projects, with the language and Level 0's two forms as in 0.4; for macOS on Apple
Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.4.
The archives `manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip` replaced
0.4.0's (D45). ADR-034 was accepted as built (the administrator's decision D129).

### Added

- **Sliding compaction** (ADR-034 A; the administrator's decisions D102 and D104): a full
  collection may compact the heap in place — a parallel mark into a bitmap of live words, new
  addresses from prefix sums over regions and blocks (side tables of 2.2 % of the carved words, no
  forwarding word), the regions slid in the order their waits allow —, stopping the world as the
  copy does, with no barrier and the same layout at any thread count. `--gc-compact` chooses
  `never`, `auto` (the default, below) or `always`; `RuntimeDiagnostics collectGarbageCompacting`
  (D117) is a requested collection that compacts and gives memory back.
- **The collector's settings at run time** (ADR-032 B, D.4 and ADR-034 B.1 as amended; D120):
  `RuntimeDiagnostics copyThreads:` and `compactionSetting:`, which any code of the image may call.
- **Application projects** (ADR-035 B; D119, D121): a directory with a `project.st` whose packages
  build over the kernel's corpus (`--project <dir>`, `--kernel <dir>`); an extension of a kernel
  class adds only selectors the class does not understand (D121). The example is `examples/shapes`.
- **The System reporter** (slice WS-E10.2), **the browser's pane menus** (slice WS-E10.1) and
  **[the command line](docs/use/cli.md)**, a page of its own that `tools/cli_doc_check.py` checks.
- **The store site** (ADR-033 B; D101; slice WS-Z0): every store of an oop slot passes
  `SharedHeap::store_site`, shipped as a no-op, which the test build `barrier-verify` checks.
- The §34.4 baseline of 0.5.0 (slice WS-P11), the release gate's three checks 9.90×, 8.87× and
  6.12× cold; ADR-035 Proposed (D119, D122), its MCP endpoint in the image, not yet reachable.

### Changed

- **`--gc-compact auto` is the default** (ADR-034 B, C; D104, D113 and D116): a full collection
  compacts where its copy would not fit under the ceiling, so `--heap-limit` holds a live set up to
  about 98 % of itself where the copy held half; while the threshold stays within half the ceiling
  less a few MiB the heap copies as in 0.4. A ceiling is refused only below about 1.02 times the
  image, where 0.4 needed twice the image.
- **On Windows the ceiling bounds the commit charge too** (ADR-034 C.6, ADR-024 B.6; D124, D125):
  under `--gc-compact never` at `--heap-limit 1G` with a thousand attempts open 0.4 committed
  2.1 GiB with about 200 MiB touched, 0.5 about 1.1 GiB. `--zeroed-semispaces` holds half the
  ceiling a semispace, its commit the ceiling's, 2 GiB at most, where it was 4.3 GiB (D126).
- **Options that change nothing are usage errors**, exit status 2 (ADR-011 A's amendment; slice
  WS-K25); on Windows the default workers stay one processor group's processors less one (D123).

### Fixed

- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5,
  C.3, J.2; slice WS-K23): a test counted one grant too many, the commit right, since 0.1.0.
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4
  as amended; slice WS-R1P.10; 0.4.0's known limit): G.2's graph of 128 MiB pauses 5.19 ms at 15
  copy threads on the release machine, where 0.4.0 paused 375 ms.

### Known limits

- Where the heap compacts, its pauses are longer than a copy's (ADR-034; D104). A heap that slid
  nearly whole waited in one long chain and a leftover wake-up could pass a scripted checkpoint
  (D128), both fixed in 0.6.0 (D132, WS-K28). The limits that still hold are in 0.8.1's and 0.8.0's
  entries.

The release's full entry is in its tag: `git show v0.5.0:CHANGELOG.md`.

## [0.4.0] - 2026-11-17

ManyTalk 0.4 (ADR-032's build, the engine plan's step R1P): the parallel copying collector, with the
language, the tools and Level 0's two forms as in 0.3; for macOS on Apple Silicon and Windows 11 on
x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.3. The archives
`manytalk-0.4.0-macos-arm64.tar.gz` and `manytalk-0.4.0-windows-x86_64.zip` replaced 0.3.0's (D45).
ADR-031 and ADR-032 were accepted as built (the administrator's decision D111).

### Added

- **The parallel copying collector** (ADR-032 A to C; D93, D94): every collection still stops the
  world, and its copy is made by the stopped workers and the heap's copy threads together, under
  either executor and on both platforms, the program paying no barrier. Against the administrator's
  50 ms and 5 % (D92) the default passed every counted sample but one on three machines; the churn
  over 512 MiB live paused 32.87 ms a collection on the release machine, where 0.3 paused 232.67 ms.
- **The count-up at every start** (ADR-032 D.3 to D.8; D94 to D98), choosing the copy threads per
  collection, about 11 ms of a start on the release machine; `--gc-threads` and `--gc-placement` its
  overrides, `RuntimeDiagnostics copyThreads` its record. **The heap rule** (E; D92, D94): pauses
  near 2.5 % of the time under a ceiling of a quarter of physical memory, `--heap-limit` the ceiling
  and `--heap-fixed` the hold. `mt-platform`'s foreign functions on macOS and Linux (D.8).
- The collector's checks as the release gate's step 1d; the collector's evidence round in
  `RESULTS.md` (ADR-030, ADR-030A, ADR-031; D82 to D93), which parked the concurrent collector; the
  §34.4 baseline of 0.4.0 over two code layouts, D39's checks 9.66×, 8.84× and 5.27× cold (D110).
- The Level 0 levers' study, closed without building (ADR-029; D78 to D81); ADR-033 (zoning) and
  ADR-034 (sliding compaction) Proposed, and `docs/engine-plan.md`, the collector before the JIT
  (D82).

### Changed

- The reference executor copies with threads too, a collection falling at the same point of a run
  at any thread count, so a seed repeats (ADR-032 C); under either Level 0 form it copies at one
  thread. `RuntimeDiagnostics levelZero`'s record has 30 fields (ADR-029 K row 10).

### Removed

- The serial copy as a shipped path, kept for the tests and the oracle build (ADR-032 A.2); support
  for 0.3.x (D45).

### Fixed

- A frame's stack slots no longer kept its temporaries' old values alive once the frame was
  materialised into a `Context` (ADR-032 F item 1); four tests' assumptions (WS-K16, ADR-029 K row
  7, two of `Level0ProgressTest`'s), the runtime unchanged.

### Known limits

- One broad Level 0 test's ordering check failed one seed of 1000 in the Windows gate, the test's
  assumption (D111); fixed in 0.5.0 (WS-K19). The limits that still hold are in 0.8.1's and 0.8.0's
  entries.

The release's full entry is in its tag: `git show v0.4.0:CHANGELOG.md`.

## [0.3.0] - 2026-11-10

ManyTalk 0.3 (milestone M9; ADR-028): the reference language and restricted Level 0 behind
`--level0` as in 0.2, and broader Level 0 (specification stage 8) behind `--level0=broad`, off by
default (D74, D76); for macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10 as in 0.2. The archives `manytalk-0.3.0-macos-arm64.tar.gz` and
`manytalk-0.3.0-windows-x86_64.zip` replaced 0.2.2's (D45).

### Added

- **Broader Level 0**: while a method's pure sends run ahead on helper workers, the method runs on
  past its stores as a chain of at most eight segments, validated whole at an observation or a
  barrier, then released in issue order, or the first segment that can no longer be justified
  recovered and run again inline (§23.7, §24, §26); on 15 workers 3.05× for four and 4.84× for
  eight independent pure sends of 100 µs separated by stores. A predictor for segments learns by
  site (ADR-028 J.4).
- The stage-8 gate, `scripts/stage8-gate.sh`, the release gate's step 1c; the §34.4 baseline of
  0.3.0 over two code layouts, D39's checks 9.40×, 8.43× and 5.35× cold.

### Changed

- The interpreter's `step` has one outcome fewer in every mode's dispatch (D76): the `Plain` loop
  1.48 % faster with the flag off.

### Known limits

- `--level0`'s idle cost, about 3 % against ADR-022 G.5's 2 %, was accepted for 0.3.0 alone (D76,
  D77); 0.4.0 reads +3.29 %, to be read again in the tuning after the collector and the JIT (D82).
  The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.3.0:CHANGELOG.md`.

## [0.2.2] - 2026-11-07

ManyTalk 0.2.2, a patch release of 0.2 at the end of the round "the levers' follow-ups" (ADR-027;
D69): the language, the tools and the formats as in 0.2.1 (image format 1, bytecode 2, runtime
layout 10), for macOS on Apple Silicon and Windows 11 on x86_64. Thin and fat LTO were measured on
both machines and not kept. The archives `manytalk-0.2.2-macos-arm64.tar.gz` and
`manytalk-0.2.2-windows-x86_64.zip` replaced 0.2.1's.

### Added

- `--zeroed-semispaces`, a run-time option of the Windows build, off by default: both semispaces
  committed at once, about 4 GiB per process (D62, D69).
- The §34.4 baseline of 0.2.2 over two code layouts: D39's checks 10.02×, 8.75× and 5.51× cold.

### Changed

- On Windows alone the heap's access path: a semispace's reservation lends the words below its bump
  pointer, so that a word access no longer calls into the platform crate; on the administrator's
  Windows machine the interpreter's loops at 0.726 and 0.723 of the round's base at two code
  layouts, the reference suite at 0.794 and 0.793. The release machine's code is unchanged.

The release's full entry is in its tag: `git show v0.2.2:CHANGELOG.md`.

## [0.2.1] - 2026-11-06

ManyTalk 0.2.1, a patch release of 0.2 at the end of the round "the platform levers" (ADR-026;
D62), after the platform study (ADR-025, measuring only): the language, the tools and the formats
as in 0.2.0 (image format 1, bytecode 2, runtime layout 10), for macOS on Apple Silicon and Windows
11 on x86_64. Two of the round's five levers are kept; the heap's access path (D65), the segment
heap and a larger method cache were measured and not kept. The archives
`manytalk-0.2.1-macos-arm64.tar.gz` and `manytalk-0.2.1-windows-x86_64.zip` replaced 0.2.0's.

### Added

- The platform study's kit, `tools/platform_study.py` and the bench `platform_costs`, and its
  readings on the release machine and the administrator's Windows and Linux machines, with the
  placement follow-up, in `crates/mt-conformance/benches/RESULTS.md` (data, not checks).
- The §34.4 baseline of 0.2.1, for the first time over two code layouts: D39's checks 9.76×, 8.72×
  and 5.52× cold.

### Changed

- The release build in one codegen unit (D64): the interpreter's loops at 0.956 and 0.927 of the
  round's base at the release machine's two code layouts, a clean build about 2.1 times as long;
  development's optimised commands build with `--profile optimised`.
- On Windows a timer thread ends the monotonic clock's sleeps (D62): `SystemClock sleepMillis: 1`
  lasts about 2 ms in place of the system's 15.6 ms tick.

The release's full entry is in its tag: `git show v0.2.1:CHANGELOG.md`.

## [0.2.0] - 2026-11-02

ManyTalk 0.2 (milestone M8; ADR-022 to ADR-024): the reference language as in 0.1, and restricted
Level 0 (specification stage 7) behind `--level0`, off by default (D49); for macOS on Apple Silicon
and, new, Windows 11 on x86_64. Runtime layout version 10, so an image of 0.1 is rebuilt; image
format 1 and bytecode 2. The archives `manytalk-0.2.0-macos-arm64.tar.gz` and
`manytalk-0.2.0-windows-x86_64.zip`.

### Added

- **Restricted Level 0**: a send of a pure method may run ahead on another worker as a speculative
  attempt, its result waited for where it is first used; an attempt reads only immutable data and
  what it allocated, anything else dropping it before any effect and the send running again in its
  place (§21.4). The stage-7 gate, `scripts/stage7-gate.sh`, checks it against the reference
  executor; on 15 workers four and eight independent pure sends of 100 µs ran 3.1× and 5.1× faster.
- **Weak references** (ADR-023): `WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary` and
  `Ephemeron`; the symbol table drops the Symbols nothing uses, and an idle actor nothing reaches
  is reclaimed.
- **The Windows version** (ADR-024; D52): `manytalk.exe`, Windows' system calls behind safe
  wrappers in the crate `mt-platform`.
- Durable browser sessions (D42), Implementors and Senders, the Workers column (D43) and the tools
  0.1 left out; a literal `under:` plan built once; retired region tags issued again.

### Known limits

- Broader Level 0 was left out (in 0.3.0), and a short sleep on Windows lasted the system's 15.6 ms
  tick (resolved in 0.2.1). The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.2.0:CHANGELOG.md`.

## [0.1.0] - 2026-10-28

ManyTalk 0.1 (milestones M0 to M7; ADR-001 to ADR-021), the first outcome of the mission
statement: a Smalltalk image corpus and a VM for macOS on Apple Silicon, the reference language of
the Foundation Specification, stages 1 to 6 under both executors, Level 0 disabled; bytecode 2 and
runtime layout 9. The archive: `manytalk-0.1.0-macos-arm64.tar.gz`.

### Added

- M0 to M6 (2026-10-17 to 2026-10-23), stages 1 to 6: the corpus compiled by the Rust compiler
  into an image, the interpreter and process-owned regions behind the access barrier (M1); the
  seeded reference executor and the parallel executor, futures, tasks and shared storage (M2);
  actors (M3); structured execution with grants, borrows and allocation leases (M4); transactions
  (M5); closed parallel transactions (M6).
- M7: the in-image compiler at the bootstrap fixpoint (`manytalk verify --fixpoint`), code
  modification through `PackageManager`, the editing browser, the staged-conformance statement and
  the release gate, `scripts/release-gate.sh`, its three checks at 10.26×, 8.81× and 5.72× on the
  release tree.

### Known limits

- Restricted Level 0 and the Windows version came in 0.2.0, broader Level 0 in 0.3.0; 0.2.0 also
  built the tools cut to 0.1.x, a literal plan built once, the region tags' reissue and a cheaper
  member of a large structured operation, and closed the administrator's 8× target (D46). The limits
  that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
