# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

**Rebuild your images.** The image format is 4 and the runtime layout 16. An image of 0.10 is
refused with the command to run, `manytalk build`; and 0.10 refuses an image of this version.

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
(`TransactionFailure`, was `CannotReturn`). Each has its entry below. `manytalk build` refuses an application that
adds `whenUnreachableDo:` to `Object`, or a variable `bodyFailure` to a subclass of `StructuredFailure` (such as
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
[ADR-T01](docs/adr/ADR-T01-tessera-remote-objects.md), whose table F names each item). It brings new classes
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
- **`manytalk run` for programs that stay up** (H12; [docs/cli.md](docs/cli.md#a-long-running-process)).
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

### Added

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
  global binding keeps](docs/programming-model/61-actor-nobody-holds.md).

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
  0.10.0 `atomic:` answered the value of that action, and the program went on without what the transaction had
  written. Now the expression signals `TransactionFailure`. For `Exception new signal`, and for a class of your
  own without an escape schema, its `tag` is the name of the class, its `reason` is `#descriptive`, and it has no
  `cause`. An exception that leaves the transaction as itself, such as a `Warning`, is its `cause`, and the
  `reason` is `#defaultActionReturned`.

  ```smalltalk
  Transaction atomic: [ cell at: 1 put: 1. Exception new signal. 5 ]
  Transaction atomic: [ [ Warning signal: 'low' ] on: Warning do: [ :e | e pass ] ]
  Transaction atomic: [ [ MyNote signal ] on: MyNote do: [ :e | e pass ] ]    "a Notification without a schema"
  ```

  | | Up to 0.10.0 | Now |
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

  In a cleanup block of the handler itself: this answered `#second` in 0.10.0 and answers `#first` now, also where
  a further handler, set up within that cleanup block, has the `^` (F-34.3-885). If the
  other value is meant, put it into the handler's own `^`. So it is in a cleanup block of a handler that has
  passed the signal on to that one with `pass` or `outer`. And in a cleanup block within a further
  `TaskScope run:` that the cleanup block of the body has opened: there the handler's transfer was lost, and
  the `ScopeFailure` came. And between two failing bodies, the inner scope in a cleanup block of the outer one
  (F-34.3-870): a restart leaves both, and a handler within that cleanup block takes a signal of the inner body
  and has a `^` that would leave the block. 0.10.0 dropped the `^` and the restart with it, and the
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

### Fixed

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
  each `control footprint` stayed until the program ended. Those of a process or an actor that has ended
  are freed now. `isValid` keeps the answer it had.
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
  F-34.3-865, F-34.3-866; ADR-011's amendment; 0.9.3 and before too). A child can signal an exception that lies in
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
  once. A shared storage's control does the same. `registeredFootprints` answers what it did. In
  0.10.0 and before too.
- **`wholeRegionFootprint` may be asked for as often as a program likes** (§4.13.4; ADR-018 B.3). Each call
  left a record in the runtime for as long as the region was there, for a shared region until the program's
  end. A region has one now, and each call still answers a descriptor of its own. In 0.10.0 and before too.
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
  main process both still end the program. In 0.10.1 and before.
- **A future or a task refuses a block that takes arguments** (§6.8.2, §4.11.4; ADR-011's amendment to C.4).
  `[ :x | x ] future`, `futureSupervised`, `Task execute:` and their other forms signal `InvalidArgument` in the
  process that sends them, before there is a child: "a future or a task takes a block of no argument". In 0.10.1
  and before this ended that process, the main process with the whole program, and no handler and no `ensure:`
  block ran. `parallelSort:` refuses a block that does not take two arguments in the same way, however many
  elements there are. It failed with a `CollectionFailure`, or not at all where there was nothing to compare.
  Forks, scopes, transactions and the other parallel operations asked already.
- **The context of a block has a selector and prints** (§28.1; ADR-011's amendment on what identifies an
  activation). `thisContext printString` inside a block, and `selector` of such a context, ended in "Message
  not understood: selector". `selector` answers that of the method the block is written in now, and the context
  prints as `[] in OrderedCollection>>collect:`, in a future, a fork and a parallel callback too. The context of
  a method prints as before. In 0.10.1 and before.
- **When a cancel has ended an `inspect`, nothing more of it begins** (ADR-035 E.4). A call of several requests, `inspect` or
  `release`, could begin its next one in the moment after its cancel had ended the running one, by the client, by the
  limit or by `cancel_evaluation`. Printing an object of yours then began once more and was stopped at once.
  In 0.9.1 to 0.10.1.
- **Every progress that an MCP call reports is above the one before** (ADR-035 E.4), as the protocol wants it, also where two
  reports come within one second. They come five seconds apart, so nobody will have seen two alike. In 0.10.1 and before.
- **A process that runs for long does not run out of numbers for its connections** (ADR-008). Every listener and
  every connection has one, by which the image's `NetListener` and `NetSocket` name it. They had 32 bits and began
  again after 2³², which a thousand connections a second reach in 50 days; a new connection could then take the
  place of one that was still open. They have 64 bits now.
- **`manytalk convert --initialised` converts a first statement whose value has a first statement of its own to fold**
  (ADR-012), as in `| a | a := [ | b | b := 1. b ] value. ^ a`. It ended with a panic and wrote nothing; the value takes
  along now what is folded within it, however deep. In 0.10.1 and before.

### Known limits

- **The descriptor of a shared storage's footprint keeps the storage in memory** until the storage's manager has ended
  (§4.12.4), one in the summary of an old offer as well. Let go of it, or of the offer, when it is no longer needed.
- **A program that registers subregions of a shared region without end runs out of the numbers for them** (§4.13.5; see the entry on
  the members of an unregistered subregion): at a thousand registrations a second after about fifty days. In 0.10.0 too. Keep a
  division registered as long as it stays the same.
- **An object that dies as a member of a subregion that has ended keeps the runtime's record of that subregion** for as long as the
  region is there (ADR-018's amendment on the members of an ended registration). It is small, and it goes when every member has
  been registered anew. In 0.10.0 the record of every ended subregion stayed.
- **Two children that borrow the same union of many ranges of a shared storage for reading**: the return of the first takes time
  in proportion to the square of the ranges, and others that register, lend or return wait for it. Lend one longer range, or the
  whole storage, where that will do (ADR-018's amendment on the loans of a part).
- **The new specification is not met as a whole**: the 95 known deviations and the facilities left out are in
  [the staged-conformance statement](docs/conformance.md#the-staged-conformance-statement-of-manytalk-010).
- **An answer plan cannot resume an error or a warning of ManyTalk's own classes**, such as `ZeroDivide`: a plan and a
  supervised child see `#resume` only where the class's escape schema declares a resumption value, and none of
  them does. `AnswerPlan on: ZeroDivide choose: #resume with: { 0 }` is accepted and never applies. Offer a restart
  around the expression, `[ a / b ] withRestart: #useValue offering: { #value -> #scalar } do: [ :value | value ]`,
  and choose that. A handler in the process itself resumes them as before.
- **Short pieces of work inside one transaction scale less than we want** (D242): the 0.10 series is held to
  2.5 times one worker's speed on 15 workers, as 0.9 was; 5 times stays an open target.
- **A worker can still hold up the processes in its queue while every other worker is busy** (§27.2):
  during one long computation in the runtime, such as the product of two very large integers; during
  a call when no other worker is free of such calls, with `--workers 1` for example; and while `serve`
  and `mcp` do their own work between two turns of the program. And a garbage collection waits for a call
  that reads the clock, asks for random bytes, opens a listener, closes a connection, or writes to the
  change journal or to a file under a sources root: if one comes while such a call hangs, every process
  stands still until the call returns. Ordinary network traffic, accepting, reading and writing, holds up
  no worker and no collection.
- **A value under construction that its owner completes while a transaction of another process already holds
  a reference to it** is read as completed there, whatever that transaction read before (§3.4.1, §16.3).
  Pass a value on only when it is complete; one made by its class's constructor always is.
- **A `Fraction` divided by zero cannot be resumed with a number** (§5.5.5): `[ (1 / 2) / 0 ] on: ZeroDivide do: [ :e |
  e resume: 5 ]` signals `MessageNotUnderstood` for `reduced`, and `e dividend` answers 1 and not 1/2. Leave the handler
  with `return:`. Integers and Floats are resumed as they should be.
- **A shared region stays until the program ends**, also when nothing refers to it any more (§4.13): a few hundred bytes
  each, and whatever is registered in it. A server that makes one for every request grows by that. Make it once and
  use it again. And the manager of a shared storage keeps a record of every `footprint` it has asked the control for,
  until it ends. Shared storages themselves and the regions of a process or an actor go when they are done with.
- **Four of 0.10.1's limits below hold here too:** source text that nests very deep or chains very long, `on:do:` with something
  that is no exception class, loops nested more than about a dozen deep in one method, and that others can read the name that a
  process gives itself in a transaction before the transaction has ended. Its other two are lifted.
- 0.9.1's, 0.9.0's and 0.8.2's limits below that still hold. 0.10.0's others are lifted.

## [0.10.1] - 2026-12-28

ManyTalk 0.10.1, the 0.10 series' first patch release (the administrator's decision D258): 0.10.0 with
repairs, cut from its tag. **Whoever runs 0.10.0 should update.** The review of 0.11's first part found ways
by which something of an unfinished transaction or of another process got out, or by which one process ended
or held up the whole program: by the name that a process gives itself in a transaction, by a restart whose
name or report is another object than it says, by text whose bytes are none, by a method put together by
hand, and by numbers that a long session uses up. An ordinary program meets the first and the last of them;
the others need an object that answers for what it isn't, or that was written by reflection. Besides, a
method's name may begin with any letter, and very large projects start.

**Programs and images of 0.10.0 run as they are**: image format 3, bytecode 2 and runtime layout 14, as there;
the repairs of the library's own methods come with a rebuilt image (`manytalk build`, or `build --project` for
an application's). Coming from 0.9, read "What to change in a program of 0.9" under 0.10.0, below.

For macOS on Apple Silicon and Windows 11 on x86_64. Built with rustc 1.100.1 (20ddd0171 2026-11-25) on both
platforms; the archives `manytalk-0.10.1-macos-arm64.tar.gz` and `manytalk-0.10.1-windows-x86_64.zip`, which
replace 0.10.0's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents, each with
its SHA-256 beside it.

### Fixed

- **The tag and the origin of a `TransactionFailure` that leaves a further transaction are the image's own
  Symbols** (§1.1, §19.11.5; ADR-019 L.6), whoever made those of the failure that leaves.
- **A restart's name, report, declaration and block are checked where the runtime takes them** (§5.5.2,
  §19.12.2; ADR-040 A). The name is a completed Symbol, the report nil or a completed String, of a subclass too if
  its bytes are characters, and the declaration is what `withRestart:offering:do:` describes. The runtime decides that by
  their classes. Anything else is `InvalidArgument`, and the protected block does not run. A name is compared by
  its characters, wherever the Symbol comes from: by a handler, by an answer plan and by the restart itself.
- **An answer plan is made of completed Symbols and integers alone** (§19.12.6; ADR-041 F). A kind, a name or a
  bound that is still under construction is `InvalidArgument` where the plan is made.
- **A message to an actor has a completed Symbol as its selector** (§15.1; ADR-017 B.2). A send or a request
  with one that is still under construction is `InvalidArgument`, and nothing is accepted.
- **A process keeps a copy of the name that it gives itself** (`Process >> name:`; §1.8, §8.11.7; ADR-019 C.6). The
  name is a completed String, as every literal is and what `,`, `printString` and a stream answer. Anything else
  is `InvalidArgument`, a String still under construction too, and the process keeps the name it had; it was
  `OwnershipError`, or taken. The copy is made outside the running transaction, and an abort gives the process its
  old name back as before. Where the heap has no room for the copy, the process gets `ResourceExhausted`.
- **A String or a Symbol made of bytes that are no text is an error that a program can handle** (§1.9.1,
  §19.11.6). A String that `basicNew:` has made can hold any bytes until it is completed. Where such bytes
  were no UTF-8, `asSymbol` ended the whole run with a "fatal interpreter error", and no handler and no
  `ensure:` ran. So did `asString` and `printString` of a Symbol made in the same way. Now they signal
  `ValueConstructionError`, as `complete` does, in the process that asks. A failure that holds a
  `StringBuilder` with such bytes had the same end when it left a transaction. It is delivered now, and its
  description of the builder lists no fields. In 0.10.0 and 0.9.3.
- **A method's name may begin with any letter**, `änder` or `ändere:zu:` (ADR-021). Until now such a method
  could not be installed: `manytalk build` stopped with "cannot install #'änder' in Konto", and so did a save
  in the browser. `perform:` and requests to actors refused these names too. Names of one keyword such as
  `ändere:`, and names with other letters further on, such as `größe`, always worked. In 0.10.0 and before.
- **A method with fewer arguments than its primitive takes runs its body** (ADR-011). A method that declares
  `<primitive: #basicAtPut>`, for example, has at least two arguments; otherwise the primitive does not run.
  The compilers accept such a method and say nothing. In 0.10.0 and before the primitive ran without its
  arguments. The library has no such method.
- **The verifier checks the number of arguments of every send** (ADR-005). A method that a program assembles
  from a `MethodModel` is refused with a `CompilationError` when a send in it, to `super` as well, has another
  number of arguments than its selector takes, or when it makes a block with copied values. Nothing that a
  compiler makes is refused. In 0.10.0 and before such a model was accepted.
- **A session that has used up its region numbers or its footprint numbers ends with a message** (ADR-018 G.3). It
  has 4,294,967,295 of each, less the few regions of its image. Each actor takes a region number, and so does each
  future and each task that allocates, and each region that a program creates; the children of a task scope and of a
  parallel operation take none, unless they are given private allocation (`AllocationRequest private`). Each
  footprint takes a number: a registered range or subregion, a union, the footprint of a whole region or shared
  storage each time it is asked for, and a temporary one. At 100,000 a second they last twelve hours. In 0.10.0 the
  numbers began again at 0: the region of everything shared then belonged to one process, and an old descriptor
  could be valid again. Start the session again before that.
- **A session no longer fails at its 2,147,483,649th task scope** (ADR-011 C.3). Every task scope, future, task,
  lease, transfer endpoint and offer has a slot in the runtime's ledger, and a program that makes one after the other
  uses the same slot again and again, or up to sixteen in turn for futures and tasks. After 2,147,483,648 uses, 25
  days at a thousand a second, the next one ended its process with a fatal error such as "scope index does not
  pack", and so did every one after it, until the session was started again. In 0.10.0 and before. A slot is replaced
  now long before that.
- **`manytalk serve` and `manytalk mcp` come up with a large project whose sources take long to store** (ADR-035
  J.6). The first start of a project stores a copy of every source file, and until that is done the image answers
  nobody. With some thousand files, or fewer on a busy disk, `serve` took it for hung after 30 s if somebody
  connected meanwhile, and both commands after about a minute if a call was waiting; under `mcp` the client's
  `initialize` always is. The image was started again, began to store from the first file, and after three
  restarts the command gave up. Now the time of such work, and of a long garbage collection, does not count, up
  to 120 s. In 0.10.0 and 0.9.2 start such a project once with
  `MANYTALK_SUPERVISOR_LIMITS=accept=120,call=120`; that start can take over a minute, and later ones do not
  need it.

### Known limits

- **Source text that nests very deep, or chains very long, ends the whole program**, with a stack overflow in the
  compiler and not with a `CompilationError`: when a worker compiles it, from somewhere above 700 nested
  parentheses or 2,000 binary messages in one expression (`a , b , c …`); on the main thread, from somewhere above
  2,000 and 5,000. `mcp` and `serve --project … --mcp` start their image again, but what lived in the image alone is
  lost, and every workspace is closed; any other `serve` ends. No text written by hand comes near it; text that a
  program generates can. Split such an expression into several statements. In 0.10.0 too; 0.11 will refuse such a
  text.
- **`on:do:` with something that is no exception class,** such as `nil` or a number, searches for ever as soon as
  an exception is signaled in its block. The process goes on until it is cancelled; the others go on beside it, but
  with a single worker (`--parallel --workers 1`) they wait longer and longer. In 0.10.0 too; 0.11 will settle what
  such a handler does.
- **A block that takes arguments can't be a future or a task**: `[ :x | x ] future` ends the process that sends it with
  a fatal error, "wrong arity", without its handlers and `ensure:` blocks; `futureSupervised` and `Task execute:` too. In
  0.10.0 too; 0.11 signals `InvalidArgument`.
- **Loops nested more than about a dozen deep in one method** can take very long to compile, each further one about
  three times as long, and other processes may wait meanwhile. In 0.10.0 too; 0.11 repairs it.
- **Other processes can read the name that a process gives itself in a transaction before the transaction has
  ended** (`Process >> name`). An abort gives the process its old name back. Whoever has read the new one by then
  keeps it as a String of its own. 0.11 decides whether that stays.
- **A session numbers its network connections up to 4,294,967,295** and then begins again at the first ones, which
  a server's own listener still has: it may stop answering or be closed then. Start a server again before that; at
  1,000 connections a second it takes 49 days. In 0.10.0 too; 0.11 has larger numbers.

## [0.10.0] - 2026-12-27

ManyTalk 0.10.0 is the first release on the new Foundation Specification of 2026-12-24, which it ships
as a draft. Code around an error can now offer ways to go on, and whoever handles the error chooses one,
within a process, out of a transaction, and between a child and the process that made it. Transactions,
cleanups and cancellations follow stricter rules, and many programs of 0.9 need a look.

**Rebuild your images.** The image format is 3 and the runtime layout 14; an image of 0.9 is refused with
the command to run, `manytalk build`.

ManyTalk does not meet the whole new specification yet. `docs/conformance.md` names what it leaves out and
where it deviates; `StagedConformance current` answers the same in the image.

For macOS on Apple Silicon and Windows 11 on x86_64. Built with rustc 1.100.1 (20ddd0171 2026-11-25) on both
platforms; the archives `manytalk-0.10.0-macos-arm64.tar.gz` and `manytalk-0.10.0-windows-x86_64.zip`, which
replace 0.9.3's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents, each with
its SHA-256 beside it.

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
   Files that the browser or MCP of 0.9 saved may need a line deleted; the entry below says which.

These now signal an error, or another one than before: reading a `once` binding that has no value
(`UnboundBinding`), a `once` rule with an effect outside (`TransactionEffectError`), an Integer literal with
an exponent above 10,000, returning a lease that something still depends on, allocating into a region that is
lent as a whole, `return:` or `retry` of an exception whose handler has ended (`CannotReturn`), and a class of
yours that defines `~=`. Each has its entry under "Changed", with what to write instead.

### In short: what is new

- **Restarts**: `[ … ] withRestart: #useValue do: [ :value | value ]` offers a way on, and a handler takes it
  with `invokeRestart: #useValue with: 3`.
- **Answer plans** choose a restart in advance for what runs in parallel: `lines parallelCollect: [ … ]
  answering: (AnswerPlan on: ParseError choose: #skip with: #() times: 100)`. `atomic:` and `TaskScope run:`
  take one too. A plan can't resume ManyTalk's own errors yet, such as `ZeroDivide`: offer a restart around
  the expression and choose that ("Known limits" says how).
- **Supervised children** wait at an error and ask the process that made them, instead of failing:
  `parallelCollectSupervised:`, `futureSupervised`, `forkSupervised:`.
- **`TaskScope >> cancel`** stops the remaining children, and the owner goes on: take the first result and
  stop the rest.
- **A failure tells what could have been done**: `lapsedOffer`.

### Performance

With the JIT on, as it ships, 0.10.0 holds its three performance checks on the release machine. On 15 workers,
parallel pieces of work of 10 µs run 9.55 times as fast as on one (at least 8 is required), pieces of 100 µs
inside one transaction 8.57 times (7), and pieces of 10 µs inside one 3.70 times (2.5). Most programs run within
5 % of 0.9.3. Slower than in 0.9.3 are:

- **Errors.** Signalling and handling a plain `Error` takes 1.11 times as long, and awaiting a future or running a
  transaction that fails 1.16 to 1.38 times, with 64 elements of data in the error 1.61 times. Where 100
  handlers are nested, `outer` and a new error in a handler take 1.2 to 1.3 times as long; where 1,000 handlers
  or cleanups are, 1.4 to 2 times.
- **`isResumable`**, 175 ns instead of 20: it answers for the signal that is running, where it always said yes.
- **An interpreted loop on two or more workers**, `--jit off`: up to 1.6 times as long, depending on where its
  data lie in memory. With the JIT on the loop is as fast as before. 0.11 looks for the cause.
- **Allocation into a region**, `Array new: 4` for example, 1.26 times; and programs that allocate much on many
  workers, 3 to 11 %.

Faster are a warning that is resumed in many processes at once (a fifth of the time) and the forks of a task scope
(0.87 times). All readings are in `crates/mt-conformance/benches/RESULTS.md`. They were taken before the last
eleven repairs (D254); what these can reach was measured again afterwards, and the three checks with it. One row
moved: an error that 1,000 nested handlers each `pass` takes a tenth longer than before them.

### Added

- **The owner of a task scope cancels it and goes on: `TaskScope >> cancel`** (§10.5, §10.7, §10.8;
  F-34.3-412 to F-34.3-418, F-34.3-420, F-34.3-421, F-34.3-425; ADR-018's
  amendment). To take the first result and stop the rest, write `result := first value. scope
  cancel. scope join. result`. `cancel` requests the cancellation of the unfinished children and
  answers the scope at once. The join, or the end of the body, waits for their cleanup and returns:
  the owner is not cancelled, and its handlers stay in force. A completed child keeps its result;
  the `value` of a cancelled one signals `NoResult`. A child whose cleanup fails still fails the
  scope, and a cancellation of the owner itself still ends the owner. Until now the remaining
  children could be stopped only by a failure, or by ending the owner. After the scope's exit
  `cancel` signals `ScopeStateError`, inside a transaction `TransactionEffectError`.
- **`TaskScope >> isCancelled` and `recordedOutcome`** (§10.9): whether the scope carries a
  cancellation, and what it recorded: `#successful`, `#failed`, `#cancelled` or
  `#cancelledByOwner`, `nil` before it has settled.
- **`CapabilityUnavailable`, and `Transaction atomicWaiting:` that signals it** (§16.9.1;
  R-21.1-09). Condition waits are an optional capability that ManyTalk does not provide. The entry
  of a waiting transaction is now refused by an error of its own, inside a transaction and outside
  one, and its block is not evaluated; it was a `MessageNotUnderstood`. §4.11.4 names the category.
- **Nine programming-model examples of §33.6** (E-33.6-39, -40, -41, -45, -47, -50, -51, -53, -55), each
  with a page in `docs/programming-model/`: the wrapped private result, a cleanup block that waits
  while cancellation is requested, the handler for a scope failure, a copy that fails, a cancelled
  producer observed in a cleanup block, `outer` beside `pass`, a handler that leaves the transaction it
  has entered, an owner that cancels its scope, and an initialization rule with an external effect. The comments of `parallelCollect:`,
  `parallelReduceFixed:initial:`, `parallelReduce:initial:` and `ScopedResult >> value` show the
  wrapped private result, a mistake that the operation does not report, and what to write instead.
- **Restarts: code around a signal offers recoveries, and a handler chooses one** (§5.5; ADR-040).
  `aBlock withRestart: #useValue do: [ :value | value ]` establishes a restart while the block runs. A
  handler of an exception signalled in it sends `invokeRestart: #useValue with: 3`: the stack unwinds
  to the `withRestart:do:` expression, whose value the restart's block answers, and the code around it
  goes on. `withRestart:report:do:` adds a text for people. `restarts` answers what a signal sees as
  `RestartDescription`s, innermost first, and `hasRestart:` asks for one name. A resumable exception has
  a restart of its own, `#resume`, which does what `resume:` does. A name that is not there, or a
  wrong number of arguments, signals `RestartSelectionError` with nothing unwound. Restarts belong to
  the process that established them: a future, a task, a callback of a parallel collection and an actor
  start without any.
- **A restart may declare what its block takes, so that it can be offered outside its process**
  (§5.5.2, §19.12.2; ADR-041 D). `aBlock withRestart: #useValue offering: { #replacement ->
  #completedValue } do: [ :replacement | replacement ]`, and `withRestart:offering:report:do:`. The
  declaration names each argument of the block and its kind: `#scalar`, `#immutableText`,
  `#immutableBytes`, `#completedValue`, `#admissibleReference`, `{ #optional. aKind }` or
  `{ #boundedSequence. aKind. 10 }`. Anything else, two parameters of one name, or another number of
  them than the block takes signals `InvalidArgument` before the protected block runs. `parameters` of
  the `RestartDescription` answers what was declared as an array literal,
  `#(#(replacement completedValue))`, and `isOfferable` is true. A handler in the process chooses such a
  restart as it does any other, with any arguments.
- **An answer plan says in advance which restart answers which exception** (§19.12.6; F-34.3-712,
  F-34.3-721; ADR-041 F). `AnswerPlan on: ParseError choose: #useValue with: { 0 }` has one entry: the
  exceptions it selects, the name of a restart and its arguments. `on:` takes a class, with its
  subclasses, or a set, `ZeroDivide , KeyNotFound`; `onExactly:choose:with:` a class without its
  subclasses; `onTagOf:choose:with:` the tag of the class's escape schema;
  `onEveryExceptionChoose:with:` selects all. An entry applies once, or as often as `times: 3` at the end
  says. `aPlan , anotherPlan` tries the entries of the first plan first, and `entries` shows them.
  Anything else as a selector, a name or a number of times signals `InvalidArgument` at once: `2.0` is no
  number of times. A plan is read-only, and it may go to another process when all its arguments may.
- **Operations take an answer plan, which governs the block they run** (§19.12.6; F-34.3-409,
  F-34.3-709; ADR-041 E, G): `futureAnswering:`, `Task execute:answering:`, `scope fork:answering:`,
  `parallelCollect:answering:` and the same for `parallelDo:`, `parallelCollectTransfer:` and the
  reductions, `Transaction atomic:answering:` and `atomicNested:answering:`. `under:` takes one too, alone
  or with other requests: `items parallelCollect: aBlock under: aRequest , aPlan`. A plan with an argument
  that a child may not have, such as an Array of its creator, is refused with `BoundaryViolation` before
  there is a child, for an empty collection as well. A safe callable and a generator take no plan.
- **A failure that a plan answers does not leave its block** (§19.12.4, §19.12.6, §19.12.7, §18.5;
  F-34.3-400 to F-34.3-403, F-34.3-710, F-34.3-711, F-34.3-713 to F-34.3-720, F-34.3-722 to F-34.3-730;
  ADR-041 A, E, F). When no handler in the block takes an exception, the first entry applies that selects
  its class and names a restart which the block has on offer (`withRestart:offering:do:`, or `#resume` of
  a class whose escape schema declares a resumption value) with arguments that it declares. The
  restart runs where the exception was signalled: `lines parallelCollect: [ :line | [ parser parse: line ]
  withRestart: #skip offering: #() do: [ nil ] ] answering: (AnswerPlan on: ParseError choose: #skip with:
  #() times: 100)` answers `nil` for the lines that do not parse, and no other invocation is cancelled. A
  transaction goes on in the same way instead of being rolled back. An entry finds every restart on
  offer, also one that the description of the offer leaves out because there are more than 32. The
  matching runs none of the program's code. Without an applicable entry everything is as before. A plan
  is asked for a signal raised in its block, and `pass` raises none: of an exception that a handler
  passes out of an `atomicNested:` child it is asked if the exception was signalled in the block, and
  not if the handler has only entered the block with it. `failure lapsedOffer planChoosing: #skip` makes
  a plan for executing the operation again. Four examples of §33.6 show it (E-33.6-32, -34, -35, -56),
  each with a page in `docs/programming-model/`: failed callbacks of a collection completed, a
  transaction kept, a transaction executed again with an answer, and `outer` beside `pass` under a plan.
- **The body of a task scope takes an answer plan: `TaskScope run: [ … ] answering: aPlan`** (§19.12.4,
  §19.12.6; ADR-041 E). An entry that applies chooses a restart in the body, which goes on, and no child is
  cancelled. Where none applies everything is as without the plan. The plan is asked before the plans of the
  scopes around, before that of the process, and before a handler outside the scope. A `Warning` or a
  `Notification` goes to the handlers outside first, and the plan is asked only where its default action
  would end the process. The children are not governed; the failure that `join` signals in the body is. After
  a failure, `TaskScope run: body answering: (failure cause lapsedOffer planChoosing: #skip)` runs the same
  work again under a choice that the body had on offer.
- **A failure tells what was on offer: `lapsedOffer`** (§19.12.3, §19.12.11; ADR-041 H;
  `docs/programming-model/37-hidden-offer.md`, `38-withheld-ledger.md`). When an exception leaves a
  transaction, a closed child or a process, the restarts established there with
  `withRestart:offering:do:` have ended. The exception that the receiver handles, and the
  `FailureDescription` of an outcome or an aggregate, now answer an `OfferDescription`: `restarts`,
  innermost first, with names, reports and parameters; `origin`, `position`, `disposition`; and
  `summary`, a description of the failure for every reader. `lapsedOffer` is `nil` where nothing was
  offered. `isOfferOmitted` is true where memory was too short to describe the offer.
  - **`#resume` is offered** when the class's escape schema names a kind, `#resumption : #scalar`, and
    its `isResumable` does nothing but answer `true`.
  - **The summary gives nobody access.** Objects of a process, shared storage, actors, futures, safe
    callables and capabilities are left out, although the failure itself may have them, and so is a
    `BorrowRequest` or an `AllocationRequest`, which describes an intended operation. The schema says
    what stands there instead, `#summary : { #ledger : #absent, #owner : #typeTag }`, and `withheld` names
    the fields. A field without an alternative, and a class without a schema, make a summary without
    fields (`isFallback`), whose `reason` says why. The restarts are on offer all the same. The offer
    crosses every boundary, also where the failure does not.
  - **A description cannot be answered.** `answer:`, `answer:with:`, `answer:withArguments:` and
    `decline`, sent to one, signal `TransactionBoundaryError` for the offer of a transaction, else
    `OfferStateError`. A waiting child's offer is answered through the next entry.
  - **Known deviation** (D248). The specification lets a summary keep every footprint descriptor. ManyTalk keeps that
    of a whole region. The descriptor of a range or a subregion holds the object it covers, and that of a
    shared storage a reference to it, so these are left out like any object of a process (ADR-041 H.2).
- **A child asks the process that created it, instead of failing: supervised children**
  (§19.12.8 to §19.12.12; ADR-041 G, I, J). Write `futureSupervised`, `Task executeSupervised:`,
  `scope forkSupervised:` or `parallelCollectSupervised:`, or give any other form `under: CapturePlan
  supervised`. When nobody in the child handles an exception and a restart around the signal declares
  its arguments (`withRestart:offering:do:`), the child now waits at the signal with nothing unwound.
  The creator is asked where it waits for the child: `value`, `join`, `exception`, `awaitOutcome`, the
  `join` of a scope and the parallel operation signal `RestartOffered` there. A handler chooses, and
  the observation goes on:

  ```smalltalk
  [ files parallelCollectSupervised: [ :file | self load: file ] ]
      on: RestartOffered
      do: [ :offered | offered answer: #skipFile ]
  ```

  `answer:with:` and `answer:withArguments:` pass arguments, `decline` lets the child fail as before,
  and so does an observation without a handler. A handler that returns instead leaves the observation,
  and the offer is signalled again at the next one; one that leaves a parallel operation cancels the
  other callbacks first. Where the invoker is cancelled in its handler, or fails there and nobody
  handles it, they are cancelled before the cleanup blocks of the handler run, so that one may wait
  for them. `awaitOutcomeOrOffer` of a future or task answers the outcome or the `LiveOffer` as data.
  An offer that has ended refuses an answer with `OfferStateError`, a name or an argument that does not
  fit is `InvalidAnswer`, another process gets `OwnershipError`. A scope whose body ends without `join`
  asks nobody, and the waiting child fails, or ends as cancelled where the scope was cancelled before.
  Without supervision nothing changes.
  - **An error that is about to end the body of a `TaskScope` is asked about as well** (§10.8, §19.12.4). In a
    supervised child, or one under an answer plan, `TaskScope run: [ :scope | [ self parse: line ] withRestart:
    #skip offering: #() do: [ nil ] ]` waits, or takes the plan's answer, before the body fails and its
    children are cancelled. A restart around the scope is on offer too. A handler around the scope is asked
    later: it takes the `ScopeFailure`, which exists only when nobody has answered.
  - **The cause of a `ScopeFailure` says what the body had on offer**: `failure cause lapsedOffer`, `nil` where
    it offered nothing. `[ self import: file ] futureAnswering: (failure cause lapsedOffer planChoosing:
    #skip)` runs the work again under that choice.
- **The producer of a transfer result asks as well** (§19.12.12, §11.9.8; ADR-041 K). Give
  `futureTransferTo:under:`, `Task execute:transferTo:under:` or `parallelCollectTransfer:under:` the plan
  `CapturePlan supervised`. `claim` signals `RestartOffered` while it waits, and the restart builds the
  result in the producer from the answer's data:

  ```smalltalk
  receiver := TransferReceiver new.
  [ [ TransferResult build: [ self parse: file ] ]
      withRestart: #useText
      offering: { #text -> #completedValue }
      do: [ :text | TransferResult build: [ self parseText: text ] ] ]
          futureTransferTo: receiver
          under: CapturePlan supervised.
  tree := [ receiver claim ] on: RestartOffered do: [ :offered | offered answer: #useText with: '()' ]
  ```

  `receiver awaitOutcomeOrOffer` answers the `LiveOffer` or an `EndpointOutcome`, which says `isReady`,
  `isClaimed`, `isAbandoned`, `isFailed` or `isCancelled` and claims nothing. `abandon` ends the offer
  with the endpoint, and an answer after it is `OfferStateError`. The receiver must be the creating
  process's own: another one's, and any receiver in a turn of an actor, is `InvalidArgument`. A turn uses
  `parallelCollectTransfer:under:`, which it may supervise.
- **`RuntimeDiagnostics ledgerCounts` has two more elements**, the offer channels and the offers
  (ADR-041 I.1), and `processes` shows the wait kind `#offer`. A program that compares the size of the
  Array writes 17.
- **A restart outside a transaction, chosen inside it, abandons the transaction** (§18.5; ADR-040 F;
  `docs/programming-model/36-restart-out-of-a-transaction.md`). `[ Transaction atomic: [ … ] ]
  withRestart: #refuse do: [ :reason | reason ]`: when a handler in the transaction sends
  `invokeRestart: #refuse with: 'ink is out'`, everything the transaction wrote is discarded before
  the restart's block runs. `abandonsTransaction` of the description says so beforehand. A restart
  established in the transaction is ordinary control flow, and one between `Transaction atomic:` and
  `atomicNested:` abandons the closed child alone. The arguments follow the rules for what a handler
  completion carries, below: a value goes as a copy, an older object as itself, a block made inside as
  a new block, and for any other object that the transaction made the send signals
  `TransactionBoundaryError` with nothing unwound.

### Changed

- **0.9.3 accepted** (D218) and released; the roadmap moves to 0.10.0.
- **The exponent of an Integer literal is 10,000 at most** (§1.11). `1e2147483647` names a number of two
  billion digits, and whoever read it, a compiler or `asNumber` on a text from outside, was busy
  practically without end; 0.9.3 named this as a known limit. A greater exponent is refused now: a
  `CompilationError` in source text, `InvalidArgument` from `Number readFrom:`, nil from `asNumber`.
  It counts in the literal's radix, so `2r1e4096` is 2 to the power of 4096. A Float literal and a
  computed number have no such limit: in place of `1e20000` write `10 raisedTo: 20000`. A method with
  such a literal in an image that exists runs on, but can't be compiled again.
- **A `Warning` or `Notification` that a handler signals again with `signal` stays in its transaction**
  (§18.1, §5.5.5; F-34.3-829; ADR-019 L.1). `signal` is a new signal and forwards nothing. If no other
  handler in the transaction takes the exception, its default action runs at that expression, a
  `Warning` printing its text, and the handler goes on with the value.

  ```smalltalk
  Transaction atomic: [
      ledger post: entry.
      [ self checkStock ] on: Warning do: [ :low | self note: low. low signal ] ]
  ```

  Until 0.9.3 the `low signal` aborted the transaction, and a handler outside received the warning. Now the
  transaction commits: **what was discarded before is kept.** `atomicNested:` does the same for its block. A
  handler outside the transaction that entered it, and signalled its warning again there, always had the new
  behaviour. **What to write instead** where the transaction is to be given up: `low pass`, or `low outer`.
  Every other exception leaves the transaction as before, signalled again or not.
- **A cancellation may end a transaction between two of its attempts** (§8.4; F-34.3-688). The text
  spoke of the new attempt alone. ManyTalk does as before: a request that was made while a cleanup block
  of the discarded attempt ran is delivered once that attempt is undone, and no further attempt begins.
  While a cleanup block around the whole transaction runs, the request waits for its end.
- **A scope whose body was cancelled records `#cancelled`, also when every child had completed**
  (§10.5, §10.8). It recorded `#successful` when the last child settled before the body's cancellation
  was accepted. Only a cleanup block of the cancelled owner can see it, with `recordedOutcome`.
- **An array literal is a value, and equals no mutable array** (§1.11; ADR-042). `#(1 2)` was a
  read-only `Array`, a new object wherever it was written. It is now an instance of `LiteralArray`, a
  value as a String or a Symbol is. What a program sees differently:

  | Expression | Until 0.9.3 | Now |
  |---|---|---|
  | `#(1 2) == #(1 2)` | false | true |
  | `#(1 2) = { 1. 2 }`, `{ 1. 2 } = #(1 2)` | true | **false** |
  | `(#(1 2) collect: [ :each | each ]) = #(1 2)` | true | **false** |
  | `#(1 2) class`, `#(1 2) isKindOf: Array` | `Array`, true | `LiteralArray`, **false** |
  | `#(1 2) isKindOf: Collection`, `#(1 2) isValue` | true, false | **false**, true |
  | `#(1 2) asArray` | the literal itself, read-only | a new mutable `Array` |

  The false comparisons signal nothing. **What to write instead:** where the answer is an `Array`,
  compare it with one, `#(1 2) asArray` or `{ 1. 2 }`; or convert the answer, `answer asLiteralArray =
  #(1 2)`. For a literal of literals the outer one is a brace array: `{ #(1 2) asArray. #(3 4) asArray
  }`. Ask `isArray`, true of both, where either form may come. A key of a Dictionary or a member of a
  Set is found by the form it was stored in. `assert:equals:` names the two classes, or the element
  that differs, when the two sides print alike. The kernel's own methods that answer an `Array` answer
  an empty `Array` where there is nothing, no `#()`.

  **How to find the places in your program:** `python3 -B tools/literal_arrays.py <your sources>` lists
  every assertion, comparison, key and class test that a literal takes part in; with `--observe` and
  `--convert` it converts the assertions from what your tests see (ADR-042 G). By hand, search your
  sources for `#(` beside `equals:`, `=`, `~=`, `includes:` or `at:`, and for `isKindOf: Array`.

  Unchanged: the reading protocol, the printed form, `at:put:` signalling `ImmutableError`, `copy`
  answering the literal, and `collect:`, `select:`, `,` and `copyFrom:to:` answering a mutable `Array`.
- **`asLiteralArray`** (new; `Collection`, `ValueSequence`) answers the literal with the receiver's
  elements, `==` to a written one. An element that no literal can hold is a `ValueConstructionError`.
- **Rebuild your images.** The runtime layout is 14 and the image format 3: an image of 0.9 holds its
  literals as Arrays and is refused with the remedy, `manytalk build` (ADR-042 B). The bytecode is
  unchanged.
- **A restart of a discarded transaction, chosen through its failure, signals
  `TransactionBoundaryError`** (§18.3, §18.5) where the failure's offer lists the name and the receiver
  has no restart of that name. A name that nobody offered signals `RestartSelectionError`, as before.
- **`Exception` has a fourth instance variable, `lapsedOffer`** (§19.12.11; ADR-041 H). It belongs to
  the runtime, as `signalContext` and `cause` do: an escape schema does not list it. A subclass of
  yours that declares an instance variable of that name is refused as a duplicate; rename yours.
- **`pass` hands an exception on for good** (§5.5.5; ADR-040 B). The handler that sends it does not go
  on. For an exception that is not resumable, where no further handler accepted it and its default
  action returned, `pass` answered that value and the statements after it ran. Now the value is that of
  the `signal` send, as where nobody handled it. A resumable exception behaved so before. **What to
  write instead**: do what is to be done before `pass`.
- **Whether an exception can be resumed is asked once, as its signal begins** (§5.5.5; ADR-040 B). The
  answer holds until the signal ends: `resume:`, `restarts`, `hasRestart:` and `outer` go by it, a restart
  offer lists `#resume` by it (§19.12.3), and a handler that sends `isResumable` gets it. Until now a class
  that computes its answer was asked at each of these. **What changes for a program:** a handler that
  changes the exception and then resumes it gets the first answer. With `isResumable ^ attempts < 3`,
  `[ e signal ] on: RetryableError do: [ :e | e attempts: 0. e resume: 5 ]` resumed even if `attempts` was 3
  at the signal; now `resume:` is refused as for every exception that cannot be resumed. **What to write
  instead:** set the state before `signal`. An error in the method comes at the `signal` send, and only
  `true` is a yes. `resume:` and `outer` of an exception whose signal has ended signal `CannotReturn` (§5.5.6)
  and do not ask the class before. A method that answers a constant shows no difference.
- **`isResumable` is false for an exception that has left a transaction or a process, whatever its class
  says** (§18.3; ADR-040 B). `resume:` refused such an exception before, but a class that overrides
  `isResumable` still answered true.
- **`outer` of an exception that is not resumable is `pass`** (§5.5.5), so it does not return either. Of
  a resumable exception it is as before.
- **`resume:` works in a default action** (§5.5.5, §5.5.6): a signal lasts until its expression ends, so
  `defaultAction` can resume the exception it is run for. It signalled an `Error`. `return:`, `retry`,
  `resignalAs:`, `pass` and `outer` need a handler and signal `CannotReturn` there.
- **A copy of a signalled exception has no signal** (§28.2; F-34.3-623). `signalerContext` and
  `signalContext` of an exception's `copy` or `deepCopy` answer `nil` until the copy is signalled
  itself; they answered the activation that had signalled the original. As before, `return:`, `retry`
  and `resume:` sent to the copy fail and leave the original's handler as it is.
- **The Foundation Specification and the Companion of 2026-12-24.** No section is renumbered and no
  conformance ID changes its meaning. §34.3 gives each required test a class: observable by any
  program (B), of an optional feature (F), or of an implementation path that test instrumentation
  forces (I). The conformance matrix gains 632 rows, 946 in all: 597 tests of §34.3, 29 examples of
  §33.6, two exhaustion rows of §27.6.10 and four hand-selected ones. 410 of the new rows are to be
  shown before the next release; 19 of them have a test already.
- **The Foundation Specification says more clearly what 0.10.0 does** (approved on 2026-12-25). No rule
  that ManyTalk follows changes with these sentences. They name two error categories, `CapabilityUnavailable`
  and `InvalidArgument` (§4.11.4), and settle, among others: how long a signal is active (§5.5.6); that a
  completion whose handler has ended signals `CannotReturn` (§8.3, §18.4); which return leaves a cleanup
  block (§18.4); when a child's offer ends as withdrawn and when as abandoned (§10.8, §19.12.10); that a
  default action does not run again after a declined offer (§19.12.10); and what answers an offer, and with
  which error (§19.12.5, §19.12.6, §19.12.9, §19.12.11).
- **ManyTalk no longer claims full conformance.** The new text requires what ManyTalk does not meet
  yet, finalizers, transfer arguments of messages and a layout change that reaches existing instances
  among it. The staged-conformance statement (`docs/conformance.md`) lists these **known deviations**,
  14 names with 121 rows, apart from **what ManyTalk leaves out**, 11 names with 110 rows. It also names
  the implementation paths of §34.3 that ManyTalk uses. A program asks the image with `StagedConformance
  current paths`, `leftOut` and `deviations`; `printOn:` answers what it did.
- **Three rows go from passing to missing**: F-34.3-198 (another process writes a captured cell between
  snapshot and abort) and F-34.3-040 (borrowed cells and borrowed referents), which the new text asks of
  an implementation with live shared or with borrowed lexical bindings, and ManyTalk leaves those out; and
  R-20.13.2-01 (the counterexample of §20.13.2), which means two slots of a shared storage, where ManyTalk's
  test lends those of an Array in a shared region (D247). No test went: the tests of the first two show
  R-17.2-02 and R-6.8.5-01 now, which say what they test, and the third's shows its rule.
  F-34.3-142, "every exhaustion scenario", is open again until the two new scenarios have their tests.
- **F-34.3-194 is withdrawn** for F-34.3-380 to F-34.3-385, which ask more of nested parallel
  collections inside a transaction. Its two tests go on running and carry no ID, since they show
  parts of the new rows only.
- **A failing cleanup of a cancellation asks no handler outside that cleanup** (§8.3, §8.9; ADR-003's
  amendment of slice NF1; it replaces 0.9.1's rule, D212). When a process is cancelled and one of its
  `ensure:` blocks signals an error, only a handler established inside that block is asked. An `on:do:`
  around the whole, which used to run before the cancellation went on, no longer does. The error takes
  the place of the cancelled outcome: the cleanups that remain run once each, and the process ends as
  *failed*, not as cancelled. The same holds for the failure of a `TaskScope`, a parallel operation or
  a transaction that reaches an owner whose own cancellation was accepted: its handler for
  `ScopeFailure` or `CollectionFailure` does not run, where it used to and the owner went on. An owner
  that was not cancelled handles such a failure as before. **What to write instead**: handle a cleanup's
  error in the cleanup, `[ … ] ensure: [ [ aFile close ] on: Error do: [ :e | e return: nil ] ]`, and
  read a process's failure from outside, `awaitOutcome`.
- **A failed outcome tells whether the process had been cancelled**: `FailureDescription >>
  retainsCancellation`. `causes` of a process's outcome lists the failures of the children that a
  structured failure contains, and last the cancellation.
- **A `^` out of a cleanup does not save a failing transaction** (§18.4; ADR-003's amendment of slice
  NF1). While an error leaves `Transaction atomic:` or `atomicNested:`, a `^` in an `ensure:` block on
  the way answered from the method and **committed** the transaction, and a handler of the transaction
  outside the block could handle an error of the block and commit it too. Neither happens now: the
  transaction is discarded and the failure reaches the handlers outside it. The return is not
  performed, and no error says so; a handler of the transaction outside the block is not asked. A `^`
  within what the block itself calls is as before, and so is a handler the block establishes. **What to
  write instead**: handle the error with `on:do:` inside the transaction, around the part that may
  fail.
- **A `^` that leaves a cleanup of a cancellation or of an abandoned transaction is not performed, in a
  child too** (§8.3, §18.4). In 0.9.3 a cancelled child whose cleanup performed a `^` in a nested block
  ended failed, with `CannotReturn`. It ends cancelled now, or the transaction's failure stays the one
  that was pending.
- **A process that ends by an error nobody handled does not come back to life in a cleanup** (§5.4; ADR-003's
  amendment of 2026-12-25; [what a program writes](docs/programming-model/60-surviving-an-error.md)). Such an
  error runs the `ensure:` and `ifCurtailed:` blocks on its way out.
  - **A `^` out of such a block is not performed.** The block ends there, the cleanup blocks that remain run,
    and the process ends with its error. `[ self work ] ifCurtailed: [ ^ nil ]` answered nil and the program
    went on, though nobody had handled the error of `work`. **What to write instead:** `[ self work ] on:
    Error do: [ :e | e return: nil ]`. Where somebody does handle the error, the `^` is performed as before,
    and so is one to a method that the block itself has called.
  - **A handler from before is not asked** when the block signals an error of its own. `[ [ 1/0 ] ensure: [
    aDictionary at: #missing ] ] on: KeyNotFound do: [ :e | e return: nil ]` answered nil; now the process ends
    with that second error, after the first has been reported. A restart from before cannot be chosen, and
    `return:` and its kin on an exception from before signal `CannotReturn`. What the block sets up itself
    works.
- **The body of a `TaskScope` that ends by an error is under the same rule, as far as the scope** (§10.8). A `^`
  in a cleanup of the body returned from a scope whose children had just been cancelled, and a handler in the
  body could take a second error and let the body go on without them. That does not change when a cleanup block
  leaves the scope in the error's place, by a restart outside, say. The handlers around the scope are in force
  as before and receive the `ScopeFailure`: **what to write**, `[ TaskScope run: [ … ] ] on:
  ScopeFailure do: [ :e | e return: nil ]`. A handler around the scope can also take a signal of such a cleanup,
  a `Warning` say. It goes on as it decides: `e return: nil` and `^ nil` leave the scope once the children have
  ended, unless one of them fails.
- **What leaves a cleanup ends the handlers and restarts of that cleanup** (§8.3, §8.5, §18.4; ADR-003's
  amendment of slice NF1). While a cancellation or a failing transaction runs a cleanup block, a second
  failure can escape that block. An `on:do:` that the block had put around it was still asked by an
  `ensure:` block further inside, and by answering it made the second failure disappear: the first
  failure left the transaction in its place, and a cancelled task whose cleanup had failed ended as
  cancelled. Now the second failure leaves, and the task ends as failed. The same holds in a
  transaction for `return:` and the other completions, and for a chosen restart, whose target lies
  outside the transaction. A handler that the inner `ensure:` block establishes itself is asked as
  before.
- **A handler that leaves a transaction it has entered abandons it** (§18.5; ADR-019's amendment of slice
  NF1, ADR-040 F). When a handler enters `Transaction atomic:` or `atomicNested:` and the block sends
  `return:`, `retry`, `retryUsing:`, `resume:` or `resignalAs:` to the exception the handler handles, the
  transaction used to commit, or the closed child to merge. **Now what the block wrote is discarded, and no
  error says so**: such a program loses writes that it used to keep. The operation itself arrives as
  before, with its value. A `^` out of the block still commits. **What to write instead**: let the
  transaction complete and return after it, `[ … ] on: LedgerBusy do: [ :e | e return: (Transaction atomic: [
  … ]) ]`. To find such places, look for `atomic:` and `atomicNested:` inside handler blocks.
- **What such an operation carries must be able to leave the transaction** (§18.5). An object older than
  the transaction goes as itself, a completed value as a copy, and a block made inside as a new block, so
  `e retryUsing: [ self fallback: mode ]` works there. Such a block reads a temporary of the
  transaction's block with what it held at the send, and a variable from outside with what it holds after
  the rollback: declare `mode` inside the `atomic:` block, not in the handler block. For any other object
  the transaction made, also one that such a block uses, the send signals `TransactionBoundaryError`
  before anything unwinds, and the transaction goes on. `resignalAs:` takes a replacement made before the
  transaction.
- **`pass` and `outer` of an exception handled outside the transaction discard it** (§18.5). They signalled
  `TransactionEffectError` inside. The handlers that enclose the forwarding one now receive a
  reconstruction after the rollback, a handler established around the transaction is not asked, and
  neither operation returns, also for a `Warning` or a `Notification`. When nobody takes one of these,
  its default action's value goes, after `pass`, to the `signal` send as without a transaction, and
  after `outer` to the `atomic:` expression, behind which the handler goes on.
- **`isResumable` answers false for an exception that crossed a boundary** (§5.5.5, §18.3). A `Warning`,
  a `Notification`, a `ZeroDivide` or a `MessageNotUnderstood` that a handler received from a transaction,
  a child or a future answered true, although `resume:` refuses it. A class of your own that overrides
  `isResumable` still answers for itself.
- **`return:`, `retry`, `retryUsing:`, `resignalAs:`, `isNested`, `pass` and `outer` of an exception
  signal `CannotReturn` while no handler of it is running, and `resume:` once its signal has ended**
  (§5.5.5, §5.5.6, §8.3, §18.4), an `Error`. All but `pass` and `outer` signalled a plain `Error`, and
  those two ran the exception's default action. The exception was never signalled, its signal has ended,
  or another process signalled it; or, for all but `resume:`, its own `defaultAction` sends the message,
  which runs because no handler took the exception. That is so too in a cleanup of an exit that ended the
  handler.
- **A cancelled evaluation whose cleanup fails** is told as cancelled with the error as `failure`, as
  before; its entry in the change journal says `#cancelled` and no longer has the error's text
  (ADR-035 E.3, J.9). `run_tests` records a test that ends so as one that passed its limit.
- **No stage gate passes while a row of the matrix has no stage** (`tools/conformance_results.py
  --stage N`).
- **A lease is not returned where its holder still depends on it** (§4.16.1, §4.21.9; ADR-018's and
  ADR-020's amendments; F-34.3-237 to F-34.3-244, F-34.3-503 to F-34.3-506). Three uses of
  `return` behave differently, and a refused return changes nothing:
  - *Inside a transaction* every return signals `TransactionEffectError`: of a borrow or an allocation
    lease, of a lease that a parallel collection's plan granted inside the transaction, and of one that
    was returned before. The second kind was accepted and completed when the callback ended, the third
    did nothing. Return the lease before `atomic:` or after it; a callback's ends with the callback.
    Outside a transaction a second return still does nothing.
  - *An allocation lease inside its own `allocateDuring:`* signals `OwnershipError`, where it was
    `BorrowConflict`: a handler for `BorrowConflict` around such a return names `OwnershipError` now.
    That holds as well while an inner `allocateDuring:` selects another domain, where 0.9.2 returned
    the lease and left the inner region selected (its known limit), and while the holder evaluates a
    block, or signals or handles an exception, that a settled child of its own left in the lease's
    storage. End the block first, then return the lease.
  - *A default allocation lease* is never returned explicitly: `OwnershipError`, where it was
    `BorrowConflict`. It returns when its child settles.
- **`AllocationDomain defaultLease` signals `OwnershipError` where there is none** (§4.21.4): in
  a child with private allocation, and in a process that is no structured child. It answered nil;
  `AllocationDomain defaultLease isNil` becomes
  `[ AllocationDomain defaultLease. false ] on: OwnershipError do: [ :e | e return: true ]`.
- **A write-once binding has a value only when one was given to it** (§4.9.4; ADR-021 F.1). Reading a
  `once` binding that has no rule and no value signals **`UnboundBinding`**, an `Error`, and leaves
  the binding unbound; it answered `nil` and bound `nil` for good. A program that wants `nil` stores
  it (`Settings := nil`, `aWriteOnce value: nil`); one that does not know whether the value is there
  asks `isBound`, or `classVarIsBound: 'Settings'` for a class-side name.
- **`once Settings` may be declared without a rule** (§4.9.4, §4.9.5), for a value the program gives
  it: the first store binds it, every later one fails with `ImmutableError`. The standard form is
  `Settings := WriteOnce new`.
- **An initialization rule that reads its own binding ends** (§4.9.4). While the binding is unbound,
  the read by its own rule signals **`RecursiveInitialization`**, an `UnboundBinding`, at that read:
  directly, through the rule of another binding, or in a callback of a parallel collection the rule
  runs. It evaluated the rule again without end. A rule that stores into its own binding is served:
  the store is the first one, and the read answers it.
- **The rule of a write-once binding has no external effect, whoever reads first** (§4.9.5). What a
  transaction refuses signals `TransactionEffectError` at the operation outside a transaction too:
  files, sockets, the clock and entropy, a send to an actor, the creation of a region, a
  `SharedStorage` or a future, a task scope, a transfer collection, compiling and rebinding a name.
  Outside a transaction such a rule ran, and it could run more than once when several processes read
  at the same time. Write the initialization as ordinary code that performs the effect and makes the
  first store: `once Settings` with `Settings := self readSettings` where the program starts, for
  `once Settings := [ self readSettings ]`. A rule reads and writes shared cells, runs
  `Transaction atomic:` and parallel collections as before, and what it shows in the `Transcript` is
  shown. `Transaction restrictsEffects` answers whether the running code is held to this.
- **A parallel collection or reduction over an empty input is refused for what refuses it over any
  other input** (§11.2, §12.3; ADR-018's amendment of 2026-12-24). An empty receiver still runs no
  callback and answers an empty `Array`, itself or the initial value. Until now it passed over a
  capture the callback may not have, a plan's footprint that is unregistered or another process's, a
  sealed or otherwise refused destination of a lease, and an initial value that may not cross to a
  callback; the program failed at its first use with an element. Those now signal the same error as
  over one element: `BoundaryViolation`, `InvalidFootprint`, `OwnershipError`, `RegionSealed`,
  `BorrowConflict`. A program that relied on it lends the captured storage in its plan, registers
  the footprint before the operation, or does not run the operation when there is nothing to do. The
  recursive builder of §4.22.11 runs unchanged.
- **`parallelCollectTransfer:` allocates its result collection in the selected allocation domain and
  is refused where that cannot hold the units** (§11.9.9; ADR-018 F.5): under a selected shared
  region or explicit allocation lease with `BoundaryViolation`, in a sealed region with
  `RegionSealed`, in one that was handed over with `OwnershipError`, in one lent as a whole with
  `AccessSuspended`; before any callback runs, and over an empty input too. Until now the collection
  was made in the invoker's home region whatever was selected. Write
  `workspace allocateDuring: [ items parallelCollectTransfer: … ]` with a region of your own, or
  `parallelCollect:` where the results are meant for the shared region or the lease's owner.
- **A child forked into a scope that is cancelled already does not begin** (§8.2, §10.5;
  F-34.3-411, F-34.3-420, F-34.3-422, F-34.3-423; ADR-018's amendment). The fork is accepted as
  before, and the child settles as cancelled. In 0.9.2 it began and ended at its first send, so a
  body without one, `[ 42 ]` or a store into a borrowed slot, ran to its end after a sibling had
  failed, and its `value` answered. It signals `NoResult` now. A program that relied on this does
  such work in the scope's body, or forks it before the child that may fail and reads its `value`
  first.
- **A region that is lent as a whole takes no allocation** (§4.12.2, §4.15.4 to §4.15.6; ADR-018's
  amendment for lent regions; F-34.3-263 to F-34.3-266). Under `allocateDuring:`, an allocation into
  a region whose `wholeRegionFootprint` is lent signals `AccessSuspended` before anything is
  allocated. 0.9.2 allocated. An exclusive borrow leaves the allocation to its holder, a read-only
  borrow to nobody. In a shared region this holds for every process, whoever lent it. The selection
  stays in force, and allocation works again once the borrow has returned. Lend a range or a
  subregion where the region must grow meanwhile, or allocate before lending.
- **An exception is never a member of a selected region** (§4.12.2, §4.14.5, §4.21.4; F-34.3-255 to
  F-34.3-262). An exception made or copied inside `allocateDuring:` belongs to the process that made
  it, as blocks and their variables do, also while an owned region accepts allocations. So
  `TransferResult build: [ ZeroDivide new ]` ends in `BoundaryViolation`, and so does the transfer
  of a region in which an object refers to such an exception; 0.9.2 transferred it. Return or store
  a value in its place: the exception's `messageText`, its class's name or its description
  (`FailureDescription of:`). What the exception's `initialize` allocates besides it still goes to
  the selected region.
- **A sealed region may be selected** (§4.12.2, §4.17.1; F-34.3-257, F-34.3-259). `allocateDuring:`
  on a region that a transfer unit seals runs its block, and each allocation in it signals
  `RegionSealed`. It signalled `RegionSealed` at once. A program that uses the refusal to learn
  whether a region is sealed sends `isSealed`.
- **An empty footprint overlaps nothing** (§4.13.4, §4.16.3; F-34.3-235, F-34.3-236). A range of
  length 0 is registered inside another registered range, and lent beside the object that holds it,
  where 0.9.2 signalled `InvalidFootprint`; the same holds for a subregion without members. In turn
  one such footprint named for two children, one of them exclusively, is refused with
  `InvalidFootprint` like any other duplicate, where 0.9.2 accepted it: register one for each.
  `basicResize:` signals `BorrowConflict` where it would invalidate an empty range that is lent.
- **The sender chain of a parallel callback ends at the callback** (§28.1; F-34.3-598). The new text
  shows no runtime machinery in the chain. In a callback of `parallelCollect:`, `parallelDo:` or a
  parallel reduction, `thisContext sender` answers `nil`, as it does in a future, a task and a fork;
  in 0.9.2 it answered a context of the method in which the runtime starts the callback.
- **A process-local rule that reads its own binding ends** (§6.4; F-34.3-498). The read signals
  `RecursiveInitialization`; the rule evaluated itself again without end. A rule that stores into its
  own binding decides its value (F-34.3-499): `value:` in the rule stands, and what the rule answers
  is dropped, where it replaced the stored value.
- **A block of another process that contains a `^` is refused before its first statement**
  (§6.8.11; F-34.3-519). It is a block found in storage, such as one a settled child left in its
  result. `CannotReturn` was signalled at the `^`, after the statements before it had run, and not at
  all where the `^` was not reached. Write the block without `^`, or hand over a safe callable.
  `asSafeCallableUnder:` and the `under:` plans take no snapshot of such a block's cells any more:
  `InvalidCapture`, since only its creator may read them (F-34.3-522).
- **A block in the storage of a returned allocation lease is refused** (§4.21.9, §6.8.11) with
  `OwnershipError`, as every other object there. A block that a settled child of the holder had left
  there still ran.
- **A size limit counts what a value is, not how it was built** (§1.4, §19.8; ADR-016's amendment;
  F-34.3-358 to F-34.3-367). The limits of a failure description, and the `#nodes` and `#bytes` of an
  export projection, count each distinct value once, with its fields or its contents, however many
  paths reach it and whether its occurrences are shared or were built separately. Two values that are
  `==` are treated alike, and a value within the limits arrives whole. What a program sees differently:
  - *A number counts its bits*, eight to a byte, rounded up, under a projection's `#bytes` too, where it
    counted nothing. One that does not fit is left out or described as a whole, marked truncated, and
    never shortened. A projection with a tight `#bytes` needs a few more.
  - *A payload holds 65536 nodes and 16 MiB in all.* A value the program had completed before a
    transaction was not counted at all, one the aborted attempt had completed to 4096 nodes. A
    `#completedValue` field beyond them is omitted, and the description is descriptive, truncated and
    omitted: export a larger value through a projection or a reference to shared storage.
  - *A completed value described field by field* is described once at each depth below an object, and
    its occurrences there share the description. A shared identity object is described at each
    occurrence, as before.
- **The depth of a value is no limit at a boundary** (§1.4). A value that holds identity references which
  may cross was refused with `BoundaryViolation` beyond 64 levels or 65536 parts. It crosses now, however
  deep.
- **`manytalk test` scales its limits from 16,000 methods on** (ADR-011), no longer from 12,000, which the
  kernel's own image has passed. An image with more methods than 12,000 so has up to a quarter less of the
  step budget and of the time limit than before, unless its classes, more than 1,000, decide. Give
  `--timeout` where a test needs longer.

### Fixed

- **A transaction no longer commits when a cleanup block sends `return:` to the exception whose handler has
  entered it, while an error leaves it** (§18.4; ADR-003's amendment of slice NF1). `[ Error signal ] on:
  Error do: [ :e | Transaction atomic: [ cell at: 1 put: #tentative. [ ZeroDivide signal ] ensure: [ e
  return: #returned ] ] ]` published `#tentative` in 0.9.2 and 0.9.3, and `retry` and `retryUsing:` did the
  same. Now it answers `#returned`, and the cell keeps its value. It holds as well where the handler has
  signalled its exception again inside the transaction and had a second handler there.
- **An exception that is forwarded out of an inner task scope no longer cancels the children of the outer one**
  (§10.8; ADR-018 E.6). A handler in the body of a scope that opened a second scope and sent `pass` or `outer`
  in it ended the second scope only, and the body could take its `ScopeFailure` and go on. In 0.9.3 and
  before, the first scope's children had been cancelled all the same, and their results were lost.
- **A cleanup block in a failing scope body can always wait for a child to end** (§10.8). The failure cancels
  the children before the cleanup blocks run. It did so only at the scope's end, and such a block waited for
  ever, where an exception had been forwarded out of an inner scope, and where the exception was no `Error`
  and nobody handled it.
- **So can a cleanup block in a scope body whose process is cancelled** (§8.6, §10.8). The children are
  cancelled as the cancellation is accepted, those of every scope that the process is in, and not after the
  cleanup blocks of the body. In 0.9.3 and before `[ … ] ensure: [ child outcome ]` waited until the child had
  done all its work, and for ever if that has no end: a task or an actor could then not be stopped. **What
  changes for a program:** such a block finds its child cancelled where it found its result. Read `child
  outcome`, which tells how the child ended. A `join` in it delivers the cancellation, so that the rest of the
  block does not run, also where every child has finished or none was forked. **What to write:** `ensure: [
  [ scope join ] ensure: [ self close ] ]`. `child value` signals `NoResult`; if nothing handles it, the owner
  ends as failed where it ended as cancelled. A fork into the scope that is ending no longer runs: the block
  opens a scope of its own. A block that waits for a child's work by a flag or a queue, and not through the
  child, waits for ever if the child was cancelled before that point: wait for the child itself, `child
  outcome`. And the cleanup blocks of the owner and of its children may run at the same time, where the
  children's came after the owner's: if both write to one collection, give each its own, or use an actor or a
  transaction.
- **A failure in the body of a task scope no longer ends the owner as cancelled** (§10.5, §10.8; ADR-018 E.6). In
  0.9.3 and before `[ ZeroDivide signal ] ensure: [ scope join ]` in the body lost the error where a child was
  unfinished: the failure cancelled the child, and the join delivered that to the owner, which ended as
  cancelled, whatever handler stood outside. The same happened where a cleanup block completed a handler
  outside the scope, with `return:` say. Now the failure cancels the scope as `scope cancel` does: the join
  returns, the rest of the block runs, and the `ScopeFailure` with the error arrives outside, or what the
  handler returned does. So it is with a restart outside. `recordedOutcome` is then `#cancelledByOwner`. A child
  that fails while it ends still makes the scope fail.
- **Under `--level0` and `--level0=broad` a process that waits no longer waits for itself** (§26.3;
  ADR-022's amendment of H.3). While a send ran ahead on a helper, its process could come to a cell or
  an object that a transaction had lent, and waited for it. If the send was to signal, and the handler
  to let the transaction go on, neither came: `[ 'abc' copyFrom: 5 to: 9. lent at: 1 ] on:
  SubscriptOutOfBounds do: [ :e | flag at: 1 put: 1 ]` stood still. Under `--level0=broad` a write to
  shared storage before such a wait was not published while it lasted. Now what ran ahead is settled
  before the process waits. A fault of its own, repaired with it: under `--level0=broad` `at:` of a
  shared cell that a transaction had lent took its place in the queue in the middle of what ran ahead
  (ADR-028 I.1). It settles that first now, as every other access that has to wait did.
- **Under `--level0` a loop without end no longer hides the signal of a send before it** (§26.3;
  ADR-022's amendment of H.3). `[ 'abc' copyFrom: 5 to: 9. [ true ] whileTrue ] on:
  SubscriptOutOfBounds do: [ … ]` answers the handler's value without the flag, since the copy
  signals before the loop begins. With it the copy ran ahead on a helper and the loop never asked
  for its result, so a task that ran it never ended. Now a process asks after about 260 000 of its
  own steps at the latest. `--level0=broad` was not affected.
- **Under `--level0` and `--level0=broad` a process no longer ends with an error it would not meet
  without the flag** (§21.4, §25.4; ADR-022's amendment of C.8). While a send ran ahead on a helper,
  the statements after it could come to a fatal error, such as an allocation beyond every limit,
  although the send was to signal: `[ 'abc' copyFrom: 5 to: 9. Array new: SmallInteger maxVal ] on:
  SubscriptOutOfBounds do: [ … ]` ended the process instead of answering the handler's value. The
  heap could also lack room only because Level 0 kept an array that the program had let go. Such an
  error now goes back to the send, which runs in its place; an error of the program itself is met
  again and ends the process as before. Under `--level0=broad` what the process wrote to shared
  storage before it is now published.
- **`RuntimeDiagnostics levelZero` no longer ends a program that asks while others run ahead** (§31;
  ADR-022's amendment of N.3). In 0.9.3 and before, under `--parallel` with `--level0` or
  `--level0=broad`, the runtime could rarely stop with `value fits a SmallInteger` when a process
  read these counts while attempts of other processes began and ended: the program ended, or the
  process that asked never went on and could not be cancelled. The web tools read them too, for the
  views Processes and System. The count of live attempts could come out below 0 for a moment. It is
  now 0 then, and may otherwise be off by the attempts that began or ended meanwhile.
- **A `#boundedSequence` of a failure is an Array, not any object with fields** (§19.11.4; ADR-016's
  amendment). An exception whose escape schema declares a field so could hold an Interval, a Point, an
  Association or a read-only object of the runtime there. The failure arrived typed, with an Array of
  the object's internal fields in its place: `1 to: 5 by: 2` as `#(1 5 2)`. Such a field now violates
  its declaration, as a mutable Array did before. The failure arrives as a `TransactionFailure` or an
  `IndependentFailure` whose `description` lacks the field and answers true to `isOmitted`. Give the field
  an array literal or a read-only Array: `(1 to: 5 by: 2) asArray asReadOnlyCopy`. For one value that
  is no sequence declare `#completedValue`. In an export projection the object is described as in a
  `#projection` field.
- **The specifications of temporary footprints are Arrays** (§4.23.3, §4.23.4; ADR-018 C.7).
  `temporaryDisjointRangesOf:specifications:` read any object with fields as a pair, and only the first
  two of them: `{ 2 to: 4 }` gave a range of four elements from 2 on, and `{ #(2 3 9) }` passed. These
  now signal `InvalidFootprint`, as does anything but an Array for the specifications themselves and for
  the indices of `temporarySlotsOf:indices:`. Write `{ { 2. 3 } }` or `#(#(2 3))`.
- **An export projection reads the elements of a collection from an Array only** (ADR-016). An ordered
  collection, a set or a dictionary whose internal array was replaced by another object, which reflection
  alone can do, was described with that object's fields as its elements. It is now described without
  elements, as any layout is that the encoder does not recognise.
- **A process that ends without claiming a transfer result cancels its producer** (§4.20.2, §4.20.4;
  ADR-011's amendment), as `TransferReceiver >> abandon` always did. The producer used to run to its
  end for a result nobody could claim, and one that waited for something that never came stayed for
  good; 0.9.2 named this as a known limit. Now it is asked to cancel when the receiving process
  returns, fails or is cancelled. Its cleanup blocks run, and the end of the receiving process does
  not wait for them. A receiver that a turn of an actor creates ends with the turn, and a request in
  transfer mode is cancelled when its sender ends. **What to write instead**, where the work must be
  done although nobody claims its result: claim it before the process ends, or start the work in an
  ordinary `future` or `Task execute:`, which nobody's end cancels.
- **An imitated protocol object carries nothing across a boundary** (§28.2, §8.11.1; ADR-011's
  amendment). A boundary let every instance of a protocol class pass, a `Future`, an `Outcome` or a
  `SharedReference` that a program had made itself with `basicNew` too, and with it any reference the
  program had put into it: to another process, into shared storage, to an actor. The receiver of a
  transfer unit could take the reference out of it; what it named stayed protected, and an access to it
  signaled `OwnershipError`. Such an object is its maker's own storage and is refused with
  `BoundaryViolation`, as any other is. So is an `Outcome` or a `FailureDescription` that the runtime
  made and that holds an object of its reader's, such as the outcome of a scoped child whose result may
  not cross itself.
- **An exception does not change owner with a region** (§4.17.4; ADR-011's amendment). A structured
  child allocates in the region it was given, and what it leaves there may hold a block, a context or
  an exception of its own. A transfer of the region was refused for the first two and accepted for the
  third, as a result and as an actor's input. It is refused with `BoundaryViolation` now, before
  anything moves, where the transferred root reaches the exception. `FailureDescription of:` answers a
  description that can be transferred.
- **A range specification the holder of a lease may not read is an `OwnershipError`** (§4.11.4,
  §4.23.4), the pair `{ first. count }` like the Array of them. The pair was reported as an
  `InvalidFootprint`, as if it were malformed.
- **The failure of a nested operation is told with the failures below it, inside a transaction too**
  (§19.11.9, §27.6.6; F-34.3-383; ADR-020's amendment). When a callback of a parallel collection in a
  transaction failed because a collection inside it had failed, `failures` of the outer
  `CollectionFailure` had an entry for the inner one without `causes`, and nothing said that a failure
  was missing. The inner failures are its causes now, as outside a transaction. The same holds for
  the `description` of the `TransactionFailure` that a failed collection or reduction leaves
  behind. They are kept within the limits of one payload and 1024 failures, the nearest levels first;
  a description that lost some answers true to `isTruncated`. So does now the description of a
  structured failure that retains fewer failures than there were, in a process's outcome too.
- **A failure without a schema keeps its name through every transaction it leaves** (§19.8; ADR-019 L.6).
  An `ApplicationError` that has no escape schema arrives as a `TransactionFailure` with the tag
  `#ApplicationError` and the description of the exception. When it left a closed child and then the
  transaction around it, a second `TransactionFailure` came out that described the first: its tag was
  `#TransactionFailure`, and with two children the name of the class was gone. After a forwarded
  `Notification` its origin was `#error` instead of `#nonError`, so without a handler outside it ended the
  process. Now the tag, the reason, the origin and the description are those of the first crossing after
  any number of them; where the memory for reporting runs out at a later one, the tag and the origin
  still are. An `IndependentFailure` keeps the description it carries in the same way. `lapsedOffer` is
  the offer made at the last boundary, or nil; what the exception itself offered is in `description
  lapsedOffer` (§19.12.11).
- **An exception with a deeply shared value leaves a transaction as itself** (§1.4, §19.3). The export
  copied a part once for each path to it, so that a value of thirteen shared levels, built in the
  transaction, exceeded the limit and the program received a `TransactionFailure` in place of its own
  exception.
- **A transaction no longer holds both a refused access and the same access made** (§3.4.1, §4.14.2,
  §16.3; ADR-019's amendment on refusals and grants; F-34.3-245, -246, -249 to -253, -453, -454). A
  transaction that handled `AccessSuspended` and tried the access again in the same attempt succeeded
  once the borrow had returned, and committed both. Now the return begins the transaction again, and
  the new run does not meet the refusal. The same holds for `OwnershipError` where the authority
  comes back, for an allocation into a lent region, for a borrow or a plan of `under:` that met
  `BorrowConflict`, and for everything the transaction does after the refusal that places it after
  the return. A program that waited in the handler (`e retry` after a `yield`) still ends, but its block
  runs from the start again; `awaitAt:` and `awaitAt:put:` say directly that it waits.
- **A transaction is not established while a borrow suspends what it read or wrote** (the same
  sections). A transaction could read a slot of a shared region's object before another process
  borrowed the region exclusively, read a flag that process set, and commit while the borrow was
  live. It now runs again and meets the borrow. The same holds for a transaction that allocated into a
  shared region before the whole region was lent.
- **A transaction completes beside a process that keeps writing next to its data** (§16.8.2; ADR-019's
  amendment on the bound on discards; F-34.3-429, F-34.3-431, F-34.3-432). ManyTalk detects conflicts in
  a ByteBuffer eight bytes at a time, and every change of code counts as one. So a transaction whose own
  data nobody touched could be discarded again and again, for as long as another process wrote a
  neighbouring byte or installed methods. So could one that lends a storage on more than once while
  others keep writing it. Now at most 32 attempts are lost that way, one more for each doubling of the
  block's length beyond 65 536 steps, and a few more that a program can count
  (`docs/architecture/transactions.md`, "The bound on discards"). After 16 the transaction holds back
  whoever causes it, for a moment, and everybody else goes on; after 32 it runs alone. **While it runs
  alone all other processes stand still.** If the pause was too short for its block, they go on for as
  many steps, and the next one is twice as long. So a block that computes for long is better split, or
  its computation done before the transaction. A process held back shows the wait kind `#precedence` in
  `RuntimeDiagnostics processes`. A transaction that others really interfere with has no such promise
  (§16.8.4), as before.
- **The holder of an allocation lease can signal an exception that a settled child left in the lease's
  storage** (§4.21.9; F-34.3-505). `signal` was refused with `BoundaryViolation`. Such an exception,
  and one that a process borrows exclusively, names no context: its `signalContext` is nil.
- **An identity object is never equal to a value, and `~=` is always the negation of `=`** (§1.7.4,
  §28.3; ADR-004's last amendment). What a program sees differently:
  - The `=` method of an identity class runs between two identity objects alone. With a value on
    either side — a number, a String, a Symbol, `nil`, `true`, an instance of a `#kind : #value`
    class — `=` answers false and no method runs. In 0.9.2 the method ran where its object was the
    receiver, so `wrapper = 42` could be true while `42 = wrapper` was false. A class that is to
    compare with a value offers a selector of its own (`equalsText:`), or answers a value that is
    then compared (`wrapper contents = 42`).
  - `~=` negates the answer of the receiver's own `=`, through `super` and `perform:` too. A class
    can no longer define `~=`, nor `==`, `~~` and `identityHash`: the compilers refuse the source in
    every class, `Object` included, and `addSelector:withMethod:` signals `ProtectedSemanticsError`. A
    class that defined `~=` drops the method; the negation of its `=` is what a send answers. Where
    `=` answers neither `true` nor `false`, `~=` signals an `Error` that says so, where `Message not
    understood: not` came before. The negation of an inherited `=` is `(super = other) not`.
  - `Object` defines none of the six comparing selectors any more. `IdentityObject` holds the defaults
    of `=` and `hash`; the others are operations of the runtime, as `=` and `hash` of a value are.
    `canUnderstand:` and `respondsTo:` answer true for them; `includesSelector:`, `selectors`,
    `allSelectors`, `lookupSelector:` and `compiledMethodAt:` find no method, so `Object >> #==` signals
    `KeyNotFound`. A tool asks `Behavior protects: aSymbol in: aClass`. An extension that defines `=` or
    `hash` on `Object`, `ValueObject` or a class below it is refused, at a build too.
- **The primitives `identityEqual` and `identityHash` are gone** (ADR-004's last amendment). A method
  that names one of them still compiles, but its primitive always fails, as every name does that the
  runtime does not know: the statements below the pragma run. In place of `<primitive:
  #identityEqual>` send `==`; in place of `<primitive: #identityHash>` send `identityHash`, or name
  `semanticHash` in a `hash` method of an identity class, which answers the same number.
- **`Warning signal:` works inside a region that refuses allocations** (§4.14.5, §4.17.1). Its
  default action writes the warning and resumes. In a sealed region it ended in `RegionSealed`.
- **The guides in `docs/programming-model/` say what the runtime does.** Corrected: what a child
  allocates without an allocation plan (example 2), the observer that is cancelled before it has begun
  (5), the error that a refused write in a future arrives as, and compound updates (11), and the
  omissions of an escape schema beside a literal (17). New: where a literal crosses a boundary that an
  Array does not (9, 18), and that a region lent as a whole is not selected around the operation.
- **A schedule script no longer loses the cancellation of a transactional collection's owner** (§8.9). When
  the script held the owner at one of its checkpoints after the last callback had settled, a request made
  there was consumed, and the collection answered its result.
- **With `--low-latency` a child's allocations charge the quota above it** (§27.6.3, §4.22.2;
  ADR-037 B.1, ADR-018 A9.3). A child of a lease's holder allocates in a default lease beneath that
  lease and charges its quota. With `--low-latency` its objects up to 8 KiB were placed in the
  process-local young space and charged nothing: a child under a quota of 100 words allocated 1000
  without `ResourceExhausted`. Now the objects of a process beneath a quota go where they are
  charged, which takes longer; every other process allocates as before. In 0.9.3 and before.
- **A copy that is refused takes nothing from a lease's quota** (§28.2; ADR-018 C.6). A
  `shallowCopy` or `copy` under an allocation lease that ends with `BoundaryViolation` creates no
  object, but was charged like one: with a quota of 100 words, eight refused copies of a ten-element
  Array used the lease up. The same held for the buffer that a `StringBuilder` of a shared region is
  not allowed to grow into. In 0.9.3 and before.
- **`TransferUnit define:` for a region that was handed over signals `OwnershipError`** (§4.17.5),
  as every other use of the former owner's region does. While the new owner had not dissolved the
  unit, it signalled `RegionSealed`, which now tells the owner alone that the region is sealed. In
  0.9.3 and before.
- **An empty description of a failure prints as any object** (§28.2).
  `FailureDescription basicNew printString` signalled `MessageNotUnderstood`, and so did
  `ProjectedDescription basicNew printString`: the runtime alone fills these objects, and one made by
  `basicNew` has nil in every field. In 0.9.3 and before.
- **A claim that met the failure of its producer on another processor core** (§4.19.3; ADR-011, "Handle
  publication"). The recipient reads the state of its `TransferReceiver` without a lock once the
  endpoint has settled, and nothing ordered that reading after the settlement's writes. The recipient
  could have found the endpoint settled and its state still pending. `claim` would then have signalled
  `OwnershipError` instead of the failure of the producer. A test with two threads over the receiver alone
  shows the old state. No program has been seen to meet it: 900,000 claims in 0.9.2, each about the time
  its producer failed, met none. In 0.9.3 and before.
- **Processes go on running while another one waits for its output to be read** (§27.2; ADR-011's
  amendment on a host call and the queue behind its caller). With several workers, a program whose
  output went to a full pipe held up more than the process that wrote. If every other worker had a
  process that never waits, the processes queued on the writer's worker stood until somebody read the
  pipe: two of eight tasks that only called `Processor yield` waited 4.6 seconds in a run whose output
  was not read for 5 seconds. The same held for writing to the change journal and to files under a
  sources root, for the reports of unhandled errors, and, when every thread for such calls is taken, for
  the clock, for random bytes and for opening a listener or closing a connection. Now the other workers
  take those processes over; "Known limits" names what still holds them up. In 0.9.3 and before.
- **`asFloat` of a Fraction and of a ScaledDecimal answers the nearest Float**, as its comment said.
  It divided the numerator's Float by the denominator's, three roundings:
  `(9007199254740995 / 3) asFloat` was 3002399751580332.0 and is 3002399751580331.5. Where a part was
  beyond the range of a Float the answer could be far off:
  `((10 raisedTo: 400) + 1 / (10 raisedTo: 400)) asFloat` was not a number and is 1.0. `sqrt`, `ln`,
  the arithmetic of a Fraction with a Float and `ieeeEquals:`, `ieeeLessThan:` and `ieeeLessOrEqual:`
  convert with it, so their answers can change; `=`, `hash` and `<` are exact and do not. In 0.9.3 and
  before too.
- **Nobody fails any more beside the commit of a very large transaction** (§3.4, §16.3; ADR-019's
  amendment on holds). A commit publishes all writes of its transaction in one step. With some ten
  million written slots of shared objects, before 0.9.3 with about 250,000, that step took longer
  than others were ready to wait, under the parallel executor, whatever shared object they used. An
  ordinary read, and one in a transaction, signalled `SubscriptOutOfBounds` for a valid index, a
  write `Improper store into indexable object`. An older transaction that came to its own commit
  meanwhile ended its process with a fatal error (`vmFault`), without its handlers and cleanups; the
  main process ended the run. Now each of them waits until the commit is through. 0.9.3 named this as
  a known limit.
  - **What stays:** whoever starts such a transaction holds the others up. While it commits, an
    access to a slot of a shared object waits, an ordinary read as well; from about 250,000 written
    slots on, whichever object it is. The worker of a process that waits runs nothing else
    meanwhile, and a cancellation is delivered afterwards. The more it has written, the longer that
    takes; several smaller transactions hold nobody up for long. The cells of a `SharedStorage` and
    the `var` bindings have locks of their own.
- **A thread that panics inside a commit ends the runtime's process**, with a line on standard
  error. Until now it ended alone and left locked what the commit held. Nothing else would be right:
  released, the locks would show others a part of the transaction; kept, they would hold the others
  up for ever. No such panic is known.
- **An image in which a cell of a shared storage is locked is refused** at the load, as damaged.
- **The equality key of a value class has the inherited fields** (§1.7.1; ADR-004's amendment). A
  value class whose header names no `#equalityKey` is compared by every field, those of its
  superclasses first. Built from files, or defined through the browser or MCP, it was compared by the
  fields of its own header alone. With `Price` under `Amount`, whose field is `#number`, two prices of
  different numbers were equal and had one hash, and a Set kept one of them. A class with no field of
  its own had an empty key: all its values were equal.
  - **What an application must do:** build its image again, as this release asks anyway. `=`, `hash`,
    sets and dictionaries of such a class change. A class that is to leave an inherited field out says
    so with a key.
  - **Look at the files that the browser or MCP of 0.9.3 and before saved.** They put the short key
    into the file, and the inherited field among `#fields`: `#fields : [ #number, #currency ],
    #equalityKey : [ #currency ]` for `Price`. From an abstract class's file they dropped `#fields` and
    `#constraints`. The short key counts as meant now: two prices of different numbers stay equal. Look
    for every value class whose `#equalityKey` lacks one of its fields, its own or inherited, and delete
    the line where that was not intended. Look for abstract value classes whose file has lost its
    `#fields`, too. As long as both files say that a class declares a field, the build refuses them
    (`instance variable number of Price is already defined in a superclass`); once one of them has lost
    it, they build.
  - **An explicit key may name inherited fields**, `#equalityKey : [ #number, #currency ]`. It was
    refused. A name that is no field of the class, its own or inherited, is refused as before.
  - **The header of a class shows what the class declares**, in the browser, over MCP and in an export:
    its own fields and their constraints. It used to show the inherited fields as the class's own, so
    that a new version made from it was refused and an exported file did not build. `#equalityKey`
    stands in it only when the key is not every field; a default written out would leave out a field
    that the class or a superclass gains later. An abstract value class shows its fields too.
    `ClassDefinition >> equalityKey` is `nil` for a header without a key.
- **An inherited field keeps its constraint** (§1.9.2; ADR-004's amendment). `#constraints : {
  #number : #number }` in the header of `Amount` holds for a `Price` too. It was lost in every
  subclass, and the constraints that an abstract value class declares had no effect at all. A subclass
  whose values break the constraint of an inherited field now gets `ValueConstructionError` at
  `complete`. The browser and MCP show the fields and the constraints of an abstract class and keep
  them in its file. `Behavior fieldConstraintsOf: aClass` answers the constraints of any value class.
  `Behavior primDefine:` refuses a constraint of an inherited field, as a header does.
- **A constraint outside the vocabulary is refused with its place** (§1.9.2). The build names the file,
  the line, the class, the field and the constraint: `Amount.class.st:2:7: #constraints entry #number of
  Amount has the unsupported constraint #numeric`. For a concrete class it used to say `constraint 0 is
  outside the vocabulary` alone. An abstract class with such a constraint built until now, since the
  constraint had no effect. It no longer does: write `#number`, `#integer`, `#text`, `#value` or
  `#identity`, or take the entry out.
- **A new abstract value class with fields is refused in a running image** (ADR-021 C.3), as the rule
  has been. The browser and MCP defined it without the fields and said nothing. A change of such a
  class that would need a new version is refused too, and the dry run says so. In a file such a class
  declares fields as before.
- **An object that a child is still working on can no longer be lent to a second child** (§4.21.5; ADR-018
  C.8). A child may store an Array that it has allocated into a slot that it borrows, return the borrow and
  run on. The owner of the region then has the reference. It could register a range of the Array and lend
  it to another child, which wrote the slots that the first one was reading:
  `region registerRangeOf: (slots at: 1) from: 1 length: 1` was accepted, and so was
  `registerDisjointRanges:`. Both signal `BorrowConflict` now until the first child has settled, as they did
  where it had allocated under an explicit lease (`allocationNamed:`). Register the range after the join. In
  0.9.3 and before too.
- **What a registration has checked is what it registers** (§4.13.2, §4.13.3, §4.15.6; ADR-018's amendment).
  `registerSubregionContaining:` and `registerDisjointRanges:` read the Array they are given several times
  and did not ask whether the owner may read it. A child that has borrowed the Array, or anyone if it lies
  in a shared region, could put something else into it between the check and the registration. The
  subregion then took what was never checked: an object that others were using, a class, or a completed
  value, which the owner could then write; a SmallInteger there ended the whole system, and in a range an
  object without indexed slots did so too. Both read the Array once now, as `at:` reads it: while it, or one of the
  specifications in it, is lent exclusively, they signal `AccessSuspended`, and they signal
  `OwnershipError` for an Array of another process. Register before you lend the Array, or after the join.
  The refusals no longer print the argument, which could fail in its turn. In 0.9.3 and before too.
- **A footprint made of others no longer changes** (§4.13.1, §4.11.2; ADR-018's amendment). `parts` of a
  union handed out the Array from which the runtime took what a borrow of the union covers. After
  `union parts at: 1 put: union` the next `FootprintDescriptor unionOf: { union }` ended the whole system,
  and with the footprint of another process's region in it the union was lent as if its owner could lend
  that; the borrower got no access by it, and the other process lost none. `parts` answers a fresh Array
  each time now, that of a subregion too, and storing into it changes nothing in the footprint. A union
  that has been changed by reflection is `InvalidFootprint`. Like a registration, `unionOf:` reads its
  Array once, as `at:` does. `BorrowRequest exclusiveEach:` keeps a copy: storing into the Array afterwards
  made the leases of later children name the wrong footprint. In 0.9.3 and before too.
- **A failure's description no longer tells of a cause that the describing process may not read** (§19.11.5;
  ADR-011's amendment; 0.9.3 and before too). While a child has an exception on loan, `theirs messageText` is
  `AccessSuspended` for the owner and `FailureDescription of: theirs` is refused. Yet with `own cause: theirs`
  the description of `own` had the text and the class of `theirs`, and so had the outcome of a task and what
  leaves a transaction. The causes now end before such an exception, and `isTruncated` answers true. **What
  changes for a program:** a child that gives a borrow back before it fails has no cause from there in its
  outcome. Give it back afterwards, or leave that to the end of the child.
- **What an invocation of a parallel collection in a transaction describes does not depend on how fast it is**
  (ADR-020 J.3; 0.9.3 and before too). An object in a `#projection` field that an earlier invocation has
  borrowed was described as unreadable if that one was still at work. The later one now waits for its turn.
- **An actor gets what was checked of its `ActorSpec`** (§15.12.1, §15.1; ADR-017's amendment to E.1).
  `Actor spawn:with:` read the name, the reporter and the arguments again after it had checked them, and it
  did not ask whether the creator may read them. If a specification had not been completed (`ActorSpec
  basicNew` and not `ActorSpec build:`) and a child had borrowed its `arguments` slot, the child could put an
  Array of its creator there in between, and the actor held an object that it must not have. It could not
  read or change the object: every access was refused with `OwnershipError`. A name could become any object in
  the same way. The specification is read once now, and while one of its fields is lent exclusively,
  `spawn:with:` signals `AccessSuspended`: create the actor before you lend the field, or after the join. In
  0.9.3 and before too.
- **A union that names an empty footprint again and again costs no more than one that names it once**
  (§4.13.4; ADR-018's amendment on what a union is made of). An empty range overlaps nothing, so
  `union := FootprintDescriptor unionOf: { union. union }` is allowed over one, and forty of these occupied the
  system for hours. Whatever asks a union something looks at each of its registrations once now. In
  0.9.3 and before too. For that a union keeps a list of its registrations, so form one union of many footprints and
  not a new one with each: ten thousand added one by one take 160 MB more than in 0.9.3, and twice the time.
- **A registration that is lent in a union of unions is not unregistered** (§4.13.5; ADR-018's amendment on
  what a union is made of). `region control unregister: r` was accepted while a child had borrowed
  `FootprintDescriptor unionOf: { FootprintDescriptor unionOf: { r } }`. The loan went on and nobody else got
  access, but `r isValid` answered false under it. It signals `BorrowConflict` now, as for one union, until the
  loan has been returned. In 0.9.3 and before too.

### Known limits

- **The new specification is not met as a whole**: the 121 known deviations and the facilities left out are in
  [the staged-conformance statement](docs/conformance.md#the-staged-conformance-statement-of-manytalk-010).
- **A `SharedStorage` is lent only as a whole** (§4.14.1, D247). To lend single slots, use an Array in a shared region
  and register ranges of it, as the example of §20.13.2 does here. 0.11 brings the ranges of a storage.
- **An answer plan cannot resume an error or a warning of ManyTalk's own classes**, such as `ZeroDivide`: a plan and a
  supervised child see `#resume` only where the class's escape schema declares a resumption value, and none of
  them does. `AnswerPlan on: ZeroDivide choose: #resume with: { 0 }` is accepted and never applies. Offer a restart
  around the expression, `[ a / b ] withRestart: #useValue offering: { #value -> #scalar } do: [ :value | value ]`,
  and choose that. A handler in the process itself resumes them as before. In 0.11 `ZeroDivide` will declare one, and
  a supervised child will wait at a division by zero, where it fails today (D244).
- **Do not send `pass` from a `defaultAction`** (§5.5.5, §18.5). If a handler has entered a transaction and signals
  the exception again there, the transaction is rolled back, and then the program goes on at the first signal without
  the rest of the handler, or gets `CannotReturn`.
- **Short pieces of work inside one transaction scale less than we want** (D242): the 0.10 series is held to
  2.5 times one worker's speed on 15 workers, as 0.9 was; 5 times stays an open target.

In 0.9.3 and before too:
- **A worker can still hold up the processes in its queue while every other worker is busy** (§27.2):
  during one long computation in the runtime, such as the product of two very large integers; during
  a call when no other worker is free of such calls, with `--workers 1` for example; and while `serve`
  and `mcp` do their own work between two turns of the program. And a garbage collection waits for a call
  that reads the clock, asks for random bytes, opens a listener, closes a connection, or writes to the
  change journal or to a file under a sources root: if one comes while such a call hangs, every process
  stands still until the call returns. Ordinary network traffic, accepting, reading and writing, holds up
  no worker and no collection.
- **A warning that has left a transaction, and that nobody outside handles, does not say that the
  transaction was rolled back** (§18.1). A handler in the transaction hands a `Warning` or a
  `Notification` out with `pass` or `outer`; the transaction is rolled back; and where no handler outside
  takes the exception, its default action runs there and `Transaction atomic:` answers that action's
  value, `nil`. The program goes on as if nothing had been lost. Put a handler around the transaction,
  `[ Transaction atomic: [ … ] ] on: Warning do: [ :e | … ]`, where a block in it hands warnings out. In
  0.11 `atomic:` will signal a `TransactionFailure` instead.
- **A value under construction that its owner completes while a transaction of another process already holds
  a reference to it** is read as completed there, whatever that transaction read before (§3.4.1, §16.3).
  Pass a value on only when it is complete; one made by its class's constructor always is.
- **A `Fraction` divided by zero cannot be resumed with a number** (§5.5.5): `[ (1 / 2) / 0 ] on: ZeroDivide do: [ :e |
  e resume: 5 ]` signals `MessageNotUnderstood` for `reduced`, and `e dividend` answers 1 and not 1/2. Leave the handler
  with `return:`. Integers and Floats are resumed as they should be.
- **An object that has been in a subregion cannot be registered in another one**, not even after the first has been
  unregistered (§§4.13.2, 4.13.5): `registerSubregionContaining:` answers `InvalidFootprint`. In 0.9.3 too. Where
  the division stays the same, keep the subregion registered and lend it again. Where a program divides its data
  anew for each phase, register ranges, which can be registered again, or make the objects of each phase afresh. Or
  register each object once as a subregion of its own, and lend a phase the ones it needs with
  `FootprintDescriptor unionOf:`. Only an object that the owner has allocated itself can be in a subregion: for one
  that a child or a parallel collection has built the answer is `InvalidFootprint` too. Register ranges of it. 0.11
  lifts both limits.
- **A future or a task that is created when the memory is used up to the last word can end its creator** (§27.6). If
  there is no room for the process of a child that has already been accepted, the process that creates it with `future`
  or `Task execute:` ends, where it should get `ResourceExhausted` and go on: the program, if that is the main process.
  Nobody waits for the child for ever, but its place in the runtime's books stays taken until the program ends. The
  children of a `TaskScope` and the parallel operations do not have this.
- **The footprint descriptor of a `SharedStorage` lets whoever holds it read the storage**, through `target`
  (§4.11.2, §7.5), where a descriptor should give no access at all. It never lets anybody write. Give it only to
  code that may read the storage. 0.11 takes the access away: pass `control readOnly` where reading is meant.
- **An actor manages a shared storage only in the turn that made it** (§4.14.4): in a later turn its control answers
  `OwnershipError` to `readWrite`, `readOnly` and `footprint`. Take the references in the turn that makes the storage
  and keep them; they go on working.
- **A shared region stays until the program ends**, also when nothing refers to it any more, and so does a
  record of every `footprint` a shared storage was asked for (§4.13, §4.14.1): a few hundred bytes each. A
  server that makes one for every request grows by that. Make it once and use it again. Shared storages
  themselves and the regions of a process or an actor go when they are done with.
- 0.9.1's, 0.9.0's and 0.8.2's limits below that still hold. 0.9.3's others are lifted.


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
  audit](docs/library-audit.md)): objects, reflection, exceptions, numbers and printing, `assert:`,
  then collections, strings and streams; `Random`, `Point`, `Bag`, `SortedCollection` and `Stack`;
  text write streams over strings answer a `StringBuilder`.
- **`ScaledDecimal` and its literal** `1.50s2` (D175, D176; WS-L1a2): an exact fraction whose scale
  governs printing alone.
- [The size-sensitivity audit](docs/size-sensitivity-audit.md) (WS-K70), and the JIT-on column of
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
  applications with Claude Code](docs/claude-code.md) is the release's.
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
  Claude Code](docs/claude-code.md), recovery from the change journal and supervision (J, J.6).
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
  **[the command line](docs/cli.md)**, a page of its own that `tools/cli_doc_check.py` checks.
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
