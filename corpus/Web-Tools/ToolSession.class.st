"One browser tab's session over an authenticated WebSocketConnection (ADR-008), run by the connection's own Task (ADR-011 H.5; ConnectionTask) — since slice WS-E9.0 a durable session of two processes that outlives its connection, the paragraph Durable sessions below. Requests have the form { id, op, args }; each is dispatched on op and answered with { id, result } or { id, error: { tag, text } }; server push takes the form { event, data }. run is the task's loop: deliver the transcript text the server queued (pump), handle one message when one is waiting within a short poll (a park of the task, ADR-011 B.3), repeat until the connection ends; step handles one message; close ends the session from the server side.

Transcript (ADR-017 J). transcript.subscribe creates this session's SharedQueue (transcriptQueueCapacity pieces) once and subscribes its reference with the Transcript service (Transcript subscribe:), which puts every later piece of output on it while it has room — the service is the queue's one producer, the session its one consumer; run pushes each piece as a transcript.output event ({ text }) between two polls. transcript.unsubscribe, and the end of the session, withdraw the subscription (Transcript unsubscribe:, a one-way message, safe in the ensure: of run); whatever is still queued is dropped at the next pump. Output written while the session is not subscribed never reaches it; a session that does not drain its queue (an evaluation in progress) loses the pieces beyond its capacity.

Operations. eval.evaluate with args source evaluates Smalltalk source in this session's task — with the task's authority and allocation domain, blocking this connection only; a durable session evaluates in a turn of its evaluator actor instead, with the turn's authority and the actor's domain, its other operations answering meanwhile — and answers { printString, className } and, for a value with state, its inspector handle object (the inspector, below); a failure is the error evaluationFailed with the exception's text and, since slice WS-E8.4, its logical stack (ADR-021 D.5, the error-report viewer; section 31: a debugger distinguishes logical stacks, section 28.1): stack, at most stackLimit frames from the exception's signalerContext outward through Context >> sender, each { className, selector, isBlock } — the class of the activation's receiver, the selector of its method (a block's home method's), whether it is a block —, the frames of the session's own machinery cut off; no values, no addresses, nothing of another process. session.ping answers pong. The read-only browsing operations of the system browser (namespace code.*, logical reflection through Behavior, ClassDescription, CompiledMethod and the descriptors; nothing is compiled or installed): code.packages answers [{ name, classes }] sorted by name, classes declared at run time counted under (unpackaged) and, since slice WS-E8.2, every package PackageManager's registry holds, one defined at run time without a class included — a package neither the registry holds nor any class bound to its name names (one removed with its classes) is not listed; code.classes { package } answers [{ name, superclass, kind, category, retired, version }] sorted by name, kind being identity, value (a concrete value class) or abstract (a value class without a descriptor), since slice WS-E8.2 retired whether the class's name is no longer bound to it (ADR-021 C.5's rule, isRetiredClass: — a version a new one replaced, a removed class) and version its number among the versions of its name (PackageManager versionOf:), a retired class with identityHash, under which code.class, code.protocols and code.source address it — the class bound to the name first, its retired versions after it, the latest first —, [] for a package the registry holds without a class, and since slice WS-K46 (ADR-021 C.5's amendment) the package's classes come from PackageManager's retired index (classesOfPackage:): the live ones read, the retired versions' entries made from the rows the manager read once, when it retired each or at the package's first listing after a walk, so that a listing — the browser's classes pane, MCP's list_classes — reads the package's live classes alone — after the manager's walk of the global table, every bound name, whose cost does not grow with the retired versions — however many retired versions it has, as code.packages counts them (packageCensus) and code.findClass walks the global table; code.class { name, identityHash? } answers { name, superclass, package, category, comment, kind, instanceVariableNames, classVariableNames, classInstanceVariableNames, definition, retired, version } plus fields, equalityKey, constraints and domain for a value class with a descriptor and escapeSchema ({ tag, delivery, version, fields, omissions, causalLimit }) for an exception class with one, definition being the Tonel class header code.export renders from the image (definitionOf:; since slice WS-E8.4 with #type as Behavior >> instanceShape answers it — the runtime records neither #variable apart from #normal nor #exportDescriber, which only an export under --sources-dir takes from the class's file); code.protocols { class, side, identityHash? } with side instance or class answers [{ name, selectors }] sorted, selectors sorted, the protocol being the method category or as yet unclassified; code.source { class, side, selector, identityHash? } answers { source, category, primitive, pragmas, epoch, generated } with source nil in an image built without sources, pragmas as [{ selector, arguments }] (printStrings) and generated whether the method is the class side's initializeDeclaredBindings the class header generates (ADR-021 F.1; isGeneratedMethod:), which the browser shows derived and the session neither saves nor removes. lifecycle.self answers the lifecycle facts this session's own process holds authority for (section 8.11.7): { name, priority }. The diagnostic operations (section 31; ADR-011 H.10, ADR-017 F) answer what RuntimeDiagnostics answers — implementation observations outside the logical lifecycle APIs, which the page labels as diagnostics: diag.processes { processes: [{ pid, name, band, pool, state, waitKind, steps, inTransaction, workers, workerParts }], ledger: { children, childrenCapacity, endpoints, endpointsCapacity, pendingEndpoints, readyEndpoints, abandonedEndpoints, discardedUnits, regions, sharedStorages } } (no worker identity, record index or other process's priority; inTransaction true for a process that runs a transaction, inside an attempt, at its retry point or as a closed-child family's member, as diag.attempts lists it — ADR-019 N, ADR-020 N.1); diag.actors { limit } { total, terminated, reclaimed, capacity, actors: [{ name, state, activeTurn, queued, capacity, pendingSenders, turns, failures, referenceHash }] } (section 31.1: counts and pids, never actor contents; at most limit records, 50 by default, the actors that are not terminated first; total and terminated count the actors whose records exist, reclaimed the terminated actors whose records were reclaimed in this session, which are not listed, and capacity the actors that may exist at once — RuntimeDiagnostics actorCounts, ADR-017 M4 slice 0); diag.waitChains { limit } { total, cycles, chains: [{ cycle, edges: [{ pid, actor, waitKind, request, target, targetPid, known }] }] } (the known wait dependencies of processes and actor turns — a waiting shared-storage access, waitKind access, is a known edge to a holder of an ordinary grant that suspends it, or to the access queued ahead of it, the targetPid; ADR-019 I.4, section 31 —, cycle true where a chain returns to a process or actor already on it, unknown edges marked known false; at most limit chains, the cycles first). server.stop asks the listener actor that serves this connection to stop (ADR-008, ADR-017 J): it answers true first, then sends #stop, which cancels every connection task, this one included, and ends manytalk serve; a session not served by a listener actor answers the error tag unavailable. server.cancelConnection { pid } (ADR-021 D.5; slice WS-E8.4) asks the listener actor to cancel another tab's connection task — the one whose process has pid, as diag.processes shows it — through the cancellation capability its connection table keeps (HttpServer >> cancelConnection:), and answers true; the cancelled task unwinds at its next send, backward jump or park, its evaluation ending with the cancellation, its socket closed, and that tab reconnects. It is a control of the server over its own capabilities, the server.* kind (ADR-008), not a debug authority: nothing of the cancelled process is read (section 28.2). Refusals: ownConnection for this session's own task (ownPid: a tab never cancels itself; close it instead), notFound for a pid no connection of the server has, unavailable without a listener, badRequest without an Integer pid. diag.collections answers RuntimeDiagnostics collections (ADR-021 D.7, E.1; section 29.1, section 31) under collectionFieldNames — { count, totalMillis, maxMillis, lastLiveWords, lastRootsVisited }: the collections so far, their total and longest pause in milliseconds, the words the last one left live and the root slots it visited —, read generically like diag.grants' records: counts only.

The region and lease inspector (ADR-018 K, ADR-019 J.9; two kinds, labelled apart on the page). lifecycle.regions answers the ordinary authority state of this session's own regions (section 4.16.7's second treatment: the ordinary state, without claiming that an access is available now): the session keeps every OwnedRegion and every SharedRegion an evaluation answers — the regions its task created and handed to the tool, or a shared region another process handed it —, at most keptRegionsLimit of both kinds together, the oldest dropped, and answers { kept, limit, regions }, newest first, each region with its kind. An owned region (section 4.12) is { id, kind: owned, sealed, owner, registrations: [{ kind, valid, first, length, target, parts }], grants: [{ mode, footprintKind, holderPid, state }] }, the registrations as registeredFootprints and the grants as OwnedRegion >> grants answer them to the owner (owner false, and no registrations or grants, for a region that belongs to another domain now). A shared region of ordinary objects (section 4.14.5) is { id, kind: shared, sealed, managed, registrations, grants }: never sealed; managed whether this session's task manages it — SharedRegion >> control answers it the region's RegionControl: the task created it —, and for a managed one its id, its registrations and the ordinary grants its manager lends from it now, read through the management capability as an owned region's are read through its owner (ADR-019 J.9); for one it holds without managing only what any holder may know: managed false, and no id, registrations or grants (the descriptor, the registrations and the grants are the manager's to inspect). No attempt and no transaction-local grant is listed (those are diagnostics, ADR-019 N), and region 0, the boot shared region, has no SharedRegion and is never kept (ADR-019 J.8). A connection task is an independent child, which no plan with requests reaches, so it holds no lease of its own; every lease is in diag.grants, a lease over a shared region's subregion or range among the rest — since slice WS-E8.4 each record names its region's domain kind (regionKind: process, actor, shared, image, …) and its diagnostic id (regionId: the id lifecycle.regions shows, never an address; nil for shared storage; ADR-021 D.7). diag.grants { limit } answers the diagnostics of grants, leases and structured operations across the image (section 31; RuntimeDiagnostics leases, scopes and ledgerCounts): { leases: { total, byKind, byClass, byState, byCoverage, byDepth, maxDepth, records: [{ kind, class, state, holderPid, holderName, depth, coverage, transaction, regionKind, regionId }] }, scopes: { total, byKind, byState, unsettled, records: [{ kind, state, ownerPid, ownerName, positions, unsettled, cancelled }] }, ledger: { regions, leases, leasesCapacity, scopes, aggregatesCapacity, temporaryFootprints } } — counts, kinds, states and pids with the process names diag.processes shows, never contents; at most limit records of each kind (50 by default, 1 to 1000), the active leases and the open scopes first. Both read diagnostic records generically: an element a later runtime appends to a record appears under field<n> (count<n> in the ledger), and a value that is not nil, a Boolean, a number, a String, a Symbol or an Array of those appears as its class name only (describeRecord:named:, jsonValue:).

Provisional attempts (ADR-019 N, ADR-020 N; section 31, section 4.16.7, section 20.12.1). A transaction in progress is provisional state, shown only as diagnostics: diag.attempts { limit } answers RuntimeDiagnostics attempts — every live transaction of a process the scheduler holds and every member of a closed-child family, up to that snapshot's own bound — as { total, byState, retries, families, members, byMember, attempts: [{ pid, name, retries, state, waitKind, reads, redo, undo, grants, layers, parent, position, mode, member, outcome, reexecutions, family, depth }] }: the process's pid and name, the attempts the transaction discarded so far, its state (running, parked, committing, retrying: at its retry point, between two attempts), the wait kind of a parked one (turn: a member waiting for its establishment), the sizes of its read set, redo buffer and undo log, the transaction-local grants it holds and the depth of its open atomicNested: layers; for a member of a family (ADR-020 N.1: the invocations of a parallel collection or reduction inside a transaction) its parent's pid, its position (0 for the first), its mode (head or candidate), its state as a member (running, complete, awaitingTurn, reexecuting, abandoning) and a complete member's candidate outcome (succeeded, failed, cancelled, exhausted) — provisional until the owner establishes it in logical order, when the member settles and is listed no more — and its re-executions, all null for an outer attempt; and for the parent of a family the family { owner, positions, frontier, succeeded, failed, cancelled, invalidations, reexecutions, window, unstarted, doomed, members }: the established successes, failures and cancellations so far, the invalid contributions discarded, the members' re-executions, the window, the positions not started, whether the transaction is doomed and the pids of its listed members. The records come as a tree (treeOf:): each record whose parent is not listed, followed by its family's members in position order, depth first, each with its depth. Counts and pids, never contents, locations or versions. At most limit records (50 by default, 1 to 1000), in that order; total, byState (the records by state), retries (summed), families, members and byMember (the members by state) count them all. The records are read generically, like diag.grants', so an element a later runtime appends past the names of attemptFieldNames appears as field22. No lifecycle operation shows an attempt, a member or a transaction-local grant — lifecycle.self answers only the session's own name and priority, lifecycle.regions the ordinary authority state (section 4.16.7's second treatment: a region's ordinary grants only) — and diag.processes only marks the processes inside one (inTransaction); the transaction-local grants appear under diag.grants (class transactionLocal, with the transaction's age) and as each record's grants.

The editing half of the browser, methods (ADR-021 D.1, D.2, C.2, C.7; section 28.3; slice WS-E8.1). code.save { class, side, source, category, epoch? } is one PackageManager apply: of a MethodSave (ADR-021 C.1, C.2; slice WS-C8.1), whose turn compiles the source as a method of the class or metaclass (Compiler compile:in:classified:, the in-image MethodCompiler since slice WS-B6.3), checks the save against the method's last change (SystemChangeNotifier lastChangeEpochOf:side:selector:, every announced writer's), installs it through Behavior >> addSelector:withMethod: — the primitive publishes the method dictionary's new version and advances the code-modification epoch, the extension announces #methodAdded or #methodChanged — and answers { selector, category, epoch, warnings } with the epoch read after the install, warnings the saved method's boundary-capture warnings since slice WS-E8.2 (MethodCompiler warningsFor:in:, over the boundary declarations of the selectors the method sends — the table slice WS-K7 moved from this class into Kernel-Compiler —, worded 'line L:C: message' as eval.evaluate words its own; methodWarningsFor:in:); every refusal comes before any effect: compileFailed { line, column, text } (the compiler's position and message), stale { epoch } (the method the page loaded at its epoch changed since; the epoch of that change, with which a second save overwrites deliberately), refused { reason, properties } (the refusing exception's class name and the selector: ProtectedSemanticsError for =, ==, hash or identityHash of a value class, section 1.10; TransactionEffectError inside a transaction; since slice WS-E8.2 the class side's generated initializeDeclaredBindings, derived from the header — reason null, properties [initializeDeclaredBindings] —, and a method of a retired version — addressed by its identityHash, or a removed class its name still finds; properties [retired]), notFound for an unknown class, badRequest for a missing or mistyped argument. code.source answers epoch beside the source, the code-modification epoch at the read, which the page sends back with its save. code.removeMethod { class, side, selector } — one PackageManager apply: of a MethodRemoval — answers { epoch } after Behavior >> removeSelector: (#methodRemoved), notFound for a method the class does not define itself. code.subscribe creates this session's change queue (changeQueueCapacity changes) once and subscribes its reference with SystemChangeNotifier (ADR-014 section 5's first planned subscriber); run pushes every SystemChange the notifier offers it, between two polls, as a code.changed event { kind, class, side, selector, epoch } — the three method kinds, #classDeclared and #globalBound, and since slice WS-E8.2 the class and package kinds (below) —, so every tab that subscribed sees another tab's save; code.unsubscribe and the end of the session withdraw it. code.export { name } or { package } answers { tonel, files: [{ path, tonel }] }: the Tonel text of one class in the corpus's file form (the comment, the header definitionOf: renders — with #type as Behavior >> instanceShape answers it, and under --sources-dir the #type and #exportDescriber of the class's file where the image cannot answer them —, every own method under its category but the class side's generated initializeDeclaredBindings, which the class header generates — B7.1's boot refuses it in a source —, the class side first), or of every class of a package with the package's extension methods on other classes as <Class>.extension.st, tonel being the files joined by a blank line; the user pastes it into corpus/, the sources staying the truth (D2); unavailable in an image built without sources. Under manytalk serve --sources-dir (ADR-021 D.6; slice WS-E8.4) the connection task hands the session the SourcesWriter actor's reference (sourcesWriter:), and after every successful code.save and code.removeMethod the session asks it to rewrite the class's Tonel files (syncMethod:side:className:categories:, the class's extension categories before the change among the arguments): the reply then also carries written, the files rewritten (paths relative to the directory), and a file that could not be written adds a sentence to warnings (code.removeMethod's reply gains warnings then) — never undoing the image's change. A save and a removal go through the manager, the one writer whose turn serialises compound code changes (ADR-021 C.1; WS-E8.1 built them on the direct path, WS-C8.1 switched them); the manager's CodeChangeRefusal maps onto D.1's error tags (reply:refusal:), and a request the manager cannot be asked — inside a transaction, TransactionEffectError — is refused { reason, properties } by the session itself.

The inspector (ADR-021 D.3; section 28.1, 28.2, 2.1, 2.5, 4.16.7, 28.6.6, 31; slice WS-E8.3). eval.evaluate answers, beside printString and className, object: the handle of its value among the session's inspected objects, when the value has state to inspect — every value but a SmallInteger, a Character, nil, true and false (hasState:). The inspected objects are a table of the session's (handleFor:): at most inspectedObjectsLimit objects, each under its handle — handles count up from 1 and are never handed out again in a session, so a released handle never names another object; an object handed out again keeps its handle and becomes the most recently handed out; beyond the bound the least recently handed out is released —; the table is part of the session, so it keeps what it holds alive until it is released, dropped or the connection ends. The inspect.* operations are lifecycle: the session's task reads what it holds through the logical reflection of section 28.1 under its own authority, never bypassing it (section 28.2). inspect.object { ref } answers { ref, className, printString, kind, identityHash, hash, isValue, retired } — kind identity, value, class or protocol (an object of a protocol class, protocolClassNames: ADR-011 C.5's), identityHash the definitive identity hash (section 2.2), hash the semantic hash or null when computing it signals an error, retired whether the object's class is a retired version (its name no longer bound to it, ADR-021 C.5, section 28.6.6), printString cut at inspectedTextLimit characters — and descriptor { version, fields, equalityKey, domain } for a value of a class with a descriptor (domain a privileged domain's name, or the number of a nominal one). inspect.fields { ref } answers [{ name, className, printString, readable, ref? }] for the named instance variables in slot order (instVarAt:), ref a new handle for a field with state, readable false and printString null for a field whose value the task may not read. inspect.id { ref } answers { id }, the numeric object ID (IdentityObject >> objectId), on request only, since observing an ID reserves it (section 2.5) — inspect.object never answers it —, and refused { reason: MessageNotUnderstood, properties: [objectId] } for a value, which has no allocation identity (section 2.1). inspect.release { ref } answers true and releases the handle. An object the task may not read (readFailureOf:) answers notReadable { reason, className } — reason OwnershipError, or AccessSuspended while a live grant suspends the access — for inspect.object, inspect.fields and inspect.id, never its contents; a ref the table does not hold — released, dropped, or never handed out — answers notFound, a missing or mistyped ref badRequest. diag.owner { ref } is a diagnostic beside them (section 31), labelled apart on the page: { domain, pid, actor, referenceFree }, the record of RuntimeDiagnostics ownerOf: read generically — the owning domain (process, actor, shared, image, value, runtime, readOnly, escrow, discarded, retired), the owning process's pid or the owning actor's reference hash, the reference-free mark; never a worker, a tag, an address or a record index —, answered for an object the task may not read too, since it reads none of its contents. The inspector shows no provisional transactional state (its reads are ordinary reads, outside any transaction), no transaction-local grant (section 4.16.7), no address and no other principal's contents.

The editing half of the browser, classes and packages (ADR-021 D.1, D.2, D.6, C.3–C.7; section 28.3, 28.6.1–28.6.6, 1.10; slice WS-E8.2), each change one PackageManager apply: (the one writer, C.1) after the session read what it needs to know which change it is, every refusal before any effect and on D.1's tags (reply:refusal:). code.classify { definition, package?, class?, renamed? } → { kind, properties, newVersionPossible, subclasses, text } is the dry run of a header edit (PackageManager classify:package:against:, answered in the manager's turn, changing nothing): kind noChange, ordinary, descriptorChanging or refused (C.4), the deciding properties, whether the new-version workflow may apply the header, the subclasses that prevent one (D37 question 12) and the sentence the page shows; class names the class the header edits, so a header naming another is the rename it is (refused, #name); notFound for a name no class is bound to. code.defineClass { package, definition, comment?, newVersion?, methods? } → { name, kind, version, epoch, change, package }: a header whose name no class is bound to defines a class of any kind into the package with its methods [{ side, source, category }] (a ClassSave: every method compiled first, the class defined, initialised, sealed and bound last, #classDefined); with newVersion true, the class bound to the name gets a new version (C.5: its methods recompiled from their sources against the new definition, a fresh descriptor and domain, the name rebound, the old class retired with its instances, #classVersioned; refused for a class with subclasses, naming them); a header of a bound name without newVersion is the header change in place (a ClassUpdate: classified first — noChange, or an ordinary change applied through Class >> primUpdate: and #classChanged, or refused with its classification, never applied to the class, section 28.6.1), which takes no methods and moves a class only through its header's #package key. The answer is D.1's { name, kind, version, epoch } — kind the class's (identity, value, abstract), version its number among the versions of its name — with change (classDefined, classVersioned, classChanged, noChange) and package. code.removeClass { name } → { epoch, retiredReferences } unbinds the name (Smalltalk removeKey:, #classRemoved): the class stays linked, retired, listed by code.classes with its mark, and retiredReferences counts the methods that still refer to it (since slice WS-K43; section 28.6.2); a kernel class, or one with subclasses bound to their names (named), is refused. code.definePackage { name, requires?, comment? } → { name, epoch } adds a package to the registry (#immutable policies, #packageDefined), listed at once without a class — with redefine true (slice WS-K42; ADR-035 K.4 item 3) it redefines a package the registry holds instead, its requirements and comment replaced, an argument absent keeping the record's value, its policies kept (#packageChanged, or noChange), answering { name, epoch, change }, a requirement cycle refused —; code.removePackage { name } → { name, epoch } removes one without classes bound to their names that no package requires (#packageRemoved). Refusals: compileFailed (a header that does not read, at its line and column; methods that do not compile, listed in the text with no position), notFound (no such package, superclass or bound class), refused { reason, properties, classification? } (the kernel's packages, a bound name, the subclasses, a protected selector, an abandoned definition with ADR-011 E.3's violation and ADR-021 C.8's sentence, an invalid declaration; a refused header change or new version carries its classification), badRequest. The change events are code.changed's class and package kinds — #classDefined, #classChanged, #classVersioned, #classRemoved, #packageDefined, #packageChanged (since slice WS-K42), #packageRemoved —, class the class's or the package's name, side and selector null. Under manytalk serve --sources-dir the session asks its sources writer after each change (askSourcesWriter:with:into:): syncClass:categories: after a definition, a header change and a new version, classRemoved:package: after a removal, syncPackage: and packageRemoved: after the package changes; the reply gains written and the writer's warnings — the files a removal leaves to delete by hand, the old file of a class that moved to another package —, never undoing the image's change.

Implementors and senders (ADR-022 J row 7; slice WS-E9.1), two read-only code.* operations of the front process, answered through PackageManager's selector index (its class comment): code.implementors { selector, from?, limit? } lists the classes bound to their names whose instance side or class side defines the selector in its own method dictionary (PackageManager implementorsOf:, sorted by class, the instance side first), code.senders { selector, from?, limit? } the methods whose literal frame, or one of their blocks', holds it (PackageManager sendersOf:, sorted by class, side and selector; a Symbol pushed as a literal counts, a Symbol inside a literal Array does not). Each answers { selector, kind, note, total, from, limit, methods: [{ class, side, selector, package, protocol }] }: kind special for the fourteen selectors the instruction sendSpecial sends (no literal names them: their senders are not found by literals), inlined for those the compiler inlines where a literal block is their receiver or argument (inlinedSelectors), ordinary otherwise, with note the sentence the browser shows for the first two (nil otherwise); total how many methods there are, methods at most limit of them (methodListLimit, 100, when absent; 1 to methodListLimitMaximum) from the 1-based position from on (1 when absent), each the browser's address of the method — the class, the side, the selector, the package it lists the class under and the protocol of the method, read through the logical reflection the other code.* operations read (section 28.1). badRequest for a missing or empty selector or a mistyped from or limit; refused { reason, properties } when the manager cannot be asked (inside a transaction). The browser's method menu opens them (Implementors, Senders) in a list that navigates to each method.

The browser's pane menus (slice WS-E10.1; ADR-021 D, ADR-005), three code.* operations and an additive field. code.findClass { pattern, limit? } is Find class: the classes bound to their names whose name matches the pattern case-insensitively — exactly, as a prefix, by its capitals (each part of the pattern that begins at an uppercase letter begins one of the name's humps, in order, those between skipped: OC and OrdCol find OrderedCollection, as Pharo and VisualWorks find a class) or as a substring (matchRankOf:pattern:parts:) —, in that order and then by name, as { pattern, total, limit, classes: [{ name, package, match }] }, at most limit of them (findClassLimit when absent; 1 to findClassLimitMaximum); a retired version is never found, an empty pattern finds nothing. code.references { name, from?, limit? } is Class references: the methods of the classes bound to their names whose literal frame, or one of their blocks', holds the global binding of the class bound to name (Smalltalk bindingAt:, the object a method's frame holds for a global; ADR-021 B.2, C.3), found as code.senders finds a selector's Symbol but by a walk of the session's own bracketed by the code-modification epoch (referencesTo:binding:), answered as { name, total, from, limit, methods } with code.senders' paging and rows, and since slice WS-K43 apart, under retired with retiredTotal and retiredText, paged as the methods are, the methods that hold a retired binding of the name instead — a class removed since, whose binding the code compiled against it keeps (ADR-021 C.6, section 28.6.6) —, both found by one primitive's walk (Behavior methodsHoldingBindingsNamed:, since the slice's review); a class's name, kind, sides, package, category and comment are read from its own state, never by a message its class side may override (Behavior nameOf:, isClass:, classOf:, packageOf: and kin), and since slice WS-K44 the rest of the reflective protocol too — its superclass chain, subclasses, method dictionary, methods, protocols, variables, declarations, shape and value kind (Behavior superclassOf:, methodDictionaryOf:, methodOf:at: and kin, the behaviorReadOf primitive) — and its code is changed without a message to it (Behavior in:addSelector:withMethod:, in:removeSelector: and a definition's steps, behaviorModifyOf), and a definition or a save of an override of any of them (ownStateSelectors) warns that only the application's own code sees it; notFound for a name no class is bound to and no method holds a retired binding of. code.removeProtocol { class, side, protocol, selectors? } is Remove protocol of a protocol with methods: every method filed under it removed, each one PackageManager apply: of a MethodRemoval as code.removeMethod applies it — its change record, and under --sources-dir its files rewritten —, every check before the first removal (a retired version, the generated initializeDeclaredBindings among the methods, selectors no longer the protocol's: stale), so that a refused protocol keeps all its methods; a protocol without a method exists only in a browser's session (Tonel stores no empty protocol, ADR-005), so the page keeps and removes those itself and this operation answers notFound for one. code.classes' entries gain superclassPackage, the package the browser lists the superclass under, for the classes pane's hierarchy, whose superclasses from another package it shows greyed; an older page ignores it.

M7's other operations (ADR-021 D; declared by slice M7.0). Every name M7's slices built answered the error tag unavailable until its slice landed (unavailableOperations), so that a page or a test calling one early got unavailable rather than unknownOperation; since slice WS-E8.2 the one left was inspect.elements, the inspector's paged indexed elements, which the owner cut from 0.1 with diag.workers, lifecycle.actors and lifecycle.closeActor (D37, question 6). Slice WS-E9.2 shipped the four (ADR-022 J row 9, below): none is unavailable now.

The 0.1.x cuts and the Workers column (ADR-021 D.3, D.7 as ADR-022 J row 9 ships them, L.5 as amended by the owner's decision D43; slice WS-E9.2). diag.workers answers RuntimeDiagnostics workers (section 31) — { executor, total, busy, attempts, spinning, sleeping, pools: [{ pool, workers, busy, attempts, spinning, sleeping }] }: reference or parallel, the worker threads, those running a process or a speculative attempt now, those of them running an attempt, the idle ones polling for work and asleep, the same per pool —, counts only, never which worker runs what. diag.processes' rows gain workers, the workers active for the process — the one running it, those running its speculative attempts' shells (under its pid) and those running the members of its structured operations at any depth, so that an evaluation running a parallelCollect: over fifteen workers counts fifteen — and workerParts { running, attempts, members }, the three it sums; and under the parallel executor a process another worker runs is listed with its name and steps (the runtime reads the snapshot inside a world stop, each worker publishing the process it runs). lifecycle.actors answers the actors this session holds a handle for, as their holders see them through the actors' logical protocol (actorsDescription): its own evaluator actor (a durable session's), the listener actor that serves it and the sources writer, then the actors its evaluations answered — every ActorControl or ActorReference an evaluation answers is kept (keepIfActor:, at most keptActorsLimit, the oldest dropped), a control's reference taken in the evaluating process, its principal —, each { ref, name, role, state, turn, control, closable, reason }: turn the pid of the turn the actor runs now (RuntimeDiagnostics actors' activeTurn, matched by the reference's identity hash), so that the listener and each evaluator are one row whose turn changes (E9.0's note). lifecycle.closeActor { ref } closes a kept actor through its control (section 15.7: ActorControl >> close; answers { ref, state }, terminated for an idle actor, closing while its active turn settles) when the session's process is the control's principal — the actors a plain session's own evaluations spawned; a durable session's evaluations run in turns of its evaluator, each a fresh process, so an actor one spawned may be closed only by that evaluation or by its own turns (ADR-017 E.2): its evaluator keeps the control, hands the front process the reference (shareActorsThrough:, shareActor:, takeSharedActors) and the row says why it is not closable. Refusals before any effect: refused { reason, text } — OwnershipError for an actor whose control the session does not hold or whose principal it is not, ActorUnavailable for one already closing or terminated, and the session's own three actors —, notFound, badRequest. inspect.elements { ref, from?, limit? } answers one page of the indexed elements of an inspected object (inspectElements:id:): { ref, size, from, limit, elements } through basicSize and basicAt: under the session's authority, each element as a field is described (with its index), at most elementsPageMaximum (256), elementsPageDefault (64) by default; size 0 for a protocol object.

Restricted Level 0 in the tools (ADR-022 N.1, N.3 and ADR-008 as amended; slice WS-E9.2). diag.levelZero answers RuntimeDiagnostics levelZero (levelZeroDiagnostics) — { mode, candidates, attempts, accepted, dropped, droppedByGuard, droppedByException, droppedByEpoch, droppedByCancellation, droppedByPressure, helped, waited, rewinds, suppressed, liveAttempts } and since slice M9.0 broader Level 0's chain counts after them (ADR-028 R.1: segments to resolvedAtPickEnd): the session's mode, restricted under manytalk --level0, broad under --level0=broad and disabled otherwise, then its counts — the sends considered for an attempt, the attempts issued, accepted and dropped, the drops by cause, the observations that helped or waited, the rewinds, the predictor's suppressions, the attempts live, and the chain's —, counts only, implementation observations outside the refinement guarantee (section 21.6), which the page shows while the mode is restricted. diag.attempts lists the live speculative attempts of restricted Level 0 beside the transactions, as RuntimeDiagnostics attempts does since slice WS-L1.2: a Level 0 attempt's record holds a transaction's seventeen elements — its owner's pid and name (a shell runs under its owner's pid), retries 0, its state issued (a preempted or held attempt too), running, done or dropped, the counts 0, the member part and the family null — and then kind level0, class (the name of its method's class), selector and slot (of the owner's table); a transaction's record has no kind. The answer counts them apart, level0 and level0ByState, byState and the other totals counting the transactions' records, total every record (attemptsAnswerOver:limitedTo:); the page lists them under Provisional attempts with the badge Level 0 beside diagnostics. Counts, names and pids, never a value.

The System reporter (slice WS-E10.2; section 31, 29.1, 21.6), three operations of the front process. diag.system answers in one reply what the System view shows (systemDiagnostics): { wordBytes, options, heap, collections, compactions, copyThreads, ledger, actors, weakReferences, levelZero, localSpace, triggers, pauses, idleTrigger, transactions, jit, tunables } — the options the session runs with, the heap now with the pauses' share of the session's wall time (heapNow:collections:compactions:; RuntimeDiagnostics heap), the count-up's record, the ledger's, the actors' and the weak references' counts and Level 0's record under a Level 0 form, read generically, since slice WS-Y4 the process-local young space's counters grouped as the page shows them (localSpaceDiagnostics; { on } alone without manytalk --low-latency), since slice WS-E11 the pressure counters — the collections by what asked for them and by their pause (triggersOver:, pausesOver: over RuntimeDiagnostics collections), the idle trigger's counts (RuntimeDiagnostics idleTrigger), the session's transaction totals (RuntimeDiagnostics transactions) and the JIT's reading (jitDiagnostics over RuntimeDiagnostics jit) —, and the settings system.set changes (tunablesOver:compactions:). system.collectGarbage { compacting? } runs one requested collection — RuntimeDiagnostics collectGarbage, or collectGarbageCompacting with compacting true, which copies under never — and answers { compacting, compacted, collections, pauseMillis, before, after } (heapSample). system.set { name, value } changes the copy threads (copyThreads, 1 to copyThreadsMaximum, manytalk --gc-threads' meaning) or the compaction setting (compaction, one of compactionSettings) from the next collection on, through RuntimeDiagnostics copyThreads: and compactionSetting:, and answers { name, value, previous }; badRequest for another name or value, refused { reason, text } when the runtime refuses, before any change. All three read or set implementation observations and controls of the implementation (section 31), never lifecycle state: setting them changes no reference semantics.

Durable sessions (the owner's decision D42, slice WS-E9.0; ADR-008 as amended). Served by manytalk serve, a session outlives its connection and is two processes. Its connection task, once the listener made it a new session (ConnectionTask >> serveDurable:), becomes the session's front process, named 'session <number>', and calls serveAs:token:queue:control:: the session's number, its id (a SessionToken: 16 bytes of operating-system entropy, compared in constant time, never printed; the page keeps it in the tab's sessionStorage and presents it when it connects), its request queue and the control cell, after which the front process spawns the session's evaluator actor, named evaluatorNameFor: the number ('session <number> evaluations'), whose behaviour is a ToolEvaluator holding the inspector's objects and the kept regions. The split's line is evaluatorOperations: eval.evaluate, inspect.object, inspect.fields, inspect.id, inspect.release, inspect.elements, diag.owner and lifecycle.regions are forwarded to the evaluator — the request's text as it arrived, one actor request each (forward:op:args:id:), answered in the evaluator's turns in their order, each turn answering the reply as JSON text, a String, which crosses back as a value; nothing of the session's objects crosses — while every other operation is answered by the front process at once: the browser (code.*), the processes and regions views (diag.*, lifecycle.self), the transcript, session.ping and server.*. The front process keeps serving while an evaluation runs: each slice (serveSlice) pushes the transcript and code changes, delivers the evaluator's answers that are ready in the order of the requests (deliverAnswers), takes what the listener handed over (takeRequests) and handles one message when one is waiting within the poll slice. When the connection ends the session detaches: it keeps its subscriptions (the queued transcript text waits for the next connection), and an evaluation that ends meanwhile is kept and pushed on the reattach as eval.completed { result | error, purpose }; it waits for a reattach for graceMillis (detachedGraceMillis, a minute, by default) and for as long as an evaluation runs, then the grace period again, and then retires: it asks the listener to forget its id (retireSession:), closes what was handed over meanwhile, closes its evaluator and ends. A SessionRequest #attach on its queue — a newer connection that presented the session's id — reattaches a detached session, and takes over an attached one: the older connection gets the push session.takenOver { number } and is closed, and its page does not reconnect by itself. Every connection the session adopts gets the push session.attached { session, number, resumed, evaluating, evaluator, graceMillis } first — the id, which the page stores and never shows; resumed false for a new session —, and the answers of an earlier connection's requests other than an evaluation are dropped. server.cancelEvaluation { pid } cancels the evaluation that runs in the process pid: this session's own — the evaluator's turn recorded its pid in the control cell's third cell — through the request the front process made, whose cancellation is the front process's own (ADR-011 C.5: the request's Task is owner-bound to it), or another session's through the listener (HttpServer >> cancelEvaluation:), which hands that session a #cancelEvaluation; the evaluation's reply is then the error evaluationCancelled, and the session, its socket, its other tools and the inspector's other objects go on — the evaluator actor and its domain stay, and an actor's turn is cancelled alone (ADR-017 D.2). A cancel does not end every turn: a cleanup of ensure: that has begun runs whole (section 8.3), and where an error in one made a task scope, a parallel collection or a transaction fail, the turn may handle that failure and go on (sections 8.7, 8.9). When a turn has not ended cancelGraceMillis after its cancel, 5 s, then since slice WS-LIM (ADR-035's notes of the slice) the front process answers the request itself, with stillRunning naming the process (giveUp:), refuses every request for the evaluator with evaluatorBusy until the turn ends (isLingering), and forwards again after that; such a turn does not keep a detached session, and a further cancel is passed on to it. server.evaluations answers { evaluations: [{ pid, session, evaluator, own }] }, the turns the sessions' evaluator actors run now (RuntimeDiagnostics actors; an evaluator is named after its session), for the processes view's Cancel… buttons. Without serveAs:token:queue:control: — a session the tests or another package build over a connection of their own — nothing of this applies: the session evaluates and inspects in its own process, and run ends with its connection, as before.

Application projects (ADR-035 B.4, B.5, the administrator's decision D119; slice WS-AP1). Under manytalk serve --project the sources writer holds the application's package names, and before every code.* change the session asks it for them (applicationPackages; nil without a project, when nothing below applies). A package of the kernel is then one the image was built with that is not among them (isKernelPackage:among:); a package defined at run time is the application's — since slice WS-K42 the writer's names grow with its definition and lose a package's name with its removal (SourcesWriter >> syncPackage:, packageRemoved:), so that image_info and test.run's default name it at once. A method belongs to the package whose extension category it is filed under, else to its class's (packageOfMethodIn:category:). Refused before effect, as refused { reason: kernel, properties, text } with the fix in the text (replyRefusedKernel:text:properties:): code.save of a method of the kernel that exists, under any category — an override would change the kernel for every process of the image, and the next build would refuse the method two files define (D119 question 4) —, and of a method filed into a kernel package; code.removeMethod of a kernel method and code.removeProtocol of a protocol holding one, before any removal; code.defineClass defining a class into a kernel package, changing a kernel class's header in place, moving a class into a kernel package or making a new version of a kernel class; code.removeClass of a kernel class and code.removePackage of a kernel package, and since slice WS-K42 code.definePackage's redefinition of a kernel package. A new method on a kernel class filed under an extension category of an application package (*Shapes) is the application's, saved and written to that package's extension file.

MCP workspaces and the change journal (ADR-035 C.4, E.2, E.6, J.3, J.9; slice WS-MC1a). The MCP endpoint (Mcp-Server's McpEndpoint) opens each workspace as a durable session of the two processes above whose connection is an in-image channel (McpChannel) instead of a WebSocket: beWorkspace:named: gives it the role mcp (role; tab otherwise), the workspace's name and its origin — the workspace handle —, its front process is named processNameFor:role:name: ('session <number> mcp <name>', the Processes view's session row with the role mcp) and its evaluator 'session <number> evaluations' as a tab's; the endpoint writes the handle into the control cell's fourth cell, from which the evaluator reads its origin. session.attached names the role. eval.evaluate takes two optional arguments: arguments, handles of this session's inspected objects, which become the arguments of the block the source answers (valueOf:with:), and printLimit, which cuts the print string with a mark saying how much was cut and adds printStringSize (describe:printLimit:) — the endpoint's cut at 10 000 characters. Every evaluation, and every test run (journalTestRun:counts:outcome:), passes the change journal's one seam (ChangeJournal record:) in the session with its source and outcome, before the reply, and runs with ChangeJournal origin bound to the session's origin, so that its change records carry the workspace handle; every code change is one applyCodeChange:, which hands PackageManager the origin and whether a files entry follows, and with a sources writer the session records the files the writer wrote for it (journalFilesOf:change:) through the same seam, keyed by the change's sequence number the manager's turn assigned, an empty list included — the manager's turn cannot ask the writer, whose turns ask the manager —, before the reply.

Tests in the running image (ADR-035 E.3; slice WS-MC2). test.run { package?, class?, selector?, kernel?, timeoutMillis? } runs SUnit tests in this live image — a durable session forwards it to its evaluator with the application's package names (forwardedTestRun:id:), so that it runs in a turn the session cancels as an evaluation —, each with TestRunner isolated under a time limit (testLimitMillis, 10 s, by default) and manytalk test's hygiene between tests (TestRunner >> beHygienic): by default the test classes of the application's packages, a package or a class naming others, a selector narrowing them, kernel true adding the kernel's; it answers { passed, failed, errors, skipped, selected, listed, unlisted, limitMillis, millis, tests: [{ name, outcome, message, stack, millis }], stillRunning?, note? }, at most testListLimit tests listed, the failures first, stillRunning the tests cancelled at their limit whose cleanups had not ended when the run left them (slice WS-LIM), and passes the change journal's seam as a #testRun entry; a workspace's evaluator writes its progress and its counts so far into the control cell's fifth to eleventh cells (runTests:id:), and at its end what it left running into the twelfth.

Errors. Unknown operations get the error tag unknownOperation, unreadable requests and missing or mistyped arguments badRequest, failed evaluations evaluationFailed with the exception's class name and message text (failureText:) and its logical stack, an unknown package, class or selector notFound, server.stop and server.cancelConnection without a listener unavailable, a cancel of the session's own connection ownConnection, an evaluation cancelled from a Processes view evaluationCancelled, an operation that needs the evaluator while an evaluation waits at its error evaluationWaiting, a choice for none that waits evaluationNotWaiting, the editing refusals compileFailed, stale and refused (above), the inspector's notReadable, notFound and refused (above) — inspect.elements' among them —, and lifecycle.closeActor's refused (above).

The stream of code changes and the dependency registry (ADR-035 K.2, K.3; the administrator's decision D140; slice WS-MV1). changes.subscribe { since?, life? } (life since the review's n3: the stream's run, answered beside seq, a since of another run replayed as a gap) subscribes this session's stream queue (changeQueueCapacity items) with SystemChangeNotifier, counting what it misses — with since, replaying from the notifier's ring in the same turn (subscribeCountingGaps:since:) — and answers { seq }, the seq published last; run pushes each record as changes.changed { kind, class, side, selector, epoch, seq, package, origin, workspace, time } (describeStreamChange:; origin the record's writer, time when it was made) and each gap mark as changes.gap { lost }, flushing the notifier every streamFlushMillis meanwhile so that the backstop's gaps reach the tab (flushStreamIfDue; the review's m1); changes.unsubscribe and the end of the session withdraw it. Until the browser's views register what they show (WS-MV2: CodeAspect >> addDependent: with CodeDependent tab: number view: aViewId notifying: …), a subscribed tab is a dependent of every aspect. My writer — 'workspace w…', 'browser session 3' (an evaluator's its session's, sessionNumber), 'mcp' — is the owner word of my dependent; an evaluation and a test run of mine run under ChangeJournal writer bound to 'evaluation in ' and it (asEvaluationDo:), so that the records they make name them, and the end of the session releases my registrations (releaseRegistrations).

The page's views and several writers (ADR-035 K.2, K.3; the administrator's decision D140; slice WS-MV2). changes.watch { view, items } registers what one view of the page shows — the browser's lists and panes are the view 'browser' — as CodeAspects (aspectOf:), replacing what it registered before (watchView:id:): each view is a dependent of its own, my writer and the view (dependentOfView:queue:, CodeDependent tab:view:notifying:'s form), with a queue of its own (a ToolView), which run drains into changes.changed { view, aspect, … } and changes.gap { view, lost, dropped? } (viewOutput:of:); my tab's own changes reach none of its views (the registry re-bases them), and the page applies its own evaluations' from the stream. The editor's base: code.save { absent: true } of a New method pane and code.defineClass { absent: true } of a New class pane are applied expecting the target's absence in PackageManager's turn (applyExpectingAbsent:change:, the replay's check of WS-RJ1) and refused stale { exists: true } once another writer made it (replyExists:text:); code.defineClass { base: { definition, comment, state } } of the class pane over an existing class is refused stale { definition, comment, state } — theirs — when the class's header or comment is no longer what the pane loaded (replyClassStale:class:; the header compared in my process, the deciding parts and the comment again in PackageManager's turn, classBaseOf:class:), and stale { removed: true } when the class was removed since; code.class answers state for it, and code.source answers retired, which the page takes for a method gone with its class; since the slice's review a new version of a class, its removal and its definition under the name stale every method's epoch (SystemChangeNotifier class >> replacesMethods:); a method's stale refusal no longer invites a second save: the page compares. changes.list { limit? } answers the ring's latest records newest first and changes.versions { seq } a record's two sources (the Changes view); changes.marks answers what the MCP workspaces' registrations name (SystemChangeNotifier aspectsWithOwnersBeginning:), the browser's marks. activity.subscribe subscribes my activity queue with the listener actor (HttpServer >> subscribeActivity:), whose records of sessions and workspaces opened and closed and of evaluations started, ended and cancelled (noteActivity:, from forward:op:args:id: and deliver:) run pushes as activity events; activity.unsubscribe and the end of the session withdraw it. The end of the session releases every view's registrations with mine.

Files changed on disk, and a second process (ADR-035 K.7, K.8; the administrator's decision D140, K6 (b) and K7 (a); slice WS-MV5). With a sources writer, every code change (codeChangingOperations: code.save, code.removeMethod, code.removeProtocol, code.defineClass, code.removeClass, code.definePackage, code.removePackage) first asks it (refusesChange:args:id:, SourcesWriter >> refusalForTargets:): in a process that serves the project read-only — another process holds the project's lock — it is refused readOnly, naming the writing process; a change of a target whose file changed on disk since the image read or wrote it is refused conflict { files } until the file is taken in or is the image's again, before any effect. While a tab is connected its pump has the writer poll the files every two seconds (pollDiskIfDue; a one-way message), so that a change on disk reaches the views that registered it, as a change of the writer disk (changes.changed's kinds methodOnDisk, classOnDisk, packageOnDisk). code.diskChanges { paths? } answers what differs — { files: [{ path, hash, targets: [{ key, kind, class, side, selector, state, disk, category, image, base }] }], readOnly } —, and code.loadFromDisk { files: [{ path, hash, keep? }] } — the page's Load from disk…, the MCP endpoint's adopt_changes after the user's approval — takes the disk's versions in through PackageManager under my rules (B.5's refusals) and the writer disk, the files as the caller saw them (hash) or not at all (changedAgain), a target changed in both kept as the image's where keep names it (and then written over the file); since slice WS-K45 the packages' records first, then the classes, then the methods saved, then those removed, then the classes removed; a package's record — its package.st's requirements and comment — is taken in as a redefinition through the manager's checks (adoptPackage:path:application:: an unknown requirement or a cycle refused with the manager's text and left untaken, never half applied; a package added or removed on disk, a changed policy or #globals not taken in, each with its sentence), and a file past the poll's limit is not taken in (refused: restart from the files). session.attached carries readOnly. Since slice WS-MV10 (K.7's take-over) a connected tab's pump also reads the writer's floor after each poll and pushes session.floor { readOnly, before } when it changed (pushFloorIfChanged): readOnly null once this process took writing over from a writer that ended, else the process that writes now.

The agents' workspaces by their numbers. server.workspaces answers { workspaces: [{ workspace, session }] }, which number a workspace has whose handle a change record names: the listener keeps them (HttpServer >> workspaceNumbers), and the page shows the number everywhere and the handle nowhere.

The standing grants (the administrator's decision D145; slice WS-MV7). An overwrite's approval asked for a Claude Code session carries a third choice — replace, and don't ask again for this session —, which approvals.answer takes as #grant; approvals.list and approvals.subscribe answer the grants in force beside the approvals (standingGrants, describeGrant:), the approval events add granted and grantEnded, and approvals.revoke { grant } hands the listener the user's Revoke with my session's id (revokeGrant:id:, HttpServer >> revokeGrant:presenting:), taken from a live tab alone.

My queues. Each has one producer and one consumer, so each is the quick SharedQueue (producers: #one consumers: #one). I make it and give its reference to one actor alone, and an actor runs one turn at a time: my evaluator puts the actors that its evaluations answer, the Transcript service its output, SystemChangeNotifier the changes, the stream and, with the CodeRegistry it owns, the notices of each view, and the listener the activity and the approvals. My front process alone takes, for a session is one object of that process.

Waiting for events (slice WS-K89; the administrator's decision D189, round GC0's M0; ADR-035's notes of the slice). A durable session made over a connection that signals its input — an MCP workspace's McpChannel (signalsInput) — waits for events rather than polling its connection every pollTimeoutMillis (waitsForEvents, decided at serveAs:token:queue:control:): a slice reads my process's event count first, and with no message waiting waits for an event or my next deadline (awaitEvent, nextDeadline) — the channel's requests, the listener's, the shared actors, my evaluator's answers (each forwarded request's future watched), every queue my pump takes (watched:); detached, the grace's end too. No wait lasts over backstopMillis; a backstop wake looks without allocating (probe) and counts work no signal announced (missedWakes). A browser tab's session polls its socket as before.

Low space (ADR-032 E.11.10; the administrator's decision D200; slice WS-LS4). A browser tab's pump compares the heap's count of low-space level changes (lowSpaceChanges, RuntimeDiagnostics lowSpaceChanges, a load) with the one it pushed last and pushes system.lowSpace { state, episodes, criticals, liveWords, boundWords, lowestRoomWords } at each change (pushLowSpaceIfChanged); session.attached carries lowSpace, the present state, when it is not normal (lowSpaceAtAttach), so that a tab that reattaches learns it; the page shows a banner while the state is low or critical. An MCP workspace's session (role mcp) pushes nothing: the endpoint tells its client. diag.system's heap carries the level, the episodes and the least room. stubLowSpace: is the tests' seam.

An evaluation that waits at its error (the administrator's decisions D243 and D267; ADR-035's notes on it). eval.evaluate { waitAtError: true } of a durable session answers { waiting } at an error that leaves a choice — number, text, stack, restarts, resumable, sendAgain, borrows, secondsLeft —, and the evaluation stands at the error, in the handler of evaluate:id:, until eval.choose { number, choice, restart?, sources?, handles? } says how it goes on: restart, value, sendAgain or giveUp. In the evaluator's turn EvaluationQuestion asks and makes the transfer; EvaluationWait is what the turn and I share, where a choice, the end of the time (the image's global EvaluationWaitSeconds, 600) and a cancel are put in order. I take the turn's posts (takeWaitPosts) and, holding the wait, answer what was sent before the evaluation, then its open call, or push eval.waiting to a page that came later (tellOf:refused:), and I give the choice on (choose:id:), whose request the evaluation's next reply answers; ADR-035 has a table of who answers which request, once. Meanwhile the operations that need my evaluator are refused evaluationWaiting; session.attached carries waiting and the evaluation's purpose, and every error I answer carries waiting (errorText:tag:text:waiting:). A workspace's cancel of a later call leaves the wait alone (cancelRequestsFrom:through:in:). A cancel, my end and a page that does not come back within the grace period end the wait and let the evaluation wait nowhere again (cancel:, finish, serveDetached), since a wait in a cleanup sees no cancellation. Without waitAtError none of this exists."

Class {
	#name : #ToolSession,
	#superclass : #IdentityObject,
	#instVars : [ 'connection', 'subscribed', 'queue', 'listener', 'regions', 'changeQueue', 'changesSubscribed', 'inspected', 'lastHandle', 'sourcesWriter', 'number', 'sessionToken', 'requests', 'control', 'evaluator', 'evaluatorReference', 'answers', 'generation', 'detachedAt', 'completion', 'graceMillis', 'connections', 'retired', 'actors', 'lastActorHandle', 'actorQueue', 'role', 'workspaceName', 'origin', 'expecting', 'stream', 'streamSubscribed', 'streamFlushed', 'views', 'activityQueue', 'writing', 'approvalQueue', 'diskPolled', 'floorWord', 'epoch', 'eventWaits', 'missedWakes', 'suspect', 'backstopEnds', 'watchedQueues', 'lowSpacePushed', 'lowSpaceStub', 'cancelGrace', 'lingering', 'cancelledThrough', 'wait', 'lastWaitKey', 'builtPackages', 'steps' ],
	#category : 'Web-Tools'
}

{ #category : #constants }
ToolSession class >> ownStateSelectors [
	"The class-side selectors whose override the tools warn of (slice WS-K43 and its review, slice WS-K44): the messages that tell what a class is, where it belongs and what it defines, and those that change its code — its name, class, kind, sides, package, category and comment (Behavior's nameOf:, classOf:, isClass:, isMeta:, instanceSideOf:, packageOf:, categoryOf:, commentOf:), its superclass chain, subclasses, method dictionary, selectors, methods and protocols, instance and class variables, class-side declarations, instance shape, value kind and descriptor (superclassOf:, subclassesOf:, methodDictionaryOf:, methodOf:at:, instanceVariableNamesOf: and their siblings, the behaviorReadOf primitive), and the installs, removals and a definition's steps (in:addSelector:withMethod:, in:removeSelector:, privateSealDefined:, privateBind:, privateIn:update:, behaviorModifyOf). The tools read and change all of it without a message to the class, so none of these overrides misleads them: the warning says that only the application's own code sees it (overrideWarningFor:selector:)."
	^ #(#name #class #isClass #isMeta #instanceSide #package #category #comment
		#superclass #withAllSuperclasses #subclasses #allSubclasses #withAllSubclasses #allInstanceVariableNames
		#methodDictionary #selectors #includesSelector: #compiledMethodAt: #compiledMethodAt:ifAbsent: #lookupSelector:
		#protocols #protocolOf: #selectorsInProtocol:
		#instanceVariableNames #classVariableNames #classSideDeclarations #classVariableBindingAt: #instanceShape #isValueClass #valueDescriptor
		#addSelector:withMethod: #primAddSelector:withMethod: #privateAddSelector:withMethod:
		#removeSelector: #primRemoveSelector: #privateRemoveSelector:
		#privateSealDefined #privateBind #privateUpdate: #privateSealClassSide)
]

{ #category : #'instance creation' }
ToolSession class >> on: aWebSocketConnection [
	^ self basicNew setConnection: aWebSocketConnection
]

{ #category : #constants }
ToolSession class >> backstopMillis [
	"The longest wait for an event of a session that waits for events (slice WS-K89; awaitEvent): its look at its inputs then allocates nothing, and work it finds is a missed wake, counted (missedWakes). The MCP endpoint's is the same (McpEndpoint class >> backstopMillis)."
	^ 1000
]

{ #category : #constants }
ToolSession class >> pollTimeoutMillis [
	"How long run waits for a message before serving the transcript queue again: the server's poll slice."
	^ HttpServer pollTimeoutMillis
]

{ #category : #constants }
ToolSession class >> diagnosticsLimit [
	"How many records diag.actors, diag.waitChains, diag.grants (of each kind) and diag.attempts answer without a limit argument: every answer is rendered as JSON by this session's task, and a session may hold as many actors as the actor table admits at once (manytalk --ledger-actors), as many wait chains as it has parked processes and as many transactions as it has processes."
	^ 50
]

{ #category : #constants }
ToolSession class >> diagnosticsLimitMaximum [
	"The largest limit argument diag.actors, diag.waitChains, diag.grants and diag.attempts accept."
	^ 1000
]

{ #category : #constants }
ToolSession class >> attemptFieldNames [
	"The names diag.attempts gives the elements of a RuntimeDiagnostics attempts record: ADR-019 N's eight (the fields WS-T1.3 chose), then ADR-020 N.1's — the transaction-local grants held, the open atomicNested: layers, a family member's parent pid, position, mode, state, candidate outcome and re-executions, and the family a parent's record carries (WS-E7.1) —, then the four a speculative attempt of restricted Level 0 appends (ADR-022 N.1; its records since slice WS-L1.2, named by slice WS-E9.2): its kind (level0), the name of its method's class, its selector and its slot in the owner's table. A transaction's record ends with the family: it has no kind."
	^ #('pid' 'name' 'retries' 'state' 'waitKind' 'reads' 'redo' 'undo' 'grants' 'layers' 'parent' 'position' 'mode' 'member' 'outcome' 'reexecutions' 'family' 'kind' 'class' 'selector' 'slot')
]

{ #category : #constants }
ToolSession class >> levelZeroFieldNames [
	"The names diag.levelZero gives the elements of RuntimeDiagnostics levelZero (ADR-022 N.1, N.3; slice WS-E9.2): the session's Level 0 mode, then its counts — the sends considered for an attempt, the attempts issued, accepted and dropped, the drops by cause (a guard, an exception, a moved code epoch, a cancellation, a resource refusal), the observations that helped or waited, the rewinds, the predictor's suppressions and the attempts live —, and since slice M9.0 broader Level 0's chain counts (ADR-028 R.1): the segments opened, released and recovered, the recoveries by cause (interference, a dropped callee, a moved code epoch, an authority change, a cancellation, exhausted bookkeeping), the owned stores logged, the shared reads recorded and writes buffered, the writes released and the chains resolved by the bound on a buffered write."
	^ #('mode' 'candidates' 'attempts' 'accepted' 'dropped' 'droppedByGuard' 'droppedByException' 'droppedByEpoch' 'droppedByCancellation' 'droppedByPressure' 'helped' 'waited' 'rewinds' 'suppressed' 'liveAttempts' 'segments' 'released' 'recovered' 'recoveredByInterference' 'recoveredByDrop' 'recoveredByEpoch' 'recoveredByAuthority' 'recoveredByCancellation' 'recoveredByExhaustion' 'storesLogged' 'sharedReads' 'sharedWrites' 'writesReleased' 'resolvedByStepBound' 'resolvedAtPickEnd')
]

{ #category : #constants }
ToolSession class >> familyFieldNames [
	"The names diag.attempts gives the elements of the family entry a RuntimeDiagnostics attempts record of a family's parent carries (ADR-020 N.1; WS-E7.1)."
	^ #('owner' 'positions' 'frontier' 'succeeded' 'failed' 'cancelled' 'invalidations' 'reexecutions' 'window' 'unstarted' 'doomed')
]

{ #category : #constants }
ToolSession class >> keptRegionsLimit [
	"How many regions a session keeps for lifecycle.regions — the OwnedRegions and SharedRegions its evaluations answered, both kinds counted together —; beyond it the oldest is dropped, whatever its kind. The session's task owns the OwnedRegions it created, so they retire with the task when the connection ends (ADR-018 G.3); a shared region stays usable through the references to it whoever manages it (section 4.14.4, 4.14.5)."
	^ 16
]

{ #category : #constants }
ToolSession class >> grantFieldNames [
	"The names lifecycle.regions gives the elements of an OwnedRegion >> grants or SharedRegion >> grants record (ADR-018 K; ADR-019 J.9)."
	^ #('mode' 'footprintKind' 'holderPid' 'state')
]

{ #category : #constants }
ToolSession class >> leaseFieldNames [
	"The names diag.grants gives the elements of a RuntimeDiagnostics leases record (ADR-018 K), the seventh the age of a transaction-local lease's transaction, nil for an ordinary lease (ADR-020 I.8; WS-A10.2 appended it, WS-E7.1 names it), the eighth and ninth the lease's region — its domain's kind and its diagnostic id, the id lifecycle.regions shows, never an address; nil for shared storage (ADR-021 D.7; WS-A11.1 appended them, WS-E8.4 names them)."
	^ #('kind' 'class' 'state' 'holderPid' 'depth' 'coverage' 'transaction' 'regionKind' 'regionId')
]

{ #category : #constants }
ToolSession class >> collectionFieldNames [
	"The names diag.collections gives the elements of RuntimeDiagnostics collections (ADR-021 E.1, D.7; slice WS-E8.4): the collections so far, the total and the longest pause in milliseconds, the words the last collection left live and the root slots it visited; since slice WS-E11 (ADR-032 E) the collections by what asked for them and by their pause, as collectionTriggers and pauseBuckets name them."
	^ #('count' 'totalMillis' 'maxMillis' 'lastLiveWords' 'lastRootsVisited' 'byThreshold' 'byRequest' 'byIdle' 'bySave' 'byBackstop' 'byLocalSpaceFull' 'byLayoutChange' 'pausesBelow1Ms' 'pauses1To10Ms' 'pauses10To50Ms' 'pauses50To100Ms' 'pausesFrom100Ms')
]

{ #category : #constants }
ToolSession class >> collectionTriggers [
	"What asked for a collection, each with its element's name in RuntimeDiagnostics collections (ADR-032 E, E.10; slice WS-E11, the System view's group C): the heap rule's threshold, a request, the idle trigger, an image's save, the idle trigger's memory backstop, the young space's refill refused at the allocation bound (manytalk --low-latency), a change of a class's variables (section 28.3)."
	^ #(#('threshold' 'byThreshold') #('requested' 'byRequest') #('idle' 'byIdle') #('save' 'bySave') #('backstop' 'byBackstop') #('localSpaceFull' 'byLocalSpaceFull') #('layoutChange' 'byLayoutChange'))
]

{ #category : #constants }
ToolSession class >> pauseBuckets [
	"The pause buckets, each with its element's name in RuntimeDiagnostics collections (slice WS-E11): below 1 ms, 1 to 10, 10 to 50, 50 to 100, 100 ms and more."
	^ #(#('below1Ms' 'pausesBelow1Ms') #('from1To10Ms' 'pauses1To10Ms') #('from10To50Ms' 'pauses10To50Ms') #('from50To100Ms' 'pauses50To100Ms') #('from100Ms' 'pausesFrom100Ms'))
]

{ #category : #constants }
ToolSession class >> idleTriggerFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics idleTrigger (ADR-032 E.10; slice WS-E11, the System view's group A): whether it is on, its collections and those a process waited for, the backstop's compactions and their waits, the gaps declined — not worthwhile, the predicted pause past the bound, an actor's turn pending —, the decisions a timer put off, the last and the longest idle collection's predicted pause and pause in microseconds."
	^ #('on' 'collections' 'waits' 'backstops' 'backstopWaits' 'unworthy' 'unfit' 'pendingTurns' 'deferred' 'lastPredictedMicros' 'lastMicros' 'longestPredictedMicros' 'longestMicros')
]

{ #category : #constants }
ToolSession class >> transactionFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics transactions (ADR-019 N as amended; slice WS-E11, the System view's group D): the commits, the retries and of them the conflicts and the waits, the aborts and by cause."
	^ #('commits' 'retries' 'conflicts' 'waits' 'aborts' 'abortsByException' 'abortsByCancellation' 'abortsByExhaustion')
]

{ #category : #constants }
ToolSession class >> jitFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics jit (ADR-036 as amended; slice WS-E11, the System view's group D): the setting, the table's entries and those with code, their bytes, the region's bytes used, its size and its limit, its flushes and growths, whether it is full, and the exits by cause (each { cause, count }; null unless MANYTALK_JIT_STATS merges them)."
	^ #('setting' 'entries' 'compiled' 'compiledBytes' 'usedBytes' 'budgetBytes' 'limitBytes' 'flushes' 'grows' 'full' 'exits')
]

{ #category : #constants }
ToolSession class >> methodCacheFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics methodCache (ADR-039 I; slice WS-M2): the sets in force, whether the session fixed them (--method-cache-sets), and the image's methods, from which their number follows otherwise."
	^ #('sets' 'fixed' 'methods')
]

{ #category : #constants }
ToolSession class >> stackLimit [
	"How many frames of an evaluation's logical stack evaluationFailed answers at most (ADR-021 D.5): the innermost, from the signal outward."
	^ 64
]

{ #category : #constants }
ToolSession class >> stackSourceLimit [
	"How many characters of source are compiled again at most to tell where the frames of one stack are, each method once: about a tenth of a second. A frame whose method doesn't fit in says so (sourceLeftOut)."
	^ 10000
]

{ #category : #constants }
ToolSession class >> sourceLineLimit [
	"How many characters of a source's line a frame shows at most."
	^ 160
]

{ #category : #constants }
ToolSession class >> scopeFieldNames [
	"The names diag.grants gives the elements of a RuntimeDiagnostics scopes row (ADR-018 K)."
	^ #('kind' 'state' 'ownerPid' 'positions' 'unsettled' 'cancelled')
]

{ #category : #constants }
ToolSession class >> structuredLedgerCounts [
	"The elements of RuntimeDiagnostics ledgerCounts that diag.grants answers, with their names: the live regions (9) and ADR-018 J's five — the live leases, the lease capacity, the live structured operations, the aggregate capacity, the temporary footprints (11 to 15) — and ADR-041 I.1's two, the offer channels and the offers (16 and 17)."
	^ #(#(9 'regions') #(11 'leases') #(12 'leasesCapacity') #(13 'scopes') #(14 'aggregatesCapacity') #(15 'temporaryFootprints') #(16 'offerChannels') #(17 'offers'))
]

{ #category : #constants }
ToolSession class >> unavailableOperations [
	"The operation names of M7's slices (ADR-021 D.1, D.3, D.5, D.7) that answered the error tag unavailable — declared by slice M7.0 so that the dispatch knew them before their slices; each of WS-E8.1 to E8.4 removed the names it built (E8.1 code.save, code.removeMethod, code.export, code.subscribe and code.unsubscribe; E8.3 inspect.object, inspect.fields, inspect.id, inspect.release and diag.owner; E8.4 diag.collections and server.cancelConnection; E8.2 code.classify, code.defineClass, code.removeClass, code.definePackage and code.removePackage), and slice WS-E9.2 the last, inspect.elements, which the owner had cut from 0.1 to a 0.1.x release with diag.workers, lifecycle.actors and lifecycle.closeActor (D37, question 6; ADR-022 J row 9): none is left."
	^ #()
]

{ #category : #constants }
ToolSession class >> keptActorsLimit [
	"How many actors a session keeps for lifecycle.actors — the ActorControls and ActorReferences its evaluations answered —; beyond it the oldest is dropped. Keeping one keeps the actor's reference (and control) alive, not the actor: an idle accepting actor lives on anyway, a terminated one is reclaimed once the runtime refers to it no more (ADR-017, M4 slice 0)."
	^ 16
]

{ #category : #constants }
ToolSession class >> elementsPageDefault [
	"How many indexed elements inspect.elements answers without a limit argument (slice WS-E9.2): the Inspector's page."
	^ 64
]

{ #category : #constants }
ToolSession class >> elementsPageMaximum [
	"The most indexed elements one inspect.elements answers (ADR-021 D.3: at most 256 per request)."
	^ 256
]

{ #category : #constants }
ToolSession class >> workersFieldNames [
	"The names diag.workers gives the elements of RuntimeDiagnostics workers (ADR-021 D.7, ADR-022 J row 9; slice WS-E9.2): the executor, its worker threads, the busy ones, those running a speculative attempt, the idle ones polling and asleep, and the pools."
	^ #('executor' 'total' 'busy' 'attempts' 'spinning' 'sleeping' 'pools')
]

{ #category : #constants }
ToolSession class >> workerPoolFieldNames [
	"The names diag.workers gives the elements of a pool's record in RuntimeDiagnostics workers (slice WS-E9.2)."
	^ #('pool' 'workers' 'busy' 'attempts' 'spinning' 'sleeping')
]

{ #category : #constants }
ToolSession class >> workerPartNames [
	"The names diag.processes gives the elements of a process record's workerParts (slice WS-E9.2; ADR-022 L.5 as amended by D43): the worker running the process, those running its speculative attempts, those running the members of its structured operations."
	^ #('running' 'attempts' 'members')
]

{ #category : #constants }
ToolSession class >> inspectedObjectsLimit [
	"How many objects a session keeps for the inspector (ADR-021 D.3), each under its handle: the values with state eval.evaluate answered and the fields with state inspect.fields answered; beyond it the least recently handed out is released (handleFor:). The table is part of the session, so what it holds stays alive until it is released, dropped or the connection ends."
	^ 64
]

{ #category : #constants }
ToolSession class >> inspectedTextLimit [
	"The longest printString the inspector answers, in characters (inspect.object, inspect.fields); a longer one is cut and ends with an ellipsis, so that one field holding a large collection does not swell the answer. eval.evaluate's printString is not cut."
	^ 1000
]

{ #category : #constants }
ToolSession class >> protocolClassNames [
	"The classes whose instances inspect.object calls protocol objects (kind protocol; ADR-021 D.3): the protocol classes of the runtime's boundary table (ADR-011 C.5, mt_authority::boundary::BoundaryKinds), whose instances cross every boundary as references and grant only through their own protocol — futures, cancellation capabilities, processes, transfer receivers, shared references, safe callables, compiled code with its capture manifests, value descriptors, outcomes with their failure and cancellation descriptions, transfer units, actor references and shared regions; and transfer arguments, which cross with a message to an actor alone. The table's other protocol objects, classes and metaclasses, are inspect.object's kind class."
	^ #(#Future #CancellationCapability #Process #TransferReceiver #SharedReference #SafeCallable #CompiledMethod #CompiledBlock #CaptureManifest #ValueDescriptor #Outcome #FailureDescription #CancellationDescription #TransferUnit #ActorReference #SharedRegion #TransferArgument)
]

{ #category : #constants }
ToolSession class >> ownerFieldNames [
	"The names diag.owner gives the elements of a RuntimeDiagnostics ownerOf: record (ADR-021 D.3; slice WS-A11.1): the owning domain, the owning process's pid, the owning actor's reference hash, the reference-free mark."
	^ #('domain' 'pid' 'actor' 'referenceFree')
]

{ #category : #constants }
ToolSession class >> changeQueueCapacity [
	"How many SystemChanges this session's change queue holds before SystemChangeNotifier drops further changes for it (it never waits for a subscriber); a session drains its queue at every poll, so only an evaluation in progress lets it fill."
	^ 256
]

{ #category : #constants }
ToolSession class >> streamFlushMillis [
	"How often a tab's pump flushes SystemChangeNotifier while its stream is subscribed (flushStreamIfDue)."
	^ 1000
]

{ #category : #constants }
ToolSession class >> detachedGraceMillis [
	"How long a durable session whose connection ended waits for a reattach before it retires, when no evaluation of it runs (the owner's decision D42: about a minute) — a reload takes well under a second; the grace period starts again when an evaluation that ran while detached ends."
	^ 60000
]

{ #category : #constants }
ToolSession class >> cancelGraceMillis [
	"How long a cancelled turn of my evaluator has to end before I answer its request myself (slice WS-LIM; ADR-035 E.4): a cleanup of ensure: that has begun runs whole and cannot be cancelled (section 8.3), so one that never ends would leave the request without an answer. Longer than TestRunner's own grace, so that a cancelled test run answers with what it knows; with a call's limit below the client's windows (E.4) and the supervisor's margin (J.6, 30 s)."
	^ 5000
]

{ #category : #constants }
ToolSession class >> testLimitMillis [
	"test.run's time limit of each test without timeoutMillis (ADR-035 E.3): 10 s, manytalk test's under --parallel."
	^ 10000
]

{ #category : #constants }
ToolSession class >> testListLimit [
	"The most tests test.run lists (ADR-035 E.3): the counts cover every test."
	^ 1000
]

{ #category : #constants }
ToolSession class >> textOfFailureWhenCancelled: aString [
	"What a cancelled evaluation's text says of the error aString that came up before it had ended (slice WS-LIM)."
	^ '. An error came up before it had ended, most likely in a cleanup (ensure:) after the cancel: ', aString
]

{ #category : #constants }
ToolSession class >> testMessageLimit [
	"Where test.run cuts a test's message, in characters."
	^ 1000
]

{ #category : #constants }
ToolSession class >> evaluatorOperations [
	"The operations a durable session forwards to its evaluator actor (slice WS-E9.0): the evaluation, the test run (slice WS-MC2; ADR-035 E.3: in a turn of the evaluator, so that it is cancelled as an evaluation is) and every operation that reads the objects it keeps — the inspector's handles and the kept regions. Every other operation is answered by the front process, an evaluation running or not."
	^ #('eval.evaluate' 'test.run' 'inspect.object' 'inspect.fields' 'inspect.id' 'inspect.release' 'inspect.elements' 'diag.owner' 'lifecycle.regions')
]

{ #category : #'durable sessions' }
ToolSession class >> textOfStillRunning: someProcesses role: aRole [
	"What goes on after 'the evaluation was asked to stop, ' when its turn has not ended within its grace, someProcesses as stillRunning lists them, and what to do meanwhile: an MCP workspace's words for the role mcp, a browser tab's otherwise (slice WS-LIM). It says that the turn still runs, not what it runs, which I do not know."
	| process where |
	process := someProcesses at: 1.
	where := (process at: 'pid') isNil ifTrue: [ process at: 'process' ] ifFalse: [ 'process ', (process at: 'pid') printString, ' (', (process at: 'process'), ')' ].
	^ 'but is still running as ', where, ', perhaps in a cleanup (ensure:), which nothing cuts off. ',
		(aRole == #mcp
			ifTrue: [ 'This workspace evaluates, inspects and runs tests again once it has ended, and refuses until then: go on in another workspace (open_workspace), ask it to stop again (cancel_evaluation), or close this one (close_workspace); diagnostics { view: processes } shows the process' ]
			ifFalse: [ 'This session evaluates, inspects and runs tests again once it has ended, and refuses until then: go on in a new tab, or ask it to stop again in the Processes view, which shows the process' ])
]

{ #category : #constants }
ToolSession class >> evaluatorNameFor: aNumber [
	"The name of session aNumber's evaluator actor, which its turns' processes carry: what the processes view shows on an evaluation's row."
	^ 'session ', aNumber printString, ' evaluations'
]

{ #category : #constants }
ToolSession class >> processNameFor: aNumber role: aRole name: aNameOrNil [
	"The name of session aNumber's front process (slice WS-MC1a; ADR-035 C.4): 'session <number>' for a browser tab's (#tab), 'session <number> mcp <name>' for an MCP workspace's (#mcp) — the session row the Processes view shows with the role mcp and the workspace's name, which a browser tab's server.cancelConnection does not name (the workspace is the endpoint's, not a connection of the listener). The name is the workspace's as the endpoint made it safe (letters, digits, spaces, '-', '_', '.')."
	(aRole == #mcp) ifFalse: [ ^ 'session ', aNumber printString ].
	^ 'session ', aNumber printString, ' mcp ', (aNameOrNil ifNil: [ aNumber printString ])
]

{ #category : #constants }
ToolSession class >> sessionNumberOfEvaluator: aName [
	"The session number an evaluator actor's name carries (evaluatorNameFor:), or nil for any other name."
	| prefix suffix digits |
	prefix := 'session '.
	suffix := ' evaluations'.
	(aName isKindOf: String) ifFalse: [ ^ nil ].
	(aName size > (prefix size + suffix size) and: [ (aName beginsWith: prefix) and: [ aName endsWith: suffix ] ]) ifFalse: [ ^ nil ].
	digits := aName copyFrom: prefix size + 1 to: aName size - suffix size.
	(digits allSatisfy: [ :each | each isDigit ]) ifFalse: [ ^ nil ].
	^ digits asInteger
]

{ #category : #constants }
ToolSession class >> methodListLimit [
	"How many methods code.implementors and code.senders answer without a limit argument (ADR-022 J row 7; slice WS-E9.1): a page of the browser's list, the rest asked for from the position after it."
	^ 100
]

{ #category : #constants }
ToolSession class >> methodListLimitMaximum [
	"The largest limit argument code.implementors and code.senders accept: every answer is rendered as JSON by the session's front process."
	^ 1000
]

{ #category : #constants }
ToolSession class >> inlinedSelectors [
	"The selectors the code generator compiles inline, with no send and so no literal naming them, where their receiver or argument is a literal block of the form it takes (mt_compiler's inline_form, CodeGenerator >> inlineShapeOf:): the conditionals, the loops with to:do: and to:by:do:, and since slice WS-K90 the ifNil:-family (ADR-004's amendment). code.senders names them as such; ToolSessionTest >> testInlinedSelectorsAreTheCompilersInlineForms compiles each inline form and finds no literal of it, and checks the list against CodeGenerator class >> inlinedSelectors, the code generator's own."
	^ #(#ifTrue: #ifFalse: #ifTrue:ifFalse: #ifFalse:ifTrue: #and: #or: #whileTrue: #whileFalse: #whileTrue #whileFalse #repeat #to:do: #to:by:do: #ifNil: #ifNotNil: #ifNil:ifNotNil: #ifNotNil:ifNil:)
]

{ #category : #constants }
ToolSession class >> findClassLimit [
	"How many classes code.findClass answers without a limit argument (slice WS-E10.1): the Find class dialog's list, the best matches first."
	^ 50
]

{ #category : #constants }
ToolSession class >> findClassLimitMaximum [
	"The largest limit argument code.findClass accepts: every answer is rendered as JSON by the session's front process."
	^ 1000
]

{ #category : #constants }
ToolSession class >> findClassMatches [
	"The words code.findClass answers as match for the ranks matchRankOf:pattern:parts: gives, the capitals of either kind alike."
	^ #('exact' 'prefix' 'capitals' 'capitals' 'substring')
]

{ #category : #constants }
ToolSession class >> heapFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics heap (slice WS-E10.2): the ceiling or the fixed heap, the threshold, the carved and the touched words, the last pause, the session's wall time, the copy threads and V0 in force, auto's switch, the most copy threads a run-time setting takes."
	^ #('ceilingWords' 'fixedWords' 'thresholdWords' 'carvedWords' 'touchedWords' 'lastMillis' 'elapsedMillis' 'copyThreads' 'breakEvenWords' 'switched' 'copyThreadsMaximum')
]

{ #category : #constants }
ToolSession class >> compactionFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics compactions (ADR-034 B.4; slice WS-E10.2)."
	^ #('compactions' 'lastMillis' 'maxMillis' 'lastLiveWords' 'lastMovedWords' 'densePrefixWords' 'lastThreads' 'setting' 'switches' 'sideTableWords')
]

{ #category : #constants }
ToolSession class >> copyThreadFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics copyThreads (ADR-032 D.3 to D.5; slice WS-E10.2); each step's are copyThreadStepNames."
	^ #('knee' 'breakEvenWords' 'placement' 'countUpMicros' 'ended' 'steps' 'lastThreads' 'lastPlanned' 'observed' 'lastSlowdownPermille' 'mismatch' 'refusedClaims')
]

{ #category : #constants }
ToolSession class >> copyThreadStepNames [
	"The names of a count-up step's elements in RuntimeDiagnostics copyThreads: its threads, the words it copied and its time in nanoseconds."
	^ #('threads' 'words' 'nanos')
]

{ #category : #constants }
ToolSession class >> ledgerFieldNames [
	"The names diag.system gives the seventeen counts of RuntimeDiagnostics ledgerCounts (harness requirement 10; ADR-018 J, ADR-041 I.1; slice WS-E10.2)."
	^ #('children' 'childrenCapacity' 'endpoints' 'endpointsCapacity' 'pendingEndpoints' 'readyEndpoints' 'abandonedEndpoints' 'discardedUnits' 'regions' 'sharedStorages' 'leases' 'leasesCapacity' 'scopes' 'aggregatesCapacity' 'temporaryFootprints' 'offerChannels' 'offers')
]

{ #category : #constants }
ToolSession class >> actorCountNames [
	"The names diag.system gives the elements of RuntimeDiagnostics actorCounts (ADR-017 F.1)."
	^ #('existing' 'reclaimed' 'capacity')
]

{ #category : #constants }
ToolSession class >> weakReferenceNames [
	"The names diag.system gives the elements of RuntimeDiagnostics weakReferences (ADR-023 D.5)."
	^ #('cleared' 'ephemeronsCleared' 'symbolsDropped' 'actorsCollected')
]

{ #category : #constants }
ToolSession class >> localSpaceFieldNames [
	"The names diag.system gives the elements of RuntimeDiagnostics localSpace (ADR-037; slices WS-Y3 and WS-Y4): the counters in their record's order, slice WS-Y4's appended after carvedWords, the Freeze rows that froze the most last."
	^ #('on' 'budgetWords' 'objects' 'words' 'collections' 'collectionNanos' 'longestNanos' 'markedWords' 'walks' 'escapedObjects' 'escapedWords' 'largestWalk' 'crossings' 'freezeBound' 'freezeFootprint' 'freezeAttempt' 'freezePrimitive' 'freezeNative' 'freezeOverflow' 'freezeReflection' 'frozenWords' 'chunksCarved' 'chunkWordsCarved' 'chunksReused' 'domains' 'domainsEnded' 'stops' 'stopChunkWords' 'spaceFull' 'foreign' 'violations' 'carvedWords' 'stopWords' 'slowCollections' 'framesRead' 'liveBoundWords' 'footprintBoundWords' 'sizeCutWords' 'frozenPendingWords' 'poolWords' 'globalAttempt' 'globalExecution' 'globalTag' 'globalDetached' 'globalBlocked' 'globalFormat' 'globalClass' 'globalSize' 'globalFull' 'topRows')
]

{ #category : #constants }
ToolSession class >> localGlobalReasons [
	"The reasons the local route leaves an allocation global, each with its element's name in RuntimeDiagnostics localSpace (ADR-037 B.1, E.2; slice WS-Y4): an attempt's, the execution's (a Level 0 shell, a chain, a structured invocation), another tag, no domain attached, a Freeze or handover row running, a weak format, a class kept global, past the size cut, space 3 full."
	^ #(#('attempt' 'globalAttempt') #('execution' 'globalExecution') #('tag' 'globalTag') #('detached' 'globalDetached') #('blocked' 'globalBlocked') #('format' 'globalFormat') #('class' 'globalClass') #('size' 'globalSize') #('full' 'globalFull'))
]

{ #category : #constants }
ToolSession class >> copyThreadsMaximum [
	"The most copy threads system.set accepts, manytalk --gc-threads' bound (ADR-032 B)."
	^ 4096
]

{ #category : #constants }
ToolSession class >> compactionSettings [
	"The words system.set accepts for the compaction setting, manytalk --gc-compact's (ADR-034 B.1)."
	^ #('auto' 'always' 'never')
]

{ #category : #constants }
ToolSession class >> transcriptQueueCapacity [
	"How many pieces of transcript output this session's queue holds before the Transcript service drops further pieces for it; a session drains its queue at every poll, so only an evaluation in progress lets it fill."
	^ 256
]

{ #category : #initialization }
ToolSession >> setConnection: aWebSocketConnection [
	connection := aWebSocketConnection.
	subscribed := false.
	changesSubscribed := false.
	streamSubscribed := false.
	regions := OrderedCollection new.
	actors := OrderedCollection new
]

{ #category : #accessing }
ToolSession >> connection [
	^ connection
]

{ #category : #accessing }
ToolSession >> isSubscribed [
	"Whether transcript.output events are on."
	^ subscribed
]

{ #category : #accessing }
ToolSession >> listener [
	"The reference of the listener actor that serves this connection (server.stop), or nil."
	^ listener
]

{ #category : #running }
ToolSession >> listener: anActorReferenceOrNil [
	"The listener actor's reference, set by the connection task (ConnectionTask >> serve)."
	listener := anActorReferenceOrNil
]

{ #category : #accessing }
ToolSession >> sourcesWriter [
	"The SourcesWriter that rewrites the Tonel files after this session's edits — the actor's reference under manytalk serve --sources-dir (ADR-021 D.6), a writer object in the tests — or nil."
	^ sourcesWriter
]

{ #category : #running }
ToolSession >> sourcesWriter: aWriterOrNil [
	"The sources writer, set by the connection task (ConnectionTask >> serve): an ActorReference, a SourcesWriter (tests) or nil."
	sourcesWriter := aWriterOrNil
]

{ #category : #'mcp workspaces' }
ToolSession >> role [
	"#tab for a browser tab's session — the default —, #mcp for an MCP workspace's (ADR-035 C.4; slice WS-MC1a): what session.attached answers, and what the session's front process is named after (processNameFor:role:name:)."
	^ role ifNil: [ #tab ]
]

{ #category : #'mcp workspaces' }
ToolSession >> workspaceName [
	"The name an MCP workspace's session was opened with, or nil."
	^ workspaceName
]

{ #category : #'mcp workspaces' }
ToolSession >> beWorkspace: aHandle named: aName [
	"Make me the session of the MCP workspace aHandle named aName (ADR-035 C.4; slice WS-MC1a): my role #mcp, my origin the handle — the workspace handle my changes, my evaluations and their journal entries carry (origin)."
	role := #mcp.
	workspaceName := aName.
	origin := aHandle
]

{ #category : #'mcp workspaces' }
ToolSession >> origin [
	"The handle of the MCP workspace I work for, or nil (a browser tab's session; ADR-035 C.4, J.3): set by beWorkspace:named:, or — for a durable session's evaluator, which shares the control cell — the control cell's fourth cell, which the MCP endpoint writes when it opens the workspace. What ChangeJournal origin is bound to while I evaluate, and what my code changes are applied for."
	origin isNil ifFalse: [ ^ origin ].
	(control notNil and: [ control size >= 4 ]) ifTrue: [
		"Since slice WS-MV6 (the audit's group 11) read once and kept, a String told by its class:
		the endpoint writes the cell before the evaluator exists, and the cell is shared with the
		turns that run evaluations, so that a later write by one of them names no other workspace."
		(SystemChange isPlainText: (control at: 4)) ifTrue: [ ^ origin := SystemChange freshText: (control at: 4) ].
		^ nil ].
	^ nil
]

{ #category : #'mcp workspaces' }
ToolSession >> origin: aHandleOrNil [
	"The workspace handle my code changes are made for (the MCP endpoint's own session sets it for each call that names a workspace; ADR-035 C.4), or nil."
	origin := aHandleOrNil
]

{ #category : #accessing }
ToolSession >> transcriptQueue [
	"The consumer side of this session's transcript queue, or nil before the first transcript.subscribe."
	^ queue
]

{ #category : #running }
ToolSession >> run [
	"Serve the connection until it ends (the body of the connection's Task, ADR-011 H.5): deliver the transcript text the server queued, then handle one message if one is waiting within the poll slice, and repeat; whatever ends the loop, the subscription is withdrawn. A durable session (serveAs:token:queue:control:; slice WS-E9.0) first tells its connection that it is attached, then serves slice by slice (serveSlice) until it retires — across the ends of its connections, the reattaches and the takeovers —, and on its end closes its evaluator too."
	requests isNil ifTrue: [ ^ [ [ self pump and: [ self stepIfInput ] ] whileTrue ] ensure: [ self finish ] ].
	[ self announce: false.
	  [ self serveSlice ] whileTrue ] ensure: [ self finish ]
]

{ #category : #running }
ToolSession >> stepIfInput [
	"Handle one message when one is waiting within pollTimeoutMillis (the poll parks the task); true to go on. Since slice WS-K89 a durable session over a connection that signals its input (McpChannel) does not poll: with no message waiting it waits for an event or its next deadline (awaitEvent) and goes on."
	self waitsForEvents ifFalse: [
		^ (connection hasInput: self class pollTimeoutMillis)
			ifTrue: [ self step ]
			ifFalse: [ true ] ].
	connection hasInput ifTrue: [ ^ self step ].
	self awaitEvent.
	^ true
]

{ #category : #running }
ToolSession >> pump [
	"Push every piece of transcript text the Transcript service queued since the last pump as a transcript.output event and every SystemChange the notifier queued as a code.changed event (ADR-021 C.7), dropping what arrived while unsubscribed; false once the connection is gone. Since slice WS-MV5 a tab's pump has the sources writer poll the files every two seconds (pollDiskIfDue)."
	self pollDiskIfDue.
	queue isNil ifFalse: [
		[ queue isEmpty or: [ connection isNil ] ] whileFalse: [ | text |
			text := queue next.
			(subscribed and: [ (self transcriptOutput: text) not ]) ifTrue: [ ^ false ] ] ].
	changeQueue isNil ifFalse: [
		[ changeQueue isEmpty or: [ connection isNil ] ] whileFalse: [ | change |
			change := changeQueue next.
			(changesSubscribed and: [ (self changeOutput: change) not ]) ifTrue: [ ^ false ] ] ].
	stream isNil ifFalse: [
		self flushStreamIfDue.
		[ stream isEmpty or: [ connection isNil ] ] whileFalse: [ | item |
			item := stream next.
			(streamSubscribed and: [ (self streamOutput: item) not ]) ifTrue: [ ^ false ] ] ].
	views isNil ifFalse: [
		views do: [ :view |
			[ view queue isEmpty or: [ connection isNil ] ] whileFalse: [
				(self viewOutput: view queue next of: view) ifFalse: [ ^ false ] ] ] ].
	activityQueue isNil ifFalse: [
		[ activityQueue isEmpty or: [ connection isNil ] ] whileFalse: [
			(self activityOutput: activityQueue next) ifFalse: [ ^ false ] ] ].
	approvalQueue isNil ifFalse: [
		[ approvalQueue isEmpty or: [ connection isNil ] ] whileFalse: [
			(self approvalOutput: approvalQueue next) ifFalse: [ ^ false ] ] ].
	(self pushLowSpaceIfChanged) ifFalse: [ ^ false ].
	^ true
]

{ #category : #'low space' }
ToolSession >> lowSpaceChanges [
	"The heap's count of low-space level changes (RuntimeDiagnostics lowSpaceChanges; ADR-032 E.11.10; slice WS-LS4), read without allocating; a test's stub (stubLowSpace:) answers its own."
	lowSpaceStub isNil ifFalse: [ ^ lowSpaceStub at: 'changes' ].
	^ RuntimeDiagnostics lowSpaceChanges
]

{ #category : #'low space' }
ToolSession >> lowSpaceReading [
	"The heap's low-space level as system.lowSpace carries it (ADR-032 E.11.10; slice WS-LS4): { state, episodes, criticals, liveWords, boundWords, lowestRoomWords } — normal, low or critical, and RuntimeDiagnostics lowSpace's counts; a test's stub answers its own."
	| low |
	lowSpaceStub isNil ifFalse: [ ^ lowSpaceStub at: 'reading' ].
	low := RuntimeDiagnostics lowSpace.
	^ Dictionary new
		at: 'state' put: (low at: 1) asString;
		at: 'episodes' put: (low at: 3);
		at: 'criticals' put: (low at: 4);
		at: 'liveWords' put: (low at: 5);
		at: 'boundWords' put: (low at: 6);
		at: 'lowestRoomWords' put: (low at: 8);
		yourself
]

{ #category : #'low space' }
ToolSession >> lowSpaceAtAttach [
	"session.attached's lowSpace (slice WS-LS4): the present low-space reading when the heap is not normal — so that a tab that reattaches learns it —, else nil; the pump pushes changes from here on."
	| reading |
	lowSpacePushed := self lowSpaceChanges.
	reading := self lowSpaceReading.
	^ (reading at: 'state') = 'normal' ifTrue: [ nil ] ifFalse: [ reading ]
]

{ #category : #'low space' }
ToolSession >> stubLowSpace: aDictionaryOrNil [
	"The tests' seam (slice WS-LS4): { changes, reading } in place of the heap's, or nil for the heap's."
	lowSpaceStub := aDictionaryOrNil
]

{ #category : #'low space' }
ToolSession >> pushLowSpaceIfChanged [
	"A browser tab's pump (ADR-032 E.11.10; the administrator's decision D200; slice WS-LS4): when the heap's count of low-space level changes moved since the tab was told last — a load, nothing allocated while it is unchanged —, the push system.lowSpace { state, episodes, criticals, liveWords, boundWords, lowestRoomWords } of the present state. An MCP workspace's session needs none: the endpoint tells its client. Answers false once the connection is gone."
	| changes |
	(role == #mcp or: [ connection isNil ]) ifTrue: [ ^ true ].
	changes := self lowSpaceChanges.
	lowSpacePushed isNil ifTrue: [ lowSpacePushed := changes ].
	changes = lowSpacePushed ifTrue: [ ^ true ].
	lowSpacePushed := changes.
	self pushEvent: 'system.lowSpace' data: self lowSpaceReading.
	^ connection notNil
]

{ #category : #running }
ToolSession >> step [
	"Handle one message; false once the connection is done, after which the session no longer receives transcript output. Binary messages are ignored."
	| message |
	message := connection receiveMessage.
	message isNil ifTrue: [
		requests isNil ifTrue: [ self finish ].
		^ false ].
	message isText ifTrue: [ self handleText: message text ].
	^ true
]

{ #category : #running }
ToolSession >> finish [
	"The connection is done: withdraw the transcript and the change subscriptions. A durable session ends with it (slice WS-E9.0): it closes its evaluator actor — an evaluation it runs is cancelled with it (ADR-017 E.2) —, closes its connection and refuses what the listener handed over meanwhile; safe in the ensure: of run while the task unwinds."
	self unsubscribeTranscript.
	self unsubscribeChanges.
	self unsubscribeStream.
	self unsubscribeActivity.
	self unsubscribeApprovals.
	self releaseRegistrations.
	requests isNil ifTrue: [ ^ self ].
	retired := true.
	evaluator isNil ifFalse: [
		[ evaluator close ] on: Error do: [ :error | error return: nil ].
		evaluator := nil ].
	"After the close, which cancels the turn: in a cleanup an error would wait on, now or later, and nobody is left to choose (D243)."
	wait isNil ifFalse: [ wait endAll ].
	connection isNil ifFalse: [
		[ connection close ] on: Error do: [ :error | error return: nil ].
		connection := nil ].
	self refuseRequests
]

{ #category : #running }
ToolSession >> close [
	"End the session from the server side: withdraw the subscription and close the connection (a durable session's finish closes it, and its evaluator)."
	self finish.
	connection isNil ifFalse: [ connection close ]
]

{ #category : #'durable sessions' }
ToolSession >> serveAs: aNumber token: aSessionToken queue: aSharedQueue control: aControlReferenceOrNil [
	"Make me a durable session (the owner's decision D42, slice WS-E9.0): number aNumber, id aSessionToken, the listener's requests taken from aSharedQueue (its consumer side) and the control cell aControlReferenceOrNil, whose third cell my evaluator writes; then spawn my evaluator actor. ConnectionTask >> serveDurable: calls me before run; a test calls me over a connection of its own."
	number := aNumber.
	sessionToken := aSessionToken.
	requests := aSharedQueue.
	control := aControlReferenceOrNil.
	generation := 1.
	answers := OrderedCollection new.
	retired := false.
	graceMillis isNil ifTrue: [ graceMillis := self class detachedGraceMillis ].
	connections isNil ifTrue: [ connections := self ].
	evaluator := Actor spawn: ToolEvaluator with: (ActorSpec build: [ :spec |
		spec
			name: (self class evaluatorNameFor: aNumber);
			arguments: aControlReferenceOrNil ]).
	evaluatorReference := evaluator reference.
	"Slice WS-E9.2: the evaluator hands me the references of the actors its evaluations answer
	(lifecycle.actors), its first message after its init turn."
	actorQueue := SharedQueue new: self class keptActorsLimit producers: #one consumers: #one.
	"Slice WS-K89: a session over a connection that signals its input (an MCP workspace's McpChannel) waits for events, not polling: what it takes is watched before a producer holds it, or looked at after."
	(connection notNil and: [ connection respondsTo: #signalsInput ]) ifTrue: [
		eventWaits := Array new: 3 withAll: 0.
		missedWakes := 0.
		watchedQueues := OrderedCollection new.
		connection watchInput.
		self watched: requests.
		self watched: actorQueue ].
	evaluatorReference send: #shareActorsThrough: with: actorQueue reference
]

{ #category : #'durable sessions' }
ToolSession >> isDurable [
	"Whether I am a durable session (serveAs:token:queue:control:)."
	^ requests notNil
]

{ #category : #'durable sessions' }
ToolSession >> number [
	"My session number, or nil."
	^ number
]

{ #category : #'durable sessions' }
ToolSession >> evaluatorName [
	"The name of my evaluator actor, or nil."
	^ number isNil ifTrue: [ nil ] ifFalse: [ self class evaluatorNameFor: number ]
]

{ #category : #'durable sessions' }
ToolSession >> evaluatorReference [
	"My evaluator actor's reference, or nil."
	^ evaluatorReference
]

{ #category : #'durable sessions' }
ToolSession >> requestQueue [
	"The consumer side of the queue the listener hands me SessionRequests through, or nil."
	^ requests
]

{ #category : #'durable sessions' }
ToolSession >> graceMillis [
	"How long I wait for a reattach once detached, or nil before serveAs:token:queue:control:."
	^ graceMillis
]

{ #category : #'durable sessions' }
ToolSession >> graceMillis: milliseconds [
	"How long I wait for a reattach once detached (detachedGraceMillis by default); the tests shorten it."
	graceMillis := milliseconds
]

{ #category : #'durable sessions' }
ToolSession >> cancelGraceMillis [
	"How long a cancelled turn of my evaluator has to end before I answer its request myself."
	^ cancelGrace ifNil: [ self class cancelGraceMillis ]
]

{ #category : #'durable sessions' }
ToolSession >> cancelGraceMillis: milliseconds [
	"How long a cancelled turn of my evaluator has to end before I answer its request myself (cancelGraceMillis by default), on the monotonic clock; the tests set their own."
	cancelGrace := milliseconds
]

{ #category : #'durable sessions' }
ToolSession >> connections: aFactory [
	"What builds the connection of a handle the listener hands me (connectionFor:): myself by default — a WebSocketConnection over the socket of the handle —, a test's stand-in in the tests."
	connections := aFactory
]

{ #category : #'durable sessions' }
ToolSession >> connectionFor: aHandle [
	"The WebSocket over the socket aHandle names, whose upgrade the connection task that accepted it completed."
	^ WebSocketConnection on: (NetSocket onHandle: aHandle)
]

{ #category : #'durable sessions' }
ToolSession >> isAttached [
	"Whether a connection is attached: false while detached and once retired."
	^ connection notNil
]

{ #category : #'durable sessions' }
ToolSession >> isRetired [
	"Whether the session has ended: its grace period passed, or it finished."
	^ retired == true
]

{ #category : #'durable sessions' }
ToolSession >> isEvaluating [
	"Whether an evaluation I forwarded to my evaluator has not been answered yet."
	^ answers notNil and: [ answers anySatisfy: [ :each | each isEvaluation ] ]
]

{ #category : #'durable sessions' }
ToolSession >> isRunningTests [
	"Whether a test run I forwarded to my evaluator has not been answered yet (slice WS-MC2): like an evaluation, it keeps a detached session from retiring."
	^ answers notNil and: [ answers anySatisfy: [ :each | each isTestRun and: [ each isAnswered not ] ] ]
]

{ #category : #'durable sessions' }
ToolSession >> evaluationPid [
	"The pid of the process running my evaluation, as my evaluator recorded it in the control cell's third cell, or nil."
	(control notNil and: [ control size >= 3 ]) ifFalse: [ ^ nil ].
	^ control at: 3
]

{ #category : #'durable sessions' }
ToolSession >> pendingAnswers [
	"How many forwarded requests wait for their answer."
	^ answers isNil ifTrue: [ 0 ] ifFalse: [ answers size ]
]

{ #category : #'durable sessions' }
ToolSession >> serveSlice [
	"One round of a durable session: attached, push the queued transcript text and code changes, deliver the evaluator's answers that are ready, take the listener's requests and handle one message when one is waiting within the poll slice (a park); detached, deliver and take, retire once the grace period has passed with no evaluation running, and otherwise wait one poll slice. Answers false once the session has retired."
	retired == true ifTrue: [ ^ false ].
	"Slice WS-K89: the event count read before anything is looked at (awaitEvent)."
	self waitsForEvents ifTrue: [ epoch := Processor eventCount ].
	connection isNil
		ifTrue: [ self serveDetached ]
		ifFalse: [ self serveAttached ].
	self judgeBackstop.
	^ retired ~~ true
]

{ #category : #'durable sessions' }
ToolSession >> serveAttached [
	"An attached slice (serveSlice). Since slice WS-K89 a slice that delivered an answer of my evaluator does not wait for an event when no message is waiting: the next slice looks at everything first, as the MCP endpoint's round that did something (McpEndpoint >> serveFrom:)."
	| count told |
	self pump ifFalse: [ ^ self detach ].
	count := answers size.
	told := self deliverAnswers.
	self takeSharedActors.
	self takeRequests.
	connection isNil ifTrue: [ ^ self ].
	((told or: [ answers size ~= count ]) and: [ self waitsForEvents and: [ connection hasInput not ] ]) ifTrue: [ ^ self ].
	self stepIfInput ifFalse: [ self detach ]
]

{ #category : #'durable sessions' }
ToolSession >> serveDetached [
	"A detached slice (serveSlice)."
	self deliverAnswers.
	self takeSharedActors.
	self takeRequests.
	connection isNil ifFalse: [ ^ self ].
	"Nobody came back to choose (D243): the evaluation gives up, and the grace period starts again at its end."
	(self isWaitingForChoice and: [ self graceHasPassed ]) ifTrue: [ self endWaitsOf: answers first ].
	(self isEvaluating not and: [ self isRunningTests not and: [ self graceHasPassed ] ]) ifTrue: [ ^ self retire ].
	"Slice WS-K89: a session that waits for events waits for its evaluator's answer, the listener's request or the grace's end."
	self waitsForEvents ifTrue: [ ^ self awaitEvent ].
	SystemClock sleepMillis: self class pollTimeoutMillis
]

{ #category : #'waiting for events' }
ToolSession >> waitsForEvents [
	"Whether I wait for events rather than poll (slice WS-K89): a durable session made over a connection that signals its input — an MCP workspace's McpChannel (signalsInput; serveAs:token:queue:control: decides) —, whose every other input I watch (watched:). A browser tab's session polls its socket as before."
	^ eventWaits notNil
]

{ #category : #'waiting for events' }
ToolSession >> watched: aSharedQueue [
	"aSharedQueue, its puts watched by my process when I wait for events (slice WS-K89): made by me and watched before I hand its reference to its producer, and kept with every other queue I watch (watchedQueues), which the backstop's look takes from the same list (probe), so that the two never drift apart."
	self waitsForEvents ifTrue: [
		aSharedQueue watchPuts.
		watchedQueues add: aSharedQueue ].
	^ aSharedQueue
]

{ #category : #'waiting for events' }
ToolSession >> watchedQueues [
	"The queues I watch (watched:): the listener's requests, the shared actors, and every queue my pump takes — the transcript's, the code changes', the stream's, each view's, the activity's, the approvals' —, or nil when I poll."
	^ watchedQueues
]

{ #category : #'waiting for events' }
ToolSession >> awaitEvent [
	"Wait until an event or my next deadline (slice WS-K89; the MCP endpoint's awaitEventAfter:over: for a workspace's session): epoch is my event count from the start of the slice, and every input I take signals me — the channel's requests, the listener's requests, the actors my evaluator shares, my evaluator's answers (their futures watched), every queue pump takes. The wait lasts backstopMillis at most; a backstop wake that finds work (probe) is judged after the next slice (judgeBackstop). Allocates nothing while it waits."
	| due |
	due := self nextDeadline.
	[ | now |
	now := SystemClock monotonicMillis.
	(due notNil and: [ now >= due ])
		ifTrue: [ false ]
		ifFalse: [
			(Processor awaitEventAfter: epoch forMillis: (due isNil ifTrue: [ self class backstopMillis ] ifFalse: [ (due - now) min: self class backstopMillis ]))
				ifTrue: [
					eventWaits at: 1 put: (eventWaits at: 1) + 1.
					false ]
				ifFalse: [
					"A wait the deadline bounded ended at it (McpEndpoint >> awaitEventAfter:over:)."
					(due notNil and: [ due - now <= self class backstopMillis ])
						ifTrue: [
							eventWaits at: 2 put: (eventWaits at: 2) + 1.
							false ]
						ifFalse: [
							eventWaits at: 3 put: (eventWaits at: 3) + 1.
							self probe
								ifTrue: [
									suspect := epoch.
									false ]
								ifFalse: [ backstopEnds ~~ true ] ] ] ] ] whileTrue
]

{ #category : #'waiting for events' }
ToolSession >> nextDeadline [
	"The earliest moment on the monotonic clock at which I have something to do without an event, or nil (slice WS-K89): the end of the grace period while detached and nothing I forwarded runs — an evaluation's or a test run's end is an event (forward:), after which the grace counts again —, the stream's next flush while it is subscribed, the end of the grace a cancelled turn has (giveUp:)."
	| var due |
	due := nil.
	(connection isNil and: [ detachedAt notNil and: [ self isWaitingForChoice or: [ self isEvaluating not and: [ self isRunningTests not ] ] ] ])
		ifTrue: [ due := detachedAt + graceMillis ].
	streamSubscribed == true ifTrue: [ | flush |
		flush := streamFlushed isNil ifTrue: [ SystemClock monotonicMillis ] ifFalse: [ streamFlushed + self class streamFlushMillis ].
		due := due isNil ifTrue: [ flush ] ifFalse: [ due min: flush ] ].
	(answers notEmpty and: [ answers first cancelledMillis notNil ]) ifTrue: [ | end |
		end := answers first cancelledMillis + self cancelGraceMillis.
		due := due isNil ifTrue: [ end ] ifFalse: [ due min: end ] ].
	^ due
]

{ #category : #'waiting for events' }
ToolSession >> probe [
	"Whether an input a signal announces has work for me (slice WS-K89), looked at without allocating: the channel's input, every queue I watch (watchedQueues: the listener's requests, the shared actors, every queue my pump takes, each view's included), an answer of my evaluator."
	(connection notNil and: [ connection hasInput ]) ifTrue: [ ^ true ].
	1 to: watchedQueues size do: [ :index | (watchedQueues at: index) looksEmpty ifFalse: [ ^ true ] ].
	(lingering notNil and: [ lingering isAnswered ]) ifTrue: [ ^ true ].
	^ answers notEmpty and: [ answers first isAnswered ]
]

{ #category : #'waiting for events' }
ToolSession >> judgeBackstop [
	"After the slice that followed a backstop's find (awaitEvent): when my event count is still what it was before that wait, no signal came for the work found — a missed wake, counted and named on the Transcript (missedWakes)."
	suspect isNil ifTrue: [ ^ self ].
	Processor eventCount = suspect ifTrue: [
		missedWakes := missedWakes + 1.
		Transcript show: 'mcp workspace session: a backstop wake found work no signal announced (', missedWakes printString, ' so far)', String cr ].
	suspect := nil
]

{ #category : #'waiting for events' }
ToolSession >> eventWaits [
	"How my waits for events ended (slice WS-K89): { by an event. at a deadline. at the backstop }, or nil when I poll."
	^ eventWaits isNil ifTrue: [ nil ] ifFalse: [ eventWaits copy ]
]

{ #category : #'waiting for events' }
ToolSession >> backstopEnds: aBoolean [
	"Whether a backstop wake that finds nothing ends the wait (a test's: on the reference executor's virtual clock a wait nothing signals would otherwise go on at once, while nothing else runs) rather than waiting again, as serving does (McpEndpoint >> backstopEnds:)."
	backstopEnds := aBoolean
]

{ #category : #'waiting for events' }
ToolSession >> missedWakes [
	"How many backstop wakes found work no signal announced (judgeBackstop), or nil when I poll."
	^ missedWakes
]

{ #category : #'durable sessions' }
ToolSession >> graceHasPassed [
	"Whether graceMillis have passed since the connection ended or, later, since an evaluation that ran meanwhile ended."
	^ detachedAt notNil and: [ SystemClock monotonicMillis - detachedAt >= graceMillis ]
]

{ #category : #'durable sessions' }
ToolSession >> detach [
	"The connection ended — its peer closed it, a write failed, or a newer connection took the session over: the session lives on without one, its subscriptions kept but for the approvals', which a page asks for anew as it connects: nobody reads them here now (HttpServer >> showsApprovals). The grace period starts."
	connection isNil ifTrue: [ ^ self ].
	[ connection close ] on: Error do: [ :error | error return: nil ].
	connection := nil.
	self unsubscribeApprovals.
	detachedAt := SystemClock monotonicMillis
]

{ #category : #'durable sessions' }
ToolSession >> announce: resumed [
	"The first push on a connection I adopt: session.attached { session, number, resumed, evaluating, evaluator, graceMillis, role, readOnly } — readOnly since slice WS-MV5, the process that writes the project when this one serves it read-only (ADR-035 K6 (b)), else null — role tab, or mcp for an MCP workspace's session (slice WS-MC1a) —, my id, which the page keeps in the tab's sessionStorage and never shows; resumed false for a new session, true for a reattach or a takeover; whether an evaluation runs, which the page's workspace then shows busy until eval.completed; and while one waits at its error (D243) waiting and the evaluation's purpose, as eval.waiting has them."
	| data |
	data := Dictionary new
		at: 'session' put: sessionToken text;
		at: 'number' put: number;
		at: 'resumed' put: resumed;
		at: 'evaluating' put: self isEvaluating;
		at: 'evaluator' put: self evaluatorName;
		at: 'graceMillis' put: graceMillis;
		at: 'role' put: self role asString;
		at: 'readOnly' put: (floorWord := self readOnlyWord);
		at: 'lowSpace' put: self lowSpaceAtAttach;
		yourself.
	self isWaitingForChoice ifTrue: [ data at: 'waiting' put: answers first waitingNow; at: 'purpose' put: answers first purpose ].
	self pushEvent: 'session.attached' data: data
]

{ #category : #'durable sessions' }
ToolSession >> takeRequests [
	"Take what the listener handed over since the last slice (SessionRequest): a newer connection presenting my id, a cancel of my evaluation."
	[ requests isEmpty ] whileFalse: [ self take: requests next ]
]

{ #category : #'durable sessions' }
ToolSession >> take: aSessionRequest [
	"One SessionRequest of the listener."
	aSessionRequest isAttach ifTrue: [
		"Slice WS-MV3b: the socket claimed first with the key its connection task handed it over with; a test's factory builds its own connection."
		connections == self ifTrue: [ NetSocket claim: aSessionRequest argument key: aSessionRequest key ].
		^ self attachHandle: aSessionRequest argument ].
	aSessionRequest isCancelEvaluation ifFalse: [ ^ self ].
	aSessionRequest through isNil ifTrue: [ ^ self cancelEvaluationIn: aSessionRequest argument ].
	^ self cancelRequestsFrom: aSessionRequest from through: aSessionRequest through in: aSessionRequest argument
]

{ #category : #'durable sessions' }
ToolSession >> attachHandle: aHandle [
	"Adopt the connection of aHandle: a detached session reattaches (a reload), an attached one is taken over (a second tab presenting my id: the older connection gets session.takenOver and is closed). The new connection gets session.attached first and then, when an evaluation ended while no connection of its started it was attached, eval.completed."
	| next |
	retired == true ifTrue: [ ^ self refuseHandle: aHandle ].
	next := connections connectionFor: aHandle.
	connection isNil ifFalse: [ self handOver ].
	connection := next.
	generation := generation + 1.
	detachedAt := nil.
	self announce: true.
	completion isNil ifFalse: [
		self pushEvent: 'eval.completed' data: completion.
		completion := nil ]
]

{ #category : #'durable sessions' }
ToolSession >> handOver [
	"A newer connection takes the session over: the attached one gets the final push session.takenOver { number }, after which its page does not reconnect by itself, and is closed."
	self pushEvent: 'session.takenOver' data: (Dictionary new at: 'number' put: number; yourself).
	self detach
]

{ #category : #'durable sessions' }
ToolSession >> refuseHandle: aHandle [
	"A connection handed over once the session has retired: closed, so that its page reconnects and, its id unknown now, starts a new session."
	[ (connections connectionFor: aHandle) close ] on: Error do: [ :error | error return: nil ]
]

{ #category : #'durable sessions' }
ToolSession >> refuseRequests [
	"Close every connection handed over that the session will not serve any more."
	requests isNil ifTrue: [ ^ self ].
	[ requests isEmpty ] whileFalse: [ | request |
		request := requests next.
		request isAttach ifTrue: [ self refuseHandle: request argument ] ]
]

{ #category : #'durable sessions' }
ToolSession >> retire [
	"The grace period has passed with no connection and no evaluation: ask the listener to forget my id (HttpServer >> retireSession:), refuse what was handed over meanwhile, and end — run's ensure: closes my evaluator."
	retired := true.
	listener isNil ifFalse: [
		[ (listener request: #retireSession: with: self recordedPid) value ]
			on: Error
			do: [ :error | error return: nil ] ].
	self refuseRequests
]

{ #category : #'durable sessions' }
ToolSession >> recordedPid [
	"My pid as the connection task recorded it in the control cell's second cell, or as the diagnostics name it."
	(control notNil and: [ control size >= 2 and: [ (control at: 2) notNil ] ]) ifTrue: [ ^ control at: 2 ].
	^ self ownPid
]

{ #category : #'durable sessions' }
ToolSession >> forward: aRequestText op: op args: args id: id [
	"Hand a request that reads the session's objects to my evaluator actor (evaluatorOperations): the request's text as it arrived, one actor request, answered in the evaluator's turns in the order of the requests; deliverAnswers sends the answer once it is ready. The request's Task is mine (ADR-011 C.5): its cancel is how my evaluation is cancelled. Refused evaluatorBusy while a cancelled turn I gave up still runs (giveUp:): the evaluator would take the request only after it; and evaluationCancelled when the cancel of its call came before it (cancelRequestsFrom:through:in:)."
	| task given purpose |
	self isLingering ifTrue: [ ^ self sendText: (self refusalText: id) ].
	self isWaitingForChoice ifTrue: [ ^ self sendText: (self waitingRefusalText: id) ].
	(cancelledThrough notNil and: [ id isInteger and: [ id <= cancelledThrough ] ])
		ifTrue: [ ^ self replyError: id tag: 'evaluationCancelled' text: 'the request was cancelled before it ran' ].
	task := [ evaluatorReference request: #answer: with: aRequestText ]
		on: Error
		do: [ :error | ^ self replyError: id tag: 'unavailable' text: 'the session''s evaluator takes no request: ', (self failureText: error) ].
	given := args at: 'purpose' ifAbsent: [ nil ].
	purpose := (given isKindOf: String) ifTrue: [ given ] ifFalse: [ nil ].
	answers add: (EvaluatorRequest task: task id: id operation: op generation: generation purpose: purpose).
	"Slice WS-K89: the turn's end signals a session that waits for events. The answer, true when the turn has ended already, is not needed: the slice's next look (deliverAnswers, probe) sees an answer that came before the registration."
	self waitsForEvents ifTrue: [ answers last observation watchSettlement ].
	(op = 'eval.evaluate' or: [ op = 'test.run' ]) ifTrue: [ self noteActivity: #evaluationStarted ]
]

{ #category : #'waiting evaluations' }
ToolSession >> forwardWaiting: args id: id [
	"eval.evaluate with waitAtError (D243; ADR-035): forwarded with waitKey, my number for the evaluation, under which it posts what it tells me. The first one makes my EvaluationWait and hands my evaluator its reference, so that a session nobody asks for it is as it was."
	| forwarded count |
	wait isNil ifTrue: [ | fresh |
		fresh := EvaluationWait new.
		self watched: fresh posts.
		[ evaluatorReference send: #waitThrough: with: fresh reference ]
			on: Error
			do: [ :error | ^ self replyError: id tag: 'unavailable' text: 'the session''s evaluator takes no request: ', (self failureText: error) ].
		lastWaitKey := 0.
		wait := fresh ].
	lastWaitKey := lastWaitKey + 1.
	forwarded := Dictionary new.
	args keysAndValuesDo: [ :key :value | forwarded at: key put: value ].
	forwarded at: 'waitKey' put: lastWaitKey.
	count := answers size.
	self
		forward: (Json render: (Dictionary new at: 'id' put: id; at: 'op' put: 'eval.evaluate'; at: 'args' put: forwarded; yourself))
		op: 'eval.evaluate'
		args: forwarded
		id: id.
	answers size > count ifTrue: [ answers last waitKey: lastWaitKey ]
]

{ #category : #'waiting evaluations' }
ToolSession >> evaluationWait [
	"The EvaluationWait I share with my evaluator, or nil before the first evaluation with waitAtError."
	^ wait
]

{ #category : #'waiting evaluations' }
ToolSession >> isWaitingForChoice [
	"Whether the evaluation that runs waits at its error and nobody has chosen yet: my evaluator takes no other request meanwhile. One whose time is up waits no more, though its end, perhaps behind a long cleanup, may not have come yet: what is asked then runs after it, and can be cancelled."
	^ answers notNil and: [ answers notEmpty and: [ answers first isWaiting and: [ wait openNumber = answers first waitingNumber ] ] ]
]

{ #category : #'waiting evaluations' }
ToolSession >> takeWaitPosts [
	"Take what waiting evaluations posted (EvaluationQuestion), in their order; answers whether there was anything. Looks without allocating."
	(wait isNil or: [ wait posts looksEmpty ]) ifTrue: [ ^ false ].
	[ wait posts looksEmpty ] whileFalse: [ self takeWaitPost: wait posts next ].
	^ true
]

{ #category : #'waiting evaluations' }
ToolSession >> takeWaitPost: aText [
	"One post of an evaluation about its wait: { evaluation, number, waiting } when it has begun, { evaluation, number, refused } when a choice is not taken. Told while I hold the wait (tellOf:refused:); one that is over, by the time, a cancel or the end of the evaluation, is told to nobody, and the evaluation's end answers the open call. A post is read only when it is a String, told by its class, of this form, since a program could reach the queue."
	| post number waiting refused request |
	(SystemChange isPlainText: aText) ifFalse: [ ^ self ].
	post := [ Json parse: aText ] on: Error do: [ :error | error return: nil ].
	(post isKindOf: Dictionary) ifFalse: [ ^ self ].
	number := post at: 'number' ifAbsent: [ nil ].
	waiting := post at: 'waiting' ifAbsent: [ nil ].
	refused := post at: 'refused' ifAbsent: [ nil ].
	((refused isKindOf: String) or: [ (waiting isKindOf: Dictionary) and: [ #('number' 'deadline') allSatisfy: [ :key | (waiting at: key ifAbsent: [ nil ]) isInteger ] ] ]) ifFalse: [ ^ self ].
	request := answers detect: [ :each | each waitKey notNil and: [ each waitKey = (post at: 'evaluation' ifAbsent: [ nil ]) ] ] ifNone: [ ^ self ].
	"The hold is taken inside, so that a cancel at any moment releases it."
	[ (wait hold: number) ifFalse: [ ^ self ].
	(refused isKindOf: String) ifFalse: [ request waiting: waiting ].
	self tellOf: request refused: ((refused isKindOf: String) ifTrue: [ refused ] ifFalse: [ nil ]) ]
		ensure: [ wait release ]
]

{ #category : #'waiting evaluations' }
ToolSession >> tellOf: anEvaluatorRequest refused: aTextOrNil [
	"The evaluation stands at its error, and I hold its wait. What was sent before it has run, since my evaluator takes one request after the other, and is answered first. Then its open call: that it waits, or badRequest with why its choice is refused; without an open call, or when the call's connection is gone, the attached page gets eval.waiting. What is queued behind has not begun and is refused rather than kept until somebody chooses."
	| behind |
	[ answers first == anEvaluatorRequest ] whileFalse: [ self deliver: answers removeFirst ].
	(anEvaluatorRequest isCallOpen and: [ anEvaluatorRequest generation = generation and: [ connection notNil ] ])
		ifTrue: [
			self sendText: (aTextOrNil isNil
				ifTrue: [ self waitingText: anEvaluatorRequest ]
				ifFalse: [ self errorText: anEvaluatorRequest id tag: 'badRequest' text: aTextOrNil, '. The evaluation still waits' waiting: anEvaluatorRequest ]) ]
		ifFalse: [
			connection isNil ifFalse: [
				self pushEvent: 'eval.waiting' data: (Dictionary new at: 'waiting' put: anEvaluatorRequest waitingNow; at: 'purpose' put: anEvaluatorRequest purpose; yourself) ] ].
	anEvaluatorRequest closeCall.
	answers size > 1 ifFalse: [ ^ self ].
	behind := answers copyFrom: 2 to: answers size.
	answers := OrderedCollection with: anEvaluatorRequest.
	self refuse: behind with: [ :each | self waitingRefusalText: each id ]
]

{ #category : #'waiting evaluations' }
ToolSession >> waitingText: anEvaluatorRequest [
	"The reply { id, result: { waiting } }: the evaluation has not ended, and eval.choose says how it goes on."
	^ Json render: (Dictionary new
		at: 'id' put: anEvaluatorRequest id;
		at: 'result' put: (Dictionary new at: 'waiting' put: anEvaluatorRequest waitingNow; yourself);
		yourself)
]

{ #category : #'waiting evaluations' }
ToolSession >> errorText: id tag: aTag text: aText waiting: anEvaluatorRequest [
	"An error reply as JSON text while anEvaluatorRequest's evaluation waits at its error: with waiting, as the reply that told of the wait has it, so that whoever has lost that one can still choose."
	^ Json render: (Dictionary new
		at: 'id' put: id;
		at: 'error' put: (Dictionary new at: 'tag' put: aTag; at: 'text' put: aText; at: 'waiting' put: anEvaluatorRequest waitingNow; yourself);
		yourself)
]

{ #category : #'waiting evaluations' }
ToolSession >> waitingRefusalText: id [
	"The reply to a request for my evaluator while an evaluation waits at its error: the error evaluationWaiting, which names the choices."
	^ self
		errorText: id
		tag: 'evaluationWaiting'
		text: 'not run: an evaluation of this session waits at its error, under number ', answers first waitingNumber printString, ', until somebody chooses how it goes on (', (self role == #mcp ifTrue: [ 'answer_evaluation' ] ifFalse: [ 'eval.choose' ]), ') or its time is up'
		waiting: answers first
]

{ #category : #'waiting evaluations' }
ToolSession >> refuseChoice: id tag: aTag text: aText [
	"The error reply to an eval.choose that was not put: with waiting while an evaluation waits, under the number that was named or another one."
	self isWaitingForChoice ifFalse: [ ^ self replyError: id tag: aTag text: aText ].
	self sendText: (self errorText: id tag: aTag text: aText waiting: answers first)
]

{ #category : #'waiting evaluations' }
ToolSession >> choose: args id: id [
	"eval.choose { number, choice, restart?, sources?, handles? } (D243, D267; ADR-035): how the evaluation that waits under number goes on. choice is restart, with restart the name of one that waiting listed; value; sendAgain; or giveUp. The arguments of a restart, and the one value, are the literals that sources holds, each of a number or a String, and the objects under the handles that handles holds: at each place one of the two, null standing for the other. The reply is the evaluation's next one: its value, its failure, or the next waiting. badRequest for a choice that does not fit, after which the evaluation waits as before; evaluationNotWaiting when no evaluation of this session waits under number, its time being up, a cancel or another choice having come first."
	| number choice request problem |
	(cancelledThrough notNil and: [ id isInteger and: [ id <= cancelledThrough ] ])
		ifTrue: [ ^ self refuseChoice: id tag: 'evaluationCancelled' text: 'the choice was cancelled before it was put' ].
	number := args at: 'number' ifAbsent: [ nil ].
	choice := args at: 'choice' ifAbsent: [ nil ].
	problem := self problemOfChoice: choice number: number args: args.
	problem isNil ifFalse: [ ^ self refuseChoice: id tag: 'badRequest' text: problem ].
	requests isNil ifFalse: [ self takeWaitPosts ].
	request := self isWaitingForChoice ifTrue: [ answers first ] ifFalse: [ nil ].
	(request notNil and: [
		request waitingNumber = number and: [
			request cancelledMillis isNil and: [
				wait choose: (self textOfChoice: args) in: number answering: id ] ] ])
		ifFalse: [
			^ self
				refuseChoice: id
				tag: 'evaluationNotWaiting'
				text: 'no evaluation of this session waits under number ', number printString, ': its time was up, it was cancelled, or somebody chose already' ].
	request answers: id generation: generation
]

{ #category : #'waiting evaluations' }
ToolSession >> problemOfChoice: aChoice number: aNumber args: args [
	"What is wrong with the form of an eval.choose, or nil. Whether the choice fits the error, the evaluation tells (EvaluationQuestion)."
	| sources handles |
	aNumber isInteger ifFalse: [ ^ 'eval.choose needs number, the Integer that waiting gave' ].
	(#('restart' 'value' 'sendAgain' 'giveUp') includes: aChoice) ifFalse: [ ^ 'choice must be restart, value, sendAgain or giveUp' ].
	(aChoice = 'restart' and: [ (self stringArgument: 'restart' of: args) isNil ]) ifTrue: [ ^ 'the choice restart needs restart, the name of one' ].
	sources := (args at: 'sources' ifAbsent: [ nil ]) ifNil: [ #() ].
	(sources isArray and: [ sources allSatisfy: [ :each | each isNil or: [ each isKindOf: String ] ] ])
		ifFalse: [ ^ 'sources must be an array of strings, each the literal of a number or of a String, or null' ].
	handles := (args at: 'handles' ifAbsent: [ nil ]) ifNil: [ #() ].
	(handles isArray and: [ handles allSatisfy: [ :each | each isNil or: [ each isInteger ] ] ])
		ifFalse: [ ^ 'handles must be an array of inspector handles, or null' ].
	^ nil
]

{ #category : #'waiting evaluations' }
ToolSession >> textOfChoice: args [
	"The choice as the evaluation reads it: the arguments of eval.choose that it knows."
	| choice |
	choice := Dictionary new.
	#('choice' 'restart' 'sources' 'handles') do: [ :key | (args includesKey: key) ifTrue: [ choice at: key put: (args at: key) ] ].
	^ Json render: choice
]

{ #category : #'waiting evaluations' }
ToolSession >> cancel: anEvaluatorRequest [
	"Cancel the request's turn and then end its waits at an error, the one that is open and any later: in a cleanup the turn, whose cancellation is masked there (section 8.3), would wait on. In this order, so that what ends the wait finds the evaluation cancelled."
	anEvaluatorRequest cancel.
	self endWaitsOf: anEvaluatorRequest
]

{ #category : #'waiting evaluations' }
ToolSession >> endWaitsOf: anEvaluatorRequest [
	"Nobody will choose for this evaluation any more: it gives up where it waits, and waits nowhere again."
	anEvaluatorRequest waitKey isNil ifTrue: [ ^ self ].
	wait endThrough: anEvaluatorRequest waitKey.
	anEvaluatorRequest endWait
]

{ #category : #'durable sessions' }
ToolSession >> deliverAnswers [
	"Deliver every answer of my evaluator that is ready, in the order of the requests; since slice WS-LIM also forget a turn I gave up once it ended (isLingering), and give up the running one when it was cancelled and its grace has passed (giveUp:). The end is looked at first, so that a turn that ended in time is answered as it ended. Answers whether an evaluation told of its wait meanwhile (takeWaitPosts)."
	| var told |
	self isLingering.
	told := self takeWaitPosts.
	[ answers notEmpty and: [ answers first isAnswered ] ] whileTrue: [ self deliver: answers removeFirst ].
	(answers notEmpty and: [ answers first cancelledMillis notNil and: [ SystemClock monotonicMillis - answers first cancelledMillis >= self cancelGraceMillis ] ])
		ifTrue: [ self giveUp: answers removeFirst ].
	^ told
]

{ #category : #'durable sessions' }
ToolSession >> giveUp: anEvaluatorRequest [
	"The running turn, cancelled cancelGraceMillis ago, has not ended (slice WS-LIM; ADR-035 E.4): it may be in a cleanup of ensure:, which nothing may cut off (section 8.3), and may go on for ever. I answer its request myself, once — evaluationCancelled with stillRunning, the process that goes on — and keep it as lingering until it ends (isLingering): its answer is then dropped, while what it did is journaled by the turn itself. The requests queued behind it are cancelled before they run and refused, as every later one is meanwhile (forward:op:args:id:); the listener is told of their end, having been told of their start — not by noteEndOf:, which would wait for the outcome of a turn the evaluator has not reached. A session that lingers evaluates nothing, so that a detached one retires; its evaluator, closed then, ends with the turn (ADR-017 E.2)."
	| waiting |
	lingering := anEvaluatorRequest.
	anEvaluatorRequest endWait.
	self deliver: anEvaluatorRequest text: (self
		errorText: anEvaluatorRequest id
		tag: 'evaluationCancelled'
		text: 'the evaluation was asked to stop, ', (self class textOfStillRunning: self lingeringProcesses role: self role)
		stillRunning: self lingeringProcesses).
	waiting := answers asArray.
	answers := OrderedCollection new.
	self refuse: waiting with: [ :each | self refusalText: each id ]
]

{ #category : #'durable sessions' }
ToolSession >> refuse: someRequests with: aBlock [
	"Requests queued behind a turn that keeps my evaluator, taken from answers already: cancelled before they run and answered with aBlock's text; the listener is told of the end of those whose start it was told of."
	someRequests do: [ :each |
		each cancel.
		(each isEvaluation or: [ each isTestRun ]) ifTrue: [ self noteActivity: #evaluationCancelled ].
		self deliver: each text: (aBlock value: each) ]
]

{ #category : #'durable sessions' }
ToolSession >> isLingering [
	"Whether a cancelled turn I gave up still runs (giveUp:); once it ended it is forgotten, my evaluator takes requests again, and the listener is told of the end, as it is told of every evaluation's."
	lingering isNil ifTrue: [ ^ false ].
	lingering isAnswered ifFalse: [ ^ true ].
	self noteEndOf: lingering.
	self takeFailureWhenCancelled.
	lingering := nil.
	^ false
]

{ #category : #'durable sessions' }
ToolSession >> lingeringProcesses [
	"stillRunning's value for the turn I gave up: an Array of one { pid, process }, the pid as my evaluator recorded it (nil once it cleared it), the process named as the Processes view shows it."
	^ { Dictionary new at: 'pid' put: self evaluationPid; at: 'process' put: self evaluatorName; yourself }
]

{ #category : #'durable sessions' }
ToolSession >> refusalText: id [
	"The reply to a request for my evaluator while a turn I gave up still runs: the error evaluatorBusy, with stillRunning."
	^ self
		errorText: id
		tag: 'evaluatorBusy'
		text: 'not run: an earlier evaluation of this session was asked to stop, ', (self class textOfStillRunning: self lingeringProcesses role: self role)
		stillRunning: self lingeringProcesses
]

{ #category : #'durable sessions' }
ToolSession >> deliver: anEvaluatorRequest [
	"Send the answer on the connection that asked; an evaluation answered for an earlier connection, or while none is attached, becomes eval.completed — pushed now, or kept for the next connection (the grace period starting again) —; any other answer of an earlier connection is dropped, its page being gone."
	| text |
	text := self answerTextOf: anEvaluatorRequest.
	self noteEndOf: anEvaluatorRequest.
	self deliver: anEvaluatorRequest text: text
]

{ #category : #'durable sessions' }
ToolSession >> noteEndOf: anEvaluatorRequest [
	"Tell the listener that the turn of an evaluation or a test run has ended."
	(anEvaluatorRequest isEvaluation or: [ anEvaluatorRequest isTestRun ]) ifTrue: [
		self noteActivity: ((self wasCancelled: anEvaluatorRequest task awaitOutcome) ifTrue: [ #evaluationCancelled ] ifFalse: [ #evaluationEnded ]) ]
]

{ #category : #'durable sessions' }
ToolSession >> wasCancelled: anOutcome [
	"Whether the turn that ended with anOutcome had been cancelled: it ended as cancelled, or a cleanup of the cancellation failed, and it ended as that failure (sections 8.3 and 8.9)."
	| description |
	anOutcome isCancelled ifTrue: [ ^ true ].
	anOutcome isFailed ifFalse: [ ^ false ].
	description := anOutcome failureDescription.
	^ (description isKindOf: FailureDescription) and: [ description retainsCancellation ]
]

{ #category : #'durable sessions' }
ToolSession >> deliver: anEvaluatorRequest text: text [
	"Send text, the reply to anEvaluatorRequest, as deliver: says."
	(anEvaluatorRequest isCallOpen and: [ anEvaluatorRequest generation = generation and: [ connection notNil ] ]) ifTrue: [ ^ self sendText: text ].
	anEvaluatorRequest isEvaluation ifFalse: [ ^ self ].
	completion := self completionOf: text purpose: anEvaluatorRequest purpose.
	connection isNil ifTrue: [ ^ detachedAt := SystemClock monotonicMillis ].
	self pushEvent: 'eval.completed' data: completion.
	completion := nil
]

{ #category : #'durable sessions' }
ToolSession >> answerTextOf: anEvaluatorRequest [
	"The reply text of a forwarded request: what the evaluator's turn answered, the error evaluationCancelled for an evaluation cancelled from a Processes view — with the failure of its cleanup, as which the turn then ends (wasCancelled:) —, or unavailable when the turn failed otherwise."
	| outcome var failure |
	outcome := anEvaluatorRequest task awaitOutcome.
	failure := self takeFailureWhenCancelled.
	"Since slice WS-MV6 (the audit's group 5) only a String crosses into this process, told by its
	class: an evaluation that reached its evaluator's reply queue could answer an object of its own
	class, whose methods the JSON reader would have run here, beside the session's id."
	outcome isSucceeded ifTrue: [
		^ (SystemChange isPlainText: outcome result)
			ifTrue: [ SystemChange freshText: outcome result ]
			ifFalse: [ self errorText: anEvaluatorRequest id tag: 'unavailable' text: (SystemChange plainText: outcome result what: 'the session''s evaluator') ] ].
	(self wasCancelled: outcome) ifTrue: [
		(failure isNil and: [ outcome isFailed ]) ifTrue: [ failure := self cut: (self outcomeText: outcome) at: self class testMessageLimit ].
		^ self cancelledText: anEvaluatorRequest id failure: failure ].
	^ self errorText: anEvaluatorRequest id tag: 'unavailable' text: 'the session''s evaluator did not answer: ', (self outcomeText: outcome)
]

{ #category : #'durable sessions' }
ToolSession >> cancelledText: id failure: aStringOrNil [
	"The error evaluationCancelled as JSON text, with failure, the text of an error that came up before a workspace's evaluation had ended (noteFailureWhenCancelled:; slice WS-LIM), when there was one."
	| error text |
	text := 'the evaluation was cancelled (Cancel… in a Processes view): the session and its other objects go on'.
	aStringOrNil isNil ifTrue: [ ^ self errorText: id tag: 'evaluationCancelled' text: text ].
	error := Dictionary new
		at: 'tag' put: 'evaluationCancelled';
		at: 'text' put: text, (self class textOfFailureWhenCancelled: aStringOrNil);
		at: 'failure' put: aStringOrNil;
		yourself.
	^ Json render: (Dictionary new at: 'id' put: id; at: 'error' put: error; yourself)
]

{ #category : #'durable sessions' }
ToolSession >> takeFailureWhenCancelled [
	"What my evaluator noted of the turn that has ended (noteFailureWhenCancelled:), and the cell free for the next, or nil: I take it at every turn's end, so that no other turn's answer tells it."
	| text |
	(control notNil and: [ control size >= 13 ]) ifFalse: [ ^ nil ].
	text := control at: 13.
	text isNil ifFalse: [ control at: 13 put: nil ].
	^ text
]

{ #category : #operations }
ToolSession >> noteFailureWhenCancelled: aStringOrNil [
	"As a cancelled evaluation unwinds (slice WS-LIM): the text of the error my handler met before the cancel was accepted, in the control cell's thirteenth cell for the front process, which answers the request (cancelledText:failure:) — a cancelled turn answers nothing itself. A tab's session has no such cell: its journal entry alone tells the error."
	(aStringOrNil notNil and: [ control notNil and: [ control size >= 13 ] ]) ifFalse: [ ^ self ].
	control at: 13 put: (self cut: aStringOrNil at: self class testMessageLimit)
]

{ #category : #'durable sessions' }
ToolSession >> outcomeText: anOutcome [
	"A failed outcome's tag and message, for an unavailable reply."
	| description |
	description := anOutcome failureDescription.
	description isNil ifTrue: [ ^ anOutcome variant asString ].
	^ description messageText isNil
		ifTrue: [ description tag asString ]
		ifFalse: [ description tag asString, ': ', description messageText ]
]

{ #category : #'durable sessions' }
ToolSession >> errorText: id tag: aTag text: aText [
	"An error reply as JSON text."
	^ Json render: (Dictionary new
		at: 'id' put: id;
		at: 'error' put: (Dictionary new at: 'tag' put: aTag; at: 'text' put: aText; yourself);
		yourself)
]

{ #category : #'durable sessions' }
ToolSession >> errorText: id tag: aTag text: aText stillRunning: someProcesses [
	"An error reply as JSON text whose stillRunning names the processes that go on (slice WS-LIM)."
	^ Json render: (Dictionary new
		at: 'id' put: id;
		at: 'error' put: (Dictionary new at: 'tag' put: aTag; at: 'text' put: aText; at: 'stillRunning' put: someProcesses; yourself);
		yourself)
]

{ #category : #'durable sessions' }
ToolSession >> completionOf: aReplyText purpose: aPurposeOrNil [
	"eval.completed's data: the reply's result or error, and the purpose the page gave the evaluation (do, print, inspect), so that a reloaded page shows the outcome."
	| reply data |
	reply := Json parse: aReplyText.
	data := Dictionary new.
	(reply includesKey: 'result') ifTrue: [ data at: 'result' put: (reply at: 'result') ].
	(reply includesKey: 'error') ifTrue: [ data at: 'error' put: (reply at: 'error') ].
	data at: 'purpose' put: aPurposeOrNil.
	^ data
]

{ #category : #'durable sessions' }
ToolSession >> cancelEvaluationIn: aPid [
	"Cancel my evaluation when it runs in the process aPid, through the request I made (its Task is mine); answers whether it did. The evaluation's turn unwinds at its next send, backward jump or park, and its reply is evaluationCancelled; my evaluator and its objects go on. A turn that has not ended within cancelGraceMillis is given up (giveUp:)."
	| var evaluation |
	(aPid notNil and: [ aPid = self evaluationPid ]) ifFalse: [ ^ false ].
	"A turn I gave up is asked again (slice WS-LIM): one that handled the failure of a task scope, a parallel collection or a transaction which took the first cancellation's place (sections 8.7, 8.9) ends then; a cleanup is not cut off by the second either."
	self isLingering ifTrue: [
		self cancel: lingering.
		^ true ].
	evaluation := answers detect: [ :each | (each isEvaluation or: [ each isTestRun ]) and: [ each isAnswered not ] ] ifNone: [ nil ].
	"An MCP workspace's evaluator records the pid of every request's turn (ToolEvaluator >> answer:; slice WS-MC1a): its running request — the first unanswered, the turns being in the requests' order — is cancelled, an inspection's as an evaluation's."
	(evaluation isNil and: [ control notNil and: [ control size >= 4 ] ]) ifTrue: [
		evaluation := answers detect: [ :each | each isAnswered not ] ifNone: [ nil ] ].
	evaluation isNil ifTrue: [ ^ false ].
	self cancel: evaluation.
	^ true
]

{ #category : #'durable sessions' }
ToolSession >> cancelRequestsFrom: aFirstIdOrNil through: aRequestId in: aPidOrNil [
	"An MCP workspace's cancel (slice WS-LIM; McpWorkspace >> cancelEvaluationIn:): its endpoint sends the requests of one call at a time — an inspection's four, a release's one for each handle —, so every request up to the id aRequestId is the cancelled call's or has been answered, and one with a higher id is a later call's, which a cancel that comes late, after its own call's answer, leaves alone. They are cancelled from the last to the first: those behind the running one before they run, and that one at the end, since my evaluator takes the next request as soon as it ends. One I have not read yet is refused when it comes (forward:op:args:id:): nothing of the call runs on, and one grace counts for all of it. A turn I gave up is asked again, as cancelEvaluationIn: says. With a pid only while my evaluator's turn runs in it. An evaluation that waits at its error (D243) has a lower id and no answer: a cancel of a call that began after its wait was told, with aFirstIdOrNil its first request, leaves it waiting, since that call has not made it go on. Answers whether the cancel was for what runs."
	| spared |
	(aPidOrNil notNil and: [ aPidOrNil ~= self evaluationPid ]) ifTrue: [ ^ false ].
	spared := (aFirstIdOrNil notNil and: [ self isWaitingForChoice and: [ answers first wasToldBefore: aFirstIdOrNil ] ]) ifTrue: [ answers first ] ifFalse: [ nil ].
	cancelledThrough := aRequestId.
	self isLingering ifTrue: [ self cancel: lingering ].
	answers reverseDo: [ :each | (each isAnswered or: [ each id > aRequestId or: [ each == spared ] ]) ifFalse: [ self cancel: each ] ].
	^ true
]

{ #category : #'operations - server' }
ToolSession >> cancelEvaluation: args id: id [
	"server.cancelEvaluation { pid } (the owner's decision D42, slice WS-E9.0): cancel the evaluation that runs in the process pid, as server.evaluations lists it — this session's own through the request it made (cancelEvaluationIn:), another session's through the listener actor (HttpServer >> cancelEvaluation:), which hands that session a #cancelEvaluation, so that every evaluation is cancelled by the session that started it and no session holds another's capability (ADR-011 C.5). Answers true. Refused: badRequest without an Integer pid, unavailable without a listener, notFound for a pid no session's evaluation runs in."
	| pid answer |
	pid := args at: 'pid' ifAbsent: [ nil ].
	pid isInteger ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'server.cancelEvaluation needs a pid integer' ].
	(requests notNil and: [ self cancelEvaluationIn: pid ]) ifTrue: [ ^ self reply: id result: true ].
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor' ].
	answer := [ (listener request: #cancelEvaluation: with: pid) value ] on: ActorUnavailable do: [ :e | e return: #unavailable ].
	answer == #cancelled ifTrue: [ ^ self reply: id result: true ].
	(answer == #unavailable or: [ answer == #busy ]) ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'the listener actor could not hand the cancel over' ].
	self replyError: id tag: 'notFound' text: 'no evaluation of a session of this server runs in process ', pid printString
]

{ #category : #'operations - server' }
ToolSession >> evaluationsDescription [
	"server.evaluations (slice WS-E9.0): { evaluations: [{ pid, session, evaluator, own }] } — the turn each session's evaluator actor runs now, its evaluation's (or, for a moment, an inspector request's), read from RuntimeDiagnostics actors (§31: an evaluator is named after its session, evaluatorNameFor:), own true for this session's. What the processes view puts its Cancel… on; a pid, a number and a name, nothing of the evaluation."
	| found |
	found := OrderedCollection new.
	RuntimeDiagnostics actors do: [ :row | | sessionNumber turn |
		sessionNumber := self class sessionNumberOfEvaluator: (row at: 1).
		turn := row at: 3.
		(sessionNumber notNil and: [ turn isInteger ]) ifTrue: [
			found add: (Dictionary new
				at: 'pid' put: turn;
				at: 'session' put: sessionNumber;
				at: 'evaluator' put: (row at: 1) asString;
				at: 'own' put: sessionNumber = number;
				yourself) ] ].
	^ Dictionary new at: 'evaluations' put: found asArray; yourself
]

{ #category : #'operations - server' }
ToolSession >> workspaces: id [
	"server.workspaces {}: { workspaces: [{ workspace, session }] }, the agents' workspaces of this run of the server, open and closed, oldest first: the handle that a change record names and the number that the page shows for it, everywhere the same. unavailable without a listener."
	| found |
	found := listener isNil ifFalse: [ [ (listener request: #workspaceNumbers) value ] on: Error do: [ :error | error return: nil ] ].
	found isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor: it knows no workspaces' ].
	^ self reply: id result: (Dictionary new
		at: 'workspaces' put: (found collect: [ :each | Dictionary new at: 'workspace' put: (each at: 1); at: 'session' put: (each at: 2); yourself ]) asArray;
		yourself)
]

{ #category : #dispatching }
ToolSession >> handleText: aString [
	| request id op args |
	request := [ Json parse: aString ] on: Error do: [:ex | nil ].
	(request isKindOf: Dictionary) ifFalse: [ ^ self replyError: nil tag: 'badRequest' text: 'a request is a JSON object with id, op and args' ].
	id := request at: 'id' ifAbsent: [ nil ].
	op := request at: 'op' ifAbsent: [ nil ].
	args := request at: 'args' ifAbsent: [ Dictionary new ].
	(op isKindOf: String) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'op must be a string' ].
	(args isKindOf: Dictionary) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'args must be an object' ].
	(requests notNil and: [ op = 'test.run' ]) ifTrue: [ ^ self forward: (self forwardedTestRun: args id: id) op: op args: args id: id ].
	(requests notNil and: [ op = 'eval.evaluate' and: [ (args at: 'waitAtError' ifAbsent: [ false ]) == true ] ]) ifTrue: [ ^ self forwardWaiting: args id: id ].
	(requests notNil and: [ self class evaluatorOperations includes: op ]) ifTrue: [ ^ self forward: aString op: op args: args id: id ].
	self dispatch: op args: args id: id
]

{ #category : #dispatching }
ToolSession >> dispatch: op args: args id: id [
	"Since slice WS-MV5 (ADR-035 K.7, K.8) a code change passes refusesChange:args:id: first. ADR-021 D."
	((self class codeChangingOperations includes: op) and: [ self refusesChange: op args: args id: id ]) ifTrue: [ ^ self ].
	op = 'eval.evaluate' ifTrue: [ ^ self evaluate: args id: id ].
	op = 'eval.choose' ifTrue: [ ^ self choose: args id: id ].
	op = 'test.run' ifTrue: [ ^ self runTests: args id: id ].
	op = 'code.packages' ifTrue: [ ^ self packages: args id: id ].
	op = 'code.package' ifTrue: [ ^ self packageRecord: args id: id ].
	op = 'code.classes' ifTrue: [ ^ self classes: args id: id ].
	op = 'code.class' ifTrue: [ ^ self classDescription: args id: id ].
	op = 'code.protocols' ifTrue: [ ^ self protocols: args id: id ].
	op = 'code.source' ifTrue: [ ^ self source: args id: id ].
	op = 'code.save' ifTrue: [ ^ self save: args id: id ].
	op = 'code.removeMethod' ifTrue: [ ^ self removeMethod: args id: id ].
	op = 'code.export' ifTrue: [ ^ self export: args id: id ].
	op = 'code.implementors' ifTrue: [ ^ self implementors: args id: id ].
	op = 'code.senders' ifTrue: [ ^ self senders: args id: id ].
	op = 'code.references' ifTrue: [ ^ self classReferences: args id: id ].
	op = 'code.findClass' ifTrue: [ ^ self findClass: args id: id ].
	op = 'code.removeProtocol' ifTrue: [ ^ self removeProtocol: args id: id ].
	op = 'code.classify' ifTrue: [ ^ self classify: args id: id ].
	op = 'code.defineClass' ifTrue: [ ^ self defineClass: args id: id ].
	op = 'code.removeClass' ifTrue: [ ^ self removeClass: args id: id ].
	op = 'code.definePackage' ifTrue: [ ^ self definePackage: args id: id ].
	op = 'code.removePackage' ifTrue: [ ^ self removePackage: args id: id ].
	op = 'code.diskChanges' ifTrue: [ ^ self diskChanges: args id: id ].
	op = 'code.loadFromDisk' ifTrue: [ ^ self loadFromDisk: args id: id ].
	op = 'code.subscribe' ifTrue: [
		self subscribeChanges.
		^ self reply: id result: true ].
	op = 'code.unsubscribe' ifTrue: [
		self unsubscribeChanges.
		^ self reply: id result: true ].
	op = 'changes.subscribe' ifTrue: [ ^ self subscribeStream: args id: id ].
	op = 'changes.unsubscribe' ifTrue: [
		self unsubscribeStream.
		^ self reply: id result: true ].
	op = 'changes.watch' ifTrue: [ ^ self watchView: args id: id ].
	op = 'changes.list' ifTrue: [ ^ self listChanges: args id: id ].
	op = 'changes.versions' ifTrue: [ ^ self changeVersions: args id: id ].
	op = 'changes.marks' ifTrue: [ ^ self marks: args id: id ].
	op = 'approvals.subscribe' ifTrue: [ ^ self subscribeApprovals: id ].
	op = 'approvals.unsubscribe' ifTrue: [
		self unsubscribeApprovals.
		^ self reply: id result: true ].
	op = 'approvals.list' ifTrue: [ ^ self listApprovals: id ].
	op = 'approvals.answer' ifTrue: [ ^ self answerApproval: args id: id ].
	op = 'approvals.revoke' ifTrue: [ ^ self revokeGrant: args id: id ].
	op = 'activity.subscribe' ifTrue: [ ^ self subscribeActivity: id ].
	op = 'activity.unsubscribe' ifTrue: [
		self unsubscribeActivity.
		^ self reply: id result: true ].
	op = 'transcript.subscribe' ifTrue: [
		self subscribeTranscript.
		^ self reply: id result: true ].
	op = 'transcript.unsubscribe' ifTrue: [
		self unsubscribeTranscript.
		^ self reply: id result: true ].
	op = 'session.ping' ifTrue: [ ^ self reply: id result: 'pong' ].
	op = 'lifecycle.self' ifTrue: [ ^ self reply: id result: self selfDescription ].
	op = 'lifecycle.regions' ifTrue: [ ^ self reply: id result: self regionsDescription ].
	op = 'lifecycle.actors' ifTrue: [ ^ self reply: id result: self actorsDescription ].
	op = 'lifecycle.closeActor' ifTrue: [ ^ self closeActor: args id: id ].
	op = 'diag.processes' ifTrue: [ ^ self reply: id result: self processesDiagnostics ].
	op = 'diag.workers' ifTrue: [ ^ self reply: id result: self workersDiagnostics ].
	op = 'diag.actors' ifTrue: [ ^ self actors: args id: id ].
	op = 'diag.waitChains' ifTrue: [ ^ self waitChains: args id: id ].
	op = 'diag.grants' ifTrue: [ ^ self grants: args id: id ].
	op = 'diag.attempts' ifTrue: [ ^ self attempts: args id: id ].
	op = 'diag.collections' ifTrue: [ ^ self reply: id result: self collectionsDiagnostics ].
	op = 'diag.levelZero' ifTrue: [ ^ self reply: id result: self levelZeroDiagnostics ].
	op = 'diag.system' ifTrue: [ ^ self reply: id result: self systemDiagnostics ].
	op = 'system.collectGarbage' ifTrue: [ ^ self collectGarbage: args id: id ].
	op = 'system.set' ifTrue: [ ^ self setSystem: args id: id ].
	op = 'inspect.object' ifTrue: [ ^ self inspectObject: args id: id ].
	op = 'inspect.fields' ifTrue: [ ^ self inspectFields: args id: id ].
	op = 'inspect.id' ifTrue: [ ^ self inspectId: args id: id ].
	op = 'inspect.release' ifTrue: [ ^ self inspectRelease: args id: id ].
	op = 'inspect.elements' ifTrue: [ ^ self inspectElements: args id: id ].
	op = 'diag.owner' ifTrue: [ ^ self owner: args id: id ].
	op = 'server.stop' ifTrue: [ ^ self stopServer: id ].
	op = 'server.cancelConnection' ifTrue: [ ^ self cancelConnection: args id: id ].
	op = 'server.cancelEvaluation' ifTrue: [ ^ self cancelEvaluation: args id: id ].
	op = 'server.evaluations' ifTrue: [ ^ self reply: id result: self evaluationsDescription ].
	op = 'server.workspaces' ifTrue: [ ^ self workspaces: id ].
	(self class unavailableOperations includes: op) ifTrue: [
		^ self replyError: id tag: 'unavailable' text: op, ' is not available in this image' ].
	^ self replyError: id tag: 'unknownOperation' text: 'unknown operation ', op
]

{ #category : #operations }
ToolSession >> evaluate: args id: id [
	"eval.evaluate { source, arguments?, printLimit?, waitAtError? }: the result's printString and class name, or the failure's description; either way with the compiler's boundary-capture warnings under 'warnings' when there are any (slice A13). Since slice WS-MC1a (ADR-035 E.2, E.6, J.3): arguments, inspector handles of this session's table, are the arguments of the block the source answers, valued in this evaluation — [:shape | shape area], the standard form (D6), no new syntax —, notFound for a handle the table does not hold, the evaluation failing when the source answers no block of that many arguments; printLimit cuts the print string at that many characters with a mark saying how much was cut (describe:printLimit:), which the MCP endpoint asks for; and every evaluation passes the change journal's one seam (journalEvaluation:handles:outcome:printed:) with its source, the number of handles, its outcome and its print string or failure text — recorded before the reply, and on a cancellation as the turn unwinds; one that was cancelled is #cancelled even when a cleanup of it then fails (slice WS-LIM): an error in a cleanup of the cancellation asks no handler of mine and ends the turn, whose outcome tells it (section 8.3; answerTextOf:), the entry having no text; one in a cleanup that had begun by itself reaches my handler, which only keeps it, so that the entry is written once it is known how the evaluation ended: a cancel that came meanwhile waits until then and is accepted at the explicit point after the evaluation, checkCancellation, the error's text being what the entry printed; the entry is written in a cleanup, so that none is lost or written twice — while it runs under ChangeJournal origin bound to this session's origin, so the change records it makes carry the workspace's handle. With waitAtError (D243) the handler asks at an error how the evaluation goes on (questionFor:id:ifRefused:, EvaluationQuestion), and only without a choice does it end as failed; the reply then answers the request that brought the last choice."
	| source handles count objects printLimit warnings since question var result var failure var ended |
	source := args at: 'source' ifAbsent: [ nil ].
	(source isKindOf: String) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'eval.evaluate needs a source string' ].
	handles := args at: 'arguments' ifAbsent: [ nil ].
	(handles isNil or: [ handles isArray and: [ handles allSatisfy: [ :each | each isInteger ] ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'arguments must be an array of inspector handles: the Integers eval.evaluate and inspect.fields answered' ].
	printLimit := args at: 'printLimit' ifAbsent: [ nil ].
	(printLimit isNil or: [ printLimit isInteger and: [ printLimit >= 1 ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'printLimit must be a positive Integer: the most characters of the print string to answer' ].
	question := (args includesKey: 'waitAtError') ifTrue: [ self questionFor: args id: id ifRefused: [ ^ self ] ] ifFalse: [ nil ].
	count := handles isNil ifTrue: [ 0 ] ifFalse: [ handles size ].
	objects := handles isNil ifTrue: [ nil ] ifFalse: [
		handles collect: [ :each |
			self inspectedAt: each ifAbsent: [
				^ self replyError: id tag: 'notFound' text: 'no inspected object under the argument handle ', each printString, ': it was released, or dropped as the least recently handed out of ', self class inspectedObjectsLimit printString, ' — evaluate again to have a handle' ] ] ].
	warnings := self warningsFor: source.
	since := RuntimeDiagnostics codeModificationEpoch.
	result := nil.
	failure := nil.
	ended := false.
	[ self asEvaluationDo: [
		result := [ self describe: (self keepIfActor: (self keepIfRegion: (self valueOf: source with: objects))) printLimit: printLimit ]
			on: Error
			do: [ :ex |
				failure := self evaluationFailure: ex warnings: warnings.
				(question isNil ifTrue: [ nil ] ifFalse: [ question transferFor: ex failure: failure ]) ifNotNil: [ :transfer | | kept |
					"The evaluation goes on: it has not failed, unless the transfer comes back, refused."
					kept := failure.
					failure := nil.
					transfer value.
					failure := kept ].
				ex return: nil ] ].
	  Processor checkCancellation.
	  ended := true ]
		ensure: [ | text |
			text := failure isNil ifTrue: [ nil ] ifFalse: [ failure at: 'text' ].
			ended ifFalse: [ self noteFailureWhenCancelled: text ].
			self
				journalEvaluation: source
				handles: count
				outcome: (ended ifFalse: [ #cancelled ] ifTrue: [ failure isNil ifTrue: [ #succeeded ] ifFalse: [ #failed ] ])
				printed: ((ended and: [ failure isNil ]) ifTrue: [ result at: 'printString' ] ifFalse: [ text ])
				since: since ].
	failure isNil ifFalse: [ ^ self replyError: (question isNil ifTrue: [ id ] ifFalse: [ question id ]) details: failure ].
	warnings isEmpty ifFalse: [ result at: 'warnings' put: warnings ].
	self reply: (question isNil ifTrue: [ id ] ifFalse: [ question id ]) result: result
]

{ #category : #operations }
ToolSession >> questionFor: args id: id ifRefused: aBlock [
	"What asks how an evaluation with waitAtError goes on at an error (D243; EvaluationQuestion), or nil when it is false. aBlock's value after a refusal: badRequest for no Boolean, unavailable in a session that evaluates in the process that reads its requests, where a choice could not arrive."
	| wanted |
	wanted := args at: 'waitAtError'.
	wanted == false ifTrue: [ ^ nil ].
	wanted == true ifFalse: [
		self replyError: id tag: 'badRequest' text: 'waitAtError must be true or false'.
		^ aBlock value ].
	wait isNil ifTrue: [
		self replyError: id tag: 'unavailable' text: 'an evaluation waits at its error only in a session that manytalk serve or manytalk mcp serves'.
		^ aBlock value ].
	^ EvaluationQuestion session: self wait: wait key: (args at: 'waitKey' ifAbsent: [ nil ]) id: id
]

{ #category : #operations }
ToolSession >> valueOf: aSource with: someObjectsOrNil [
	"The value of evaluating aSource (evaluateSource:) or, with someObjectsOrNil — the objects eval.evaluate's arguments name (slice WS-MC1a; ADR-035 E.2) —, the value of the block it answers valued with them: the standard form, a block's arguments (D6). InvalidArgument when the source answers no block taking that many arguments."
	| value |
	value := self evaluateSource: aSource.
	someObjectsOrNil isNil ifTrue: [ ^ value ].
	(value isKindOf: BlockClosure) ifFalse: [
		^ InvalidArgument signal: 'with arguments the source is a block taking them, [:object | object size]: it answered ', (Behavior nameOf: value class) asString ].
	value numArgs = someObjectsOrNil size ifFalse: [
		^ InvalidArgument signal: 'the block takes ', value numArgs printString, ' arguments, and ', someObjectsOrNil size printString, ' handles were passed' ].
	^ value valueWithArguments: someObjectsOrNil asArray
]

{ #category : #'change journal' }
ToolSession >> journalEvaluation: aSource handles: anInteger outcome: aSymbol printed: aStringOrNil [
	"journalEvaluation:handles:outcome:printed:since: with the epoch the evaluation began at unknown."
	self journalEvaluation: aSource handles: anInteger outcome: aSymbol printed: aStringOrNil since: nil
]

{ #category : #'change journal' }
ToolSession >> journalEvaluation: aSource handles: anInteger outcome: aSymbol printed: aStringOrNil since: anEpochOrNil [
	"The change journal's one seam for an evaluation (ADR-035 J.3, J.9; slice WS-MC1a): its source, the number of handles passed as its block's arguments (never their objects), its outcome — #succeeded, #failed, #cancelled — and its print string or failure text (the entry cuts it), with this session's origin, the workspace handle. Since slice WS-RJ1 the code-modification epoch when it began (anEpochOrNil) too, so that the journal's reader tells an evaluation that changed code through a primitive, which announces nothing (J.9)."
	ChangeJournal record: (ChangeJournalEntry
		evaluation: aSource
		handles: anInteger
		outcome: aSymbol
		printString: aStringOrNil
		since: anEpochOrNil
		epoch: RuntimeDiagnostics codeModificationEpoch
		workspace: self origin
		writer: self writer)
]

{ #category : #'change journal' }
ToolSession >> journalChoice: aText handles: anInteger failure: aFailureText [
	"The change journal's one seam for a choice that a waiting evaluation took (D243; EvaluationQuestion): what was chosen, how many handles came with it, and the text of the error, with this session's origin. Recorded before the evaluation goes on; the evaluation's own entry follows at its end."
	ChangeJournal record: (ChangeJournalEntry
		choice: aText
		handles: anInteger
		failure: aFailureText
		epoch: RuntimeDiagnostics codeModificationEpoch
		workspace: self origin
		writer: self writer)
]

{ #category : #'change journal' }
ToolSession >> journalTestRun: aSelectionString counts: someCounts outcome: aSymbol [
	"The change journal's one seam for a test run (ADR-035 J.3, J.9): the selection as text, { passed. failed. errors. skipped } and the run's outcome, with this session's origin — the call WS-MC2's test.run makes when its run ends, as evaluate:id: makes its own."
	ChangeJournal record: (ChangeJournalEntry
		testRun: aSelectionString
		counts: someCounts
		outcome: aSymbol
		epoch: RuntimeDiagnostics codeModificationEpoch
		workspace: self origin
		writer: self writer)
]

{ #category : #'change journal' }
ToolSession >> applyCodeChange: aCodeChange [
	"One PackageManager apply: of aCodeChange for this session (ADR-021 C.1): its CodeChangeResult, or the CodeChangeRefusal. Since slice WS-MC1a (ADR-035 J.3, J.9) the request carries this session's origin — the workspace handle the manager's journal entry and change records carry — and whether a files entry follows: with a sources writer this session records the files it wrote for the change (journalFilesOf:change:), an empty list included, so that the manager's entry announcing them and this one are a pair. Since slice WS-RJ1, within expecting:during: — a replay of an offered entry (J.4 item 4) — the request carries the prior state the entry found, and the manager refuses it as stale unless its target is still in that state."
	^ PackageManager
		apply: aCodeChange
		origin: self origin
		writer: self writer
		filesFollow: sourcesWriter notNil
		expecting: expecting
		ifRefused: [ :refusal | refusal ]
]

{ #category : #'change journal' }
ToolSession >> writer [
	"Who I am to the change journal (slice WS-RJ1; the administrator's decision D139, several writers sharing one image): 'workspace w…' when I work for an MCP workspace (origin), 'browser session 3' for a browser tab's session — its evaluator's too, since slice WS-MV1 (sessionNumber) —, 'mcp' for the MCP endpoint's own session answering a call that names no workspace. The owner word of my dependent in the dependency registry (CodeDependent >> owner; ADR-035 K.2)."
	| session |
	writing isNil ifFalse: [ ^ writing ].
	self origin isNil ifFalse: [ ^ 'workspace ', self origin ].
	session := self sessionNumber.
	session isNil ifFalse: [ ^ 'browser session ', session printString ].
	^ 'mcp'
]

{ #category : #'change journal' }
ToolSession >> sessionNumber [
	"My session number, or — for a durable session's evaluator, which carries none, its actor named after it ('session 3 evaluations', evaluatorNameFor:) — my session's; nil otherwise (slice WS-MV1)."
	| actor |
	number isNil ifFalse: [ ^ number ].
	actor := Actor current.
	actor isNil ifTrue: [ ^ nil ].
	^ self class sessionNumberOfEvaluator: ([ actor name ] on: Error do: [ :error | error return: nil ])
]

{ #category : #'change journal' }
ToolSession >> evaluationWriter [
	"Who an evaluation or a test run of mine changes code for, in the journal's words: 'evaluation in ' and my writer (slice WS-MV1; ADR-035 K.3: the stream's records name their origin)."
	^ 'evaluation in ', self writer
]

{ #category : #'change journal' }
ToolSession >> asEvaluationDo: aBlock [
	"Evaluate aBlock — an evaluation, a test run — with ChangeJournal origin bound to my origin and ChangeJournal writer to my evaluationWriter, so that the change records it makes carry both (ADR-035 J.3; slice WS-MV1); answers its value."
	^ ChangeJournal origin: self origin during: [ ChangeJournal writer: self evaluationWriter during: aBlock ]
]

{ #category : #'change journal' }
ToolSession >> writing: aWriterOrNil during: aBlock [
	"Evaluate aBlock with my code changes made for the writer aWriterOrNil — a journal entry's own, when the MCP endpoint replays it (ADR-035 J.4 item 4; the review of slice WS-MV3, m5) —, my own writer when nil, and answer its value."
	| previous |
	previous := writing.
	writing := aWriterOrNil.
	^ aBlock ensure: [ writing := previous ]
]

{ #category : #'change journal' }
ToolSession >> writingAs [
	"The writer that writing:during: has set, or nil: what the MCP endpoint hands on to a session that works for this one."
	^ writing
]

{ #category : #'change journal' }
ToolSession >> expected [
	"The same of expecting:during:."
	^ expecting isArray ifTrue: [ expecting asReadOnlyCopy ] ifFalse: [ expecting ]
]

{ #category : #accessing }
ToolSession >> steps: aStorage [
	"Where I tell the steps of an operation that takes many, { how many are done. of how many. what they are }, for who waits for me (Mcp-Server's McpWork)."
	steps := aStorage
]

{ #category : #accessing }
ToolSession >> noteStep: anInteger of: aTotal what: aString [
	"Step anInteger of aTotal begins; told to who waits for me, if anybody does (steps:)."
	steps isNil ifTrue: [ ^ self ].
	steps at: 3 put: aString; at: 2 put: aTotal; at: 1 put: anInteger - 1
]

{ #category : #'change journal' }
ToolSession >> expecting: aPriorStateTextOrNil during: aBlock [
	"Evaluate aBlock with every code change it applies expecting aPriorStateTextOrNil — the prior state an offered journal entry found, as ChangeJournal textOfState: writes it — and answer its value (slice WS-RJ1; ADR-035 J.4 item 4: a replay is applied only if its target is as the entry found it)."
	| previous |
	previous := expecting.
	expecting := aPriorStateTextOrNil.
	^ aBlock ensure: [ expecting := previous ]
]

{ #category : #'change journal' }
ToolSession >> journalFilesOf: someFiles change: aCodeChangeResult [
	"The change journal's files entry of the code change aCodeChangeResult answered (ADR-035 J.3, J.9; the integrator's ruling within D122): the files the sources writer wrote for it, possibly none, keyed by the change's sequence number, which the manager's turn assigned, through the same seam as the manager's entry — recorded before the reply. Nothing without a sources writer, when the manager's entry said that no files follow."
	sourcesWriter isNil ifTrue: [ ^ self ].
	ChangeJournal record: (ChangeJournalEntry filesWritten: someFiles sequence: aCodeChangeResult sequence epoch: aCodeChangeResult epoch workspace: self origin writer: self writer)
]

{ #category : #'change journal' }
ToolSession >> journalFilesOfResult: aResult change: aCodeChangeResult [
	"journalFilesOf:change: with the files aResult names under written (none when absent)."
	self journalFilesOf: (aResult at: 'written' ifAbsent: [ #() ]) change: aCodeChangeResult
]

{ #category : #operations }
ToolSession >> evaluationFailure: anException warnings: someWarnings [
	"The error evaluationFailed { text, stack, warnings? } (ADR-021 D.5) of an evaluation's reply: the exception's text (failureText:), its logical stack (stackOf:) and the compiler's warnings when there are any. Made in the handler, while the signal's activations are still on the stack, and so under the allocation domain the evaluation selected, or in the evaluator's default domain where that one refuses (AllocationDomain reporting:)."
	^ AllocationDomain reporting: [ | error |
		error := Dictionary new
			at: 'tag' put: 'evaluationFailed';
			at: 'text' put: (self failureText: anException);
			at: 'stack' put: (self stackOf: anException);
			yourself.
		someWarnings isEmpty ifFalse: [ error at: 'warnings' put: someWarnings ].
		error ]
]

{ #category : #operations }
ToolSession >> stackOf: anException [
	"The logical stack of the evaluation at the signal (ADR-021 D.5; section 31, section 28.1): from the exception's signalerContext outward through Context >> sender, one { className, selector, isBlock, source?, sourceLeftOut? } per activation — the class name of its receiver, the selector of its method (a block's home method's), whether it is a block, and where it is in its source (tellPlaceOf:by:in:) —, at most stackLimit, ending before the session's own frames (the activation of evaluateSource: and those below it, and Compiler's evaluate: that ran the doit). Logical reflection of the session's own process: no values, no addresses, no physical stack."
	| frames var context positions |
	frames := OrderedCollection new.
	positions := SourcePositions ofCharacters: self class stackSourceLimit.
	"An exception that has been handled already may come from an activation that has ended: no stack then (§28.1)."
	context := [ anException signalerContext ifNotNil: [ :signaler | signaler isLive ifTrue: [ signaler ] ifFalse: [ nil ] ] ]
		on: Error
		do: [ :error | error return: nil ].
	[ context notNil and: [ frames size < self class stackLimit and: [ (self isSessionFrame: context) not ] ] ] whileTrue: [
		| frame |
		frame := self describeFrame: context.
		self tellPlaceOf: context by: positions in: frame.
		frames add: frame.
		context := context sender ].
	^ frames asArray
]

{ #category : #operations }
ToolSession >> isSessionFrame: aContext [
	"Whether aContext belongs to the session's machinery rather than to the evaluation: an activation of the session itself, or Compiler's evaluate: that ran the doit."
	| receiver |
	receiver := aContext receiver.
	^ receiver == self or: [ receiver == Compiler and: [ (self selectorOfFrame: aContext) == #evaluate: ] ]
]

{ #category : #operations }
ToolSession >> describeFrame: aContext [
	"One activation as { className, selector, isBlock }."
	^ Dictionary new
		at: 'className' put: (Behavior nameOf: (Behavior classOf: aContext receiver)) asString;
		at: 'selector' put: (self selectorOfFrame: aContext) asString;
		at: 'isBlock' put: (aContext method isKindOf: CompiledBlock);
		yourself
]

{ #category : #operations }
ToolSession >> tellPlaceOf: aContext by: aSourcePositions in: aFrame [
	"Put in the frame under source where the activation is in its method's source (section 28.1): { line, text, from, to }, the number of the line in which the expression begins, that line, cut to sourceLineLimit, and the first and the last character of the expression in it, from 1. sourceLeftOut is true where the method is too long for what the stack may still cost. Neither where nobody can tell; nor where an error comes up in asking, for an evaluation that has failed can have left no room."
	[ | line |
	line := aSourcePositions lineOf: aContext width: self class sourceLineLimit ifTooLong: [ aFrame at: 'sourceLeftOut' put: true. nil ].
	line ifNotNil: [
		aFrame at: 'source' put: (Dictionary new
			at: 'line' put: (line at: 1);
			at: 'text' put: (line at: 2);
			at: 'from' put: (line at: 3);
			at: 'to' put: (line at: 4);
			yourself) ] ]
		on: Error
		do: [ :error | error return: nil ]
]

{ #category : #operations }
ToolSession >> selectorOfFrame: aContext [
	"The selector of the method an activation runs, its home method's for a block (a CompiledBlock has no selector of its own)."
	| code |
	code := aContext method.
	^ (code isKindOf: CompiledBlock) ifTrue: [ code method selector ] ifFalse: [ code selector ]
]

{ #category : #operations }
ToolSession >> failureText: anException [
	"The exception's class name and its message text, which names what failed and what to do
	(slice A13: a capture refusal says which binding and the fix); its description when it has
	no message of its own. Handlers around a program's code ask it, so it is built with
	AllocationDomain reporting: (slice WS-RG)."
	^ AllocationDomain reporting: [
		| raw class text description |
		"Since slice WS-MV6 (the audit's group 4) both texts are Strings told by their class, or a
		String saying what was answered instead, and the class is read without a message to the
		exception, which may be of a program's own class."
		description := SystemChange plainText: anException description what: 'the exception''s description'.
		raw := anException messageText.
		class := Behavior classOf: raw.
		text := raw == nil ifTrue: [ description ] ifFalse: [
			"Error signal: 3 is no fault of messageText: what the signaller gave is no text."
			(class == String or: [ class == Symbol or: [ raw ~~ anException signalerText ] ])
				ifTrue: [ SystemChange plainText: raw what: 'the exception''s messageText' ]
				ifFalse: [ 'its text is ' , (InvalidArgument kindOf: raw) , ', not a String' ] ].
		"Slice WS-L1a: description answers the signaller's text too, so a text of the exception's own
		is asked of signalerText."
		(anException signalerText isNil and: [ text = description ])
			ifTrue: [ text ]
			ifFalse: [ (Behavior nameOf: (Behavior classOf: anException)) asString , ': ' , text ] ]
]

{ #category : #operations }
ToolSession >> warningsFor: aString [
	"The compiler's boundary-capture warnings of evaluating aString (Compiler warningsFor:), or
	none when they cannot be had."
	^ [ Compiler warningsFor: aString ] on: Error do: [ :ex | ex return: #() ]
]

{ #category : #'operations - lifecycle' }
ToolSession >> keepIfRegion: anObject [
	"Keep anObject for lifecycle.regions when it is an OwnedRegion or a SharedRegion the session does not keep yet — the value of an evaluation: a region this session's task created and handed to the tool, or a shared region another process handed it —, dropping the oldest of either kind beyond keptRegionsLimit; answer anObject. Region 0, the boot shared region, has no SharedRegion (ADR-019 J.8), so no value names it here."
	((self isRegion: anObject) and: [ (regions includes: anObject) not ]) ifTrue: [
		regions add: anObject.
		regions size > self class keptRegionsLimit ifTrue: [ regions removeFirst ] ].
	^ anObject
]

{ #category : #'operations - lifecycle' }
ToolSession >> isRegion: anObject [
	"Whether anObject is a region lifecycle.regions describes: an OwnedRegion (section 4.12) or a SharedRegion (section 4.14.5)."
	^ (anObject isKindOf: OwnedRegion) or: [ anObject isKindOf: SharedRegion ]
]

{ #category : #'operations - lifecycle' }
ToolSession >> keptRegions [
	"The OwnedRegions and SharedRegions this session keeps, oldest first."
	^ regions asArray
]

{ #category : #'operations - actors' }
ToolSession >> keepIfActor: anObject [
	"Keep anObject for lifecycle.actors when it is an ActorControl or an ActorReference — the value of an evaluation: an actor its process spawned (Actor spawn: answers the control) or one it was handed (slice WS-E9.2; ADR-021 D.7) —; answer anObject. A control's reference is taken now, while the evaluating process may (ActorControl >> reference is its principal's only)."
	"Since slice WS-MV6 (the audit's group 11) told by class without a message to it: what is kept
	is described in the front process (lifecycle.actors)."
	(Behavior classOf: anObject) == ActorReference ifTrue: [ self keepActor: anObject control: nil ].
	(Behavior classOf: anObject) == ActorControl ifTrue: [
		([ anObject reference ] on: OwnershipError do: [ :error | error return: nil ])
			ifNotNil: [ :reference | self keepActor: reference control: anObject ] ].
	^ anObject
]

{ #category : #'operations - actors' }
ToolSession >> keepActor: anActorReference control: anActorControlOrNil [
	"Keep the actor anActorReference names under a fresh handle — handles count up from 1, never handed out again in this session — with its control when the session holds it; one kept already keeps its handle and gains the control. Beyond keptActorsLimit the oldest goes. Answers the handle."
	| entry |
	entry := actors detect: [ :each | (each at: 2) == anActorReference ] ifNone: [ nil ].
	entry notNil ifTrue: [
		(anActorControlOrNil notNil and: [ (entry at: 3) isNil ]) ifTrue: [ entry at: 3 put: anActorControlOrNil ].
		^ entry at: 1 ].
	lastActorHandle := (lastActorHandle ifNil: [ 0 ]) + 1.
	actors addLast: { lastActorHandle. anActorReference. anActorControlOrNil }.
	actors size > self class keptActorsLimit ifTrue: [ actors removeFirst ].
	self shareActor: anActorReference.
	^ lastActorHandle
]

{ #category : #'operations - actors' }
ToolSession >> shareActor: anActorReference [
	"A session keeps what its evaluations answered itself: nothing to share. (A durable session's evaluator hands the reference to its front process, ToolEvaluator.)"
	^ self
]

{ #category : #'operations - actors' }
ToolSession >> takeSharedActors [
	"Keep the references of the actors my evaluator's evaluations answered, which it put on my actor queue (a durable session, slice WS-E9.2): their controls are the evaluator's, so I keep the references alone."
	actorQueue isNil ifTrue: [ ^ self ].
	[ actorQueue isEmpty ] whileFalse: [ | reference |
		reference := actorQueue next.
		(Behavior classOf: reference) == ActorReference ifTrue: [ self keepActor: reference control: nil ] ]
]

{ #category : #'operations - actors' }
ToolSession >> keptActors [
	"The actors this session keeps, oldest first: { handle. reference. controlOrNil } triples."
	^ actors asArray
]

{ #category : #'operations - actors' }
ToolSession >> actorsDescription [
	"lifecycle.actors (ADR-021 D.7 as ADR-022 J row 9 ships it; E9.0's note; slice WS-E9.2): the actors this session holds a handle for, as their holders see them through the actors' logical protocol — the session's own evaluator actor (a durable session's), the listener actor that serves it and the sources writer (manytalk serve --sources-dir), then the actors its evaluations answered, newest first — as { kept, limit, actors: [{ ref, name, role, state, turn, control, closable, reason }] }: name and state as ActorReference >> name and state answer them, role evaluator, listener, sourcesWriter or kept, ref the handle lifecycle.closeActor takes (null for the session's own three), turn the pid of the turn the actor runs now (RuntimeDiagnostics actors' activeTurn — the process the processes view lists under the actor's name, a fresh one each turn, so that the listener and the evaluator are one row whose turn changes), control whether the session holds the actor's ActorControl, closable whether lifecycle.closeActor may close it now, and reason why not."
	| turns rows |
	self takeSharedActors.
	turns := self activeTurns.
	rows := OrderedCollection new.
	evaluatorReference isNil ifFalse: [
		rows add: (self actorRow: evaluatorReference role: 'evaluator' handle: nil control: evaluator turns: turns) ].
	(listener isKindOf: ActorReference) ifTrue: [
		rows add: (self actorRow: listener role: 'listener' handle: nil control: nil turns: turns) ].
	(sourcesWriter isKindOf: ActorReference) ifTrue: [
		rows add: (self actorRow: sourcesWriter role: 'sourcesWriter' handle: nil control: nil turns: turns) ].
	actors reverseDo: [ :each |
		rows add: (self actorRow: (each at: 2) role: 'kept' handle: (each at: 1) control: (each at: 3) turns: turns) ].
	^ Dictionary new
		at: 'kept' put: actors size;
		at: 'limit' put: self class keptActorsLimit;
		at: 'actors' put: rows asArray;
		yourself
]

{ #category : #'operations - actors' }
ToolSession >> actorRow: anActorReference role: aRole handle: aHandleOrNil control: anActorControlOrNil turns: aDictionary [
	"One row of lifecycle.actors (actorsDescription)."
	| state reason |
	state := anActorReference state.
	reason := self closeRefusalFor: anActorControlOrNil role: aRole state: state.
	^ Dictionary new
		at: 'ref' put: aHandleOrNil;
		at: 'name' put: (anActorReference name ifNotNil: [ :name | name asString ]);
		at: 'role' put: aRole;
		at: 'state' put: state asString;
		at: 'turn' put: (aDictionary at: anActorReference identityHash ifAbsent: [ nil ]);
		at: 'control' put: anActorControlOrNil notNil;
		at: 'closable' put: reason isNil;
		at: 'reason' put: reason;
		yourself
]

{ #category : #'operations - actors' }
ToolSession >> closeRefusalFor: anActorControlOrNil role: aRole state: aState [
	"Why lifecycle.closeActor would not close an actor of role aRole in the state aState through anActorControlOrNil, or nil when it would: only through the control, by its principal (section 15.7; ADR-017 E.2: the process that spawned the actor, or a turn of the actor itself) — which the session's process is for an actor its own evaluation spawned in it; in a durable session the evaluations run in the evaluator's turns, each a fresh process, so an actor one spawned may be closed only by that evaluation or by its own turns."
	aRole = 'evaluator' ifTrue: [ ^ 'the session''s own evaluator: it closes with its session; Cancel… in the Processes view cancels its evaluation' ].
	aRole = 'listener' ifTrue: [ ^ 'the server''s listener: Stop server… stops it' ].
	aRole = 'sourcesWriter' ifTrue: [ ^ 'the server''s sources writer: it closes with the server' ].
	aState == #accepting ifFalse: [ ^ 'already ', aState asString ].
	anActorControlOrNil isNil ifTrue: [
		^ self isDurable
			ifTrue: [ 'this session holds only its reference — its evaluations run in turns of its evaluator, so an actor one spawned is that turn''s, its control''s principal —: only the process that spawned it, or the actor itself, may close it (section 15.7)' ]
			ifFalse: [ 'this session holds only its reference, not its control: only the process that spawned it, or the actor itself, may close it (section 15.7)' ] ].
	(self mayClose: anActorControlOrNil) ifFalse: [ ^ 'this session''s process is not the principal of its control: only the process that spawned it, or the actor itself, may close it (section 15.7)' ].
	^ nil
]

{ #category : #'operations - actors' }
ToolSession >> mayClose: anActorControl [
	"Whether the running process is the principal of anActorControl — ActorControl >> reference answers it its principal only, without any effect —, so that its close would be authorized (section 15.7)."
	^ [ anActorControl reference. true ] on: OwnershipError do: [ :error | error return: false ]
]

{ #category : #'operations - actors' }
ToolSession >> activeTurns [
	"referenceHash -> the pid of the actor's active turn, for every actor RuntimeDiagnostics actors lists with one (section 31.1: pids, never contents)."
	| turns |
	turns := Dictionary new.
	RuntimeDiagnostics actors do: [ :row |
		(row at: 3) isInteger ifTrue: [ turns at: (row at: 9) put: (row at: 3) ] ].
	^ turns
]

{ #category : #'operations - actors' }
ToolSession >> closeActor: args id: id [
	"lifecycle.closeActor { ref } (ADR-021 D.7; slice WS-E9.2): close the actor this session keeps under ref through its ActorControl — section 15.7's authorized termination request, ActorControl >> close: new sends fail, queued messages never start, the active turn's cancellation is requested — and answer { ref, state }: terminated for an idle actor, closing while its active turn settles. Refused before any effect: refused { reason, text } when closeRefusalFor:role:state: names a reason — the session's own three actors, an actor already closing or terminated, one whose control the session does not hold or whose principal it is not (reason OwnershipError) —, notFound for a ref the session does not keep, badRequest without an Integer ref."
	| ref entry control state reason |
	ref := args at: 'ref' ifAbsent: [ nil ].
	ref isInteger ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'lifecycle.closeActor needs a ref: the Integer handle lifecycle.actors answered' ].
	self takeSharedActors.
	entry := actors detect: [ :each | (each at: 1) = ref ] ifNone: [ nil ].
	entry isNil ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no actor kept under ref ', ref printString, ': this session never kept it, or dropped it as the oldest of ', self class keptActorsLimit printString ].
	control := entry at: 3.
	state := (entry at: 2) state.
	reason := self closeRefusalFor: control role: 'kept' state: state.
	reason isNil ifFalse: [
		^ self
			replyClosedRefused: id
			reason: (state == #accepting ifTrue: [ 'OwnershipError' ] ifFalse: [ 'ActorUnavailable' ])
			text: reason ].
	[ control close ] on: OwnershipError do: [ :error | ^ self replyClosedRefused: id reason: 'OwnershipError' text: (self failureText: error) ].
	self reply: id result: (Dictionary new
		at: 'ref' put: ref;
		at: 'state' put: control state asString;
		yourself)
]

{ #category : #'operations - actors' }
ToolSession >> replyClosedRefused: id reason: aReason text: aText [
	"lifecycle.closeActor's refusal: refused { reason, text }, nothing closed."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'refused';
		at: 'reason' put: aReason;
		at: 'text' put: aText;
		yourself)
]

{ #category : #operations }
ToolSession >> evaluateSource: aString [
	"The value of the Smalltalk expression in aString, through the kernel's compiler bridge."
	^ Compiler evaluate: aString
]

{ #category : #operations }
ToolSession class >> shownIntegerDigits [
	"An Integer with more digits than this is told by how many it has (shownTextOf:)."
	^ 100000
]

{ #category : #operations }
ToolSession >> shownTextOf: anObject [
	"What a tool shows for the value anObject: its printString; but an Integer of more than shownIntegerDigits digits is told by how many digits it has, worked out from its bits. To print it would take seconds to hours, in long divisions that no cancellation interrupts, for a text that nobody reads. An Integer that another object prints within its own text is printed as it is."
	| digits |
	(Behavior classOf: anObject) == LargeInteger ifFalse: [ ^ anObject printString ].
	digits := self decimalDigitsOf: anObject.
	digits > self class shownIntegerDigits ifFalse: [ ^ anObject printString ].
	^ (anObject < 0 ifTrue: [ 'a negative Integer of about ' ] ifFalse: [ 'an Integer of about ' ]) , (self inThousands: digits) , ' digits'
]

{ #category : #operations }
ToolSession >> decimalDigitsOf: aLargeInteger [
	"About how many decimal digits aLargeInteger has, from the length of its bytes, two's complement with the most significant last: as many as it has or one fewer."
	| top bits |
	top := aLargeInteger basicAt: aLargeInteger basicSize.
	bits := (aLargeInteger basicSize - 1) * 8 + (aLargeInteger < 0 ifTrue: [ 255 - top ] ifFalse: [ top ]) highBit.
	^ (bits - 1) * 30102999566398119521 // 100000000000000000000 + 1
]

{ #category : #operations }
ToolSession >> inThousands: aNaturalNumber [
	"Its digits with a comma before every three of them: 7,224,719,896."
	| digits |
	digits := aNaturalNumber printString.
	^ String streamContents: [ :out |
		digits doWithIndex: [ :digit :index |
			(index > 1 and: [ (digits size - index + 1) \\ 3 = 0 ]) ifTrue: [ out nextPut: $, ].
			out nextPut: digit ] ]
]

{ #category : #operations }
ToolSession >> describe: anObject [
	"eval.evaluate's answer for the value anObject, its print string whole (describe:printLimit:)."
	^ self describe: anObject printLimit: nil
]

{ #category : #operations }
ToolSession >> describe: anObject printLimit: aLimitOrNil [
	"eval.evaluate's answer for the value anObject: its printString and class name and, for a value with state to inspect, its handle among the inspected objects under object (ADR-021 D.3; handleFor:) — kept only once the printString is computed, so an evaluation that fails keeps nothing. With aLimitOrNil (since slice WS-MC1a; ADR-035 E.6) a longer print string is cut at that many characters and ends with a mark saying how many were cut, and printStringSize gives its whole size."
	| printed result |
	"Since slice WS-MV6 (the audit's groups 4 and 5) the print string crosses back as a String
	told by its class, never as what printString answered: an object of a program's own class ran
	its methods in the JSON writer outside the evaluation, and in the processes the reply reached."
	printed := SystemChange plainText: (self shownTextOf: anObject) what: 'the result''s printString'.
	result := Dictionary new
		at: 'printString' put: printed;
		at: 'className' put: (Behavior nameOf: (Behavior classOf: anObject)) asString;
		yourself.
	(aLimitOrNil notNil and: [ printed size > aLimitOrNil ]) ifTrue: [
		result
			at: 'printString' put: (printed copyFrom: 1 to: aLimitOrNil), '… (', (printed size - aLimitOrNil) printString, ' more characters cut)';
			at: 'printStringSize' put: printed size ].
	(self handleFor: anObject) ifNotNil: [ :handle | result at: 'object' put: handle ].
	^ result
]

{ #category : #'operations - browsing' }
ToolSession >> stringArgument: aKey of: args [
	"The String under aKey in args, or nil when it is missing or not a string."
	| value |
	value := args at: aKey ifAbsent: [ nil ].
	^ (value isKindOf: String) ifTrue: [ value ] ifFalse: [ nil ]
]

{ #category : #'operations - browsing' }
ToolSession >> unpackagedName [
	"The package name the browser shows for classes declared at run time, which belong to no package."
	^ '(unpackaged)'
]

{ #category : #'operations - browsing' }
ToolSession >> packageNameOf: aClass [
	^ (Behavior packageOf: aClass) ifNil: [ self unpackagedName ] ifNotNil: [ :symbol | symbol asString ]
]

{ #category : #'operations - browsing' }
ToolSession >> classNamed: aString [
	"The class (instance side) named aString, or nil: the class bound to the name, failing that the first class of that name the image links — a class declared at run time and never bound, or a retired version —, as Smalltalk classNamed: finds it. Since slice WS-K76 (the size audit's F17) through Smalltalk linkedClassNamed:, a search of the runtime's sorted list of the linked classes, where the session walked every class (linkedClasses, the same order)."
	| name bound |
	name := aString asSymbol.
	bound := self boundClassNamed: name.
	bound ~~ nil ifTrue: [ ^ bound ].
	"linkedClasses begins with Object, which linkedClassNamed: (allSubclassesOf:) leaves out."
	(Behavior nameOf: Object) == name ifTrue: [ ^ Object ].
	^ Smalltalk linkedClassNamed: name
]

{ #category : #'operations - browsing' }
ToolSession >> classNamed: aString identityHash: anIntegerOrNil [
	"The class named aString — the one classNamed: finds, the class bound to the name, without anIntegerOrNil; with it, the linked class of that name whose identity hash it is: a retired version, which its name no longer finds (ADR-021 C.5, section 28.6.6; slice WS-E8.2), as code.classes lists it — or nil."
	| name |
	anIntegerOrNil isNil ifTrue: [ ^ self classNamed: aString ].
	name := aString asSymbol.
	^ self linkedClasses detect: [ :each | each identityHash = anIntegerOrNil and: [ (Behavior nameOf: each) == name ] ] ifNone: [ nil ]
]

{ #category : #'operations - browsing' }
ToolSession >> linkedClasses [
	"Every class the image links (not the metaclasses) — Object and all its subclasses, a class declared at run time and a retired version among them —, depth first as Object withAllSubclasses lists them, in an OrderedCollection: Smalltalk allClasses without its sort by name and with one allocation a class (the subclasses Array), where allClasses makes many — the browser's operations sort what they answer, and under a debug build's collector stress (MANYTALK_GC_STRESS) every allocation costs a collection's share (slice WS-E8.2)."
	| all |
	all := OrderedCollection new: 1024.
	self addClass: Object withSubclassesTo: all.
	^ all
]

{ #category : #'operations - browsing' }
ToolSession >> addClass: aClass withSubclassesTo: aCollection [
	"Add aClass and, depth first, its subclasses to aCollection (linkedClasses); the loop is inlined, so no block is made a class."
	| subclasses |
	aCollection add: aClass.
	subclasses := Behavior subclassesOf: aClass.
	1 to: subclasses size do: [ :index | self addClass: (subclasses at: index) withSubclassesTo: aCollection ]
]

{ #category : #'operations - browsing' }
ToolSession >> packageSymbolOf: aPackageName [
	"The Symbol ClassDescription >> package answers for the classes of the package the browser names aPackageName, a String: nil for (unpackaged), the classes declared at run time."
	^ aPackageName = self unpackagedName ifTrue: [ nil ] ifFalse: [ aPackageName asSymbol ]
]

{ #category : #'operations - browsing' }
ToolSession >> boundClassNamed: aNameOrNil [
	"The class bound to the name in Smalltalk, or nil (none, or a global that is no class): the class a header of that name edits (PackageManager's rule; a retired version is never the target of a class change)."
	| value |
	aNameOrNil isNil ifTrue: [ ^ nil ].
	value := Smalltalk at: aNameOrNil asSymbol ifAbsent: [ nil ].
	^ (value ~~ nil and: [ (Behavior isClass: value) ]) ifTrue: [ value ] ifFalse: [ nil ]
]

{ #category : #'operations - browsing' }
ToolSession >> versionOf: aClass [
	"The class's number among the versions of its name (PackageManager versionOf:, a request; ADR-021 C.5): 1 for a class the image was built with or first defined; 1 too when the request cannot be asked (inside a transaction)."
	^ [ PackageManager versionOf: aClass ] on: Error do: [ :error | error return: 1 ]
]

{ #category : #'operations - browsing' }
ToolSession >> registeredPackageNames [
	"The names of the packages PackageManager's registry holds, as Strings (a request; ADR-021 C.6): the packages the image was built from and those defined at run time, one without a class among them; none when the request cannot be asked."
	^ [ (PackageManager packageNames collect: [ :each | each asString ]) asArray ] on: Error do: [ :error | error return: #() ]
]

{ #category : #'operations - browsing' }
ToolSession >> isListedPackage: aPackageName in: aCensus [
	"Whether the browser lists the package aPackageName, whose { held. live. retired } aCensus is (classesOfPackageNamed:; slice WS-E8.2, since slice WS-K46 from PackageManager's retired index): (unpackaged) while a class is declared at run time; any other package while a class of it is bound to its name or PackageManager's registry holds it — a package defined at run time without a class yet is listed, and a package removed with its classes, which stay linked as retired classes, is not."
	aPackageName = self unpackagedName ifTrue: [ ^ (aCensus at: 2) notEmpty or: [ (aCensus at: 3) notEmpty ] ].
	^ (aCensus at: 2) notEmpty or: [ (aCensus at: 1) == true ]
]

{ #category : #'operations - browsing' }
ToolSession >> classesOfPackageNamed: aPackageName [
	"The package's { held. live. retired } as PackageManager classesOfPackage: answers it (a request; slice WS-K46, ADR-021 C.5's amendment): whether the registry holds it, its classes bound to their names as { class. version }, and its retired versions' rows { class. name. superclass. kind. category. version. identityHash }, which the manager read once, when it retired each or at the package's first listing after a walk — so that a listing visits no retired version. When the request cannot be asked (inside a transaction) the same is read by a walk of the linked classes (linkedClasses), every version 1 and the package held by nobody, as the requests' fallbacks answered before."
	| symbol |
	symbol := self packageSymbolOf: aPackageName.
	^ [ PackageManager classesOfPackage: symbol ] on: Error do: [ :error |
		| classes |
		classes := self linkedClasses select: [ :each | (Behavior packageOf: each) == symbol ].
		error return: {
			false.
			((classes reject: [ :each | self isRetiredClass: each ]) collect: [ :each | { each. 1 } ]) asArray.
			((classes select: [ :each | self isRetiredClass: each ]) collect: [ :each | PackageManager retiredRowOf: each version: 1 ]) asArray } ]
]

{ #category : #'operations - browsing' }
ToolSession >> superclassOf: aBehavior then: aBlock else: anObject [
	"aBlock's value with aBehavior's superclass, anObject for the root (Behavior superclassOf:; the review of slice WS-K44, M1): the superclass told from nil by identity, never by a message to it — ifNil: and isNil are messages its class side may override."
	| superclass |
	superclass := Behavior superclassOf: aBehavior.
	^ superclass == nil ifTrue: [ anObject ] ifFalse: [ aBlock value: superclass ]
]

{ #category : #'operations - browsing' }
ToolSession >> kindOf: aClass [
	"identity, value (a concrete value class with a descriptor) or abstract (a value class without one)."
	(Behavior isValueClass: aClass) ifFalse: [ ^ 'identity' ].
	^ (Behavior valueDescriptorOf: aClass) isNil ifTrue: [ 'abstract' ] ifFalse: [ 'value' ]
]

{ #category : #'operations - browsing' }
ToolSession >> packages [
	"code.packages without a page: every package (packagesPage:)."
	^ self packagesPage: nil
]

{ #category : #'operations - browsing' }
ToolSession >> packages: args id: id [
	"code.packages { from?, limit? }: every package, or with one of the two a page of them (page:of:under:entries:), which the mcp endpoint asks for."
	| page |
	(self asksForAPage: args) ifFalse: [ ^ self reply: id result: self packages ].
	page := self pageArgumentsOf: args id: id.
	page isNil ifFalse: [ self reply: id result: (self packagesPage: page) ]
]

{ #category : #'operations - browsing' }
ToolSession >> asksForAPage: args [
	^ (args includesKey: 'from') or: [ args includesKey: 'limit' ]
]

{ #category : #'operations - browsing' }
ToolSession >> page: aPageOrNil of: sortedRows under: aKey entries: aBlock [
	"The entries that aBlock makes of sortedRows: of all, an Array, where aPageOrNil is nil, as the browser asks; else of the page { from. limit } alone, under aKey in a Dictionary with total, from and limit, so
	that a list of thousands costs what is read of it."
	| from |
	aPageOrNil isNil ifTrue: [ ^ sortedRows collect: aBlock ].
	from := aPageOrNil at: 1.
	^ Dictionary new
		at: 'total' put: sortedRows size;
		at: 'from' put: from;
		at: 'limit' put: (aPageOrNil at: 2);
		at: aKey put: (from > sortedRows size
			ifTrue: [ #() ]
			ifFalse: [ (sortedRows copyFrom: from to: (from + (aPageOrNil at: 2) - 1 min: sortedRows size)) collect: aBlock ]) asArray;
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> packagesPage: aPageOrNil [
	"code.packages: every package with its number of classes, sorted by name — the packages of the classes the image links, a retired version among them (ADR-021 C.5), the classes declared at run time under (unpackaged), and since slice WS-E8.2 every package PackageManager's registry holds, one defined at run time without a class yet among them (ADR-021 C.6); a package with neither a record nor a class bound to its name — one removed with its classes, which stay linked, retired — is not listed. Since slice WS-K46 counted from PackageManager packageCensus (packageCensus): its live classes from the global table, its retired versions from the retired index, so that no retired version is visited. Since slice WS-K45 under a project each entry also says whether it is a package of the kernel (kernel, isKernelPackage:among:), whose record the page's Edit package… is disabled for."
	| rows application |
	rows := OrderedCollection new.
	self packageCensus do: [ :each |
		| count |
		count := (each at: 2) + (each at: 3).
		((each at: 4) == true or: [ (each at: 2) > 0 or: [ (each at: 1) == nil and: [ count > 0 ] ] ]) ifTrue: [
			rows add: (Array
				with: ((each at: 1) == nil ifTrue: [ self unpackagedName ] ifFalse: [ (each at: 1) asString ])
				with: count) ] ].
	application := self applicationPackages ifNotNil: [ :names | names asSet ].
	^ self page: aPageOrNil of: (rows asArray sorted: [ :a :b | (a at: 1) <= (b at: 1) ]) under: 'packages' entries:
		[ :row | | entry |
			entry := Dictionary new at: 'name' put: (row at: 1); at: 'classes' put: (row at: 2); yourself.
			"Since slice WS-K45 under a project: whether the package is the kernel's, whose record the page's Edit package… does not offer to change (B.5)."
			application isNil ifFalse: [ entry at: 'kernel' put: (self isKernelPackage: (row at: 1) among: application) ].
			entry ]
]

{ #category : #'operations - browsing' }
ToolSession >> packageCensus [
	"PackageManager packageCensus, { package. live. retired. held } a package (a request; slice WS-K46); when the request cannot be asked (inside a transaction), the same read by a walk of the linked classes (linkedClasses), no package held."
	^ [ PackageManager packageCensus ] on: Error do: [ :error |
		| counts |
		counts := IdentityDictionary new.
		self linkedClasses do: [ :class |
			| package pair |
			package := Behavior packageOf: class.
			pair := counts at: package ifAbsent: [ counts at: package put: (Array with: 0 with: 0) ].
			(self isRetiredClass: class)
				ifTrue: [ pair at: 2 put: (pair at: 2) + 1 ]
				ifFalse: [ pair at: 1 put: (pair at: 1) + 1 ] ].
		error return: (counts keys asArray collect: [ :key | { key. (counts at: key) at: 1. (counts at: key) at: 2. false } ]) ]
]

{ #category : #'operations - browsing' }
ToolSession >> classes: args id: id [
	"code.classes { package, from?, limit? }: the classes of one package, or with one of the two a page of them (page:of:under:entries:), sorted by name — under one name the class bound to it first, then its retired versions, the latest first —, each { name, superclass, kind, category, retired, version } (classEntry:version:, retiredEntryOf:); [] for a package PackageManager's registry holds without a class (slice WS-E8.2), notFound for a package the browser does not list (isListedPackage:in:). Since slice WS-K46 (ADR-021 C.5's amendment) the classes come from PackageManager's retired index (classesOfPackageNamed:): the live ones are read, the retired versions' entries made from the rows the manager read once, so that a listing reads the package's live classes alone, after the manager's walk of the global table (every bound name, none a retired version), however many retired versions it has, and asks no version of the manager class by class."
	| package page census live retired rows |
	package := self stringArgument: 'package' of: args.
	package isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.classes needs a package string' ].
	page := (self asksForAPage: args) ifTrue: [ self pageArgumentsOf: args id: id ] ifFalse: [ nil ].
	(page isNil and: [ self asksForAPage: args ]) ifTrue: [ ^ self ].
	census := self classesOfPackageNamed: package.
	(self isListedPackage: package in: census) ifFalse: [ ^ self replyError: id tag: 'notFound' text: 'no package named ', package ].
	live := census at: 2.
	retired := census at: 3.
	rows := OrderedCollection new: live size + retired size.
	live do: [ :row | rows add: (Dictionary new at: 'name' put: (Behavior nameOf: (row at: 1)) asString; at: 'retired' put: false; at: 'version' put: (row at: 2); at: 'row' put: row; yourself) ].
	retired do: [ :row | rows add: (Dictionary new at: 'name' put: (row at: 2) asString; at: 'retired' put: true; at: 'version' put: (row at: 6); at: 'row' put: row; yourself) ].
	self reply: id result: (self page: page of: (rows asArray sorted: [ :a :b | self entry: a precedes: b ]) under: 'classes' entries: [ :each |
		(each at: 'retired') ifTrue: [ self retiredEntryOf: (each at: 'row') ] ifFalse: [ self classEntry: ((each at: 'row') at: 1) version: (each at: 'version') ] ])
]

{ #category : #'operations - browsing' }
ToolSession >> classEntry: aClass version: anInteger [
	"One class of code.classes bound to its name: { name, superclass, kind, category } (classSummary:) and, since slice WS-E8.2 (ADR-021 C.5, section 28.6.6), retired false and version, its number among the versions of its name, anInteger as PackageManager classesOfPackage: answered it. Since slice WS-E10.1 superclassPackage, the package the browser lists the superclass under (packageNameOf:; null without a superclass), so that the classes pane's hierarchy can show a superclass of another package where it places that package's subclasses — an additive key, which an older page ignores."
	^ (self classSummary: aClass)
		at: 'retired' put: false;
		at: 'version' put: anInteger;
		at: 'superclassPackage' put: (self superclassOf: aClass then: [ :superclass | self packageNameOf: superclass ] else: nil);
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> retiredEntryOf: aRow [
	"One retired version of code.classes (ADR-021 C.5, section 28.6.6; since slice WS-K46 from its row in PackageManager's retired index, { class. name. superclass. kind. category. version. identityHash }, read once by the manager, never from the class here): classEntry:version:'s keys, retired true, and identityHash, under which code.class, code.protocols and code.source address it, its name finding another class or none; the superclass's name and package are read from the superclass."
	| superclass category |
	superclass := aRow at: 3.
	category := aRow at: 5.
	^ Dictionary new
		at: 'name' put: (aRow at: 2) asString;
		at: 'superclass' put: (superclass == nil ifTrue: [ nil ] ifFalse: [ (Behavior nameOf: superclass) asString ]);
		at: 'kind' put: (aRow at: 4) asString;
		at: 'category' put: (category == nil ifTrue: [ nil ] ifFalse: [ category asString ]);
		at: 'retired' put: true;
		at: 'version' put: (aRow at: 6);
		at: 'superclassPackage' put: (superclass == nil ifTrue: [ nil ] ifFalse: [ self packageNameOf: superclass ]);
		at: 'identityHash' put: (aRow at: 7);
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> entry: anEntry precedes: anotherEntry [
	"code.classes' order: by name, and under one name the class bound to it first, then the retired ones, the latest version first."
	| name other |
	name := anEntry at: 'name'.
	other := anotherEntry at: 'name'.
	name = other ifFalse: [ ^ name < other ].
	(anEntry at: 'retired') = (anotherEntry at: 'retired') ifFalse: [ ^ (anEntry at: 'retired') not ].
	^ (anEntry at: 'version') >= (anotherEntry at: 'version')
]

{ #category : #'operations - browsing' }
ToolSession >> classSummary: aClass [
	^ Dictionary new
		at: 'name' put: (Behavior nameOf: aClass) asString;
		at: 'superclass' put: (self superclassOf: aClass then: [ :superclass | (Behavior nameOf: superclass) asString ] else: nil);
		at: 'kind' put: (self kindOf: aClass);
		at: 'category' put: ((Behavior categoryOf: aClass) ifNil: [ nil ] ifNotNil: [ :category | category asString ]);
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> classDescription: args id: id [
	"code.class { name, identityHash? }: everything the browser shows about one class — the class bound to the name, or with identityHash the retired version code.classes listed under it (classNamed:identityHash:; slice WS-E8.2)."
	| name hash class |
	name := self stringArgument: 'name' of: args.
	name isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.class needs a name string' ].
	hash := args at: 'identityHash' ifAbsent: [ nil ].
	(hash isNil or: [ hash isInteger ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'identityHash must be an integer: the one code.classes answers for a retired class' ].
	class := self classNamed: name identityHash: hash.
	class == nil ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no class named ', name, (hash isNil ifTrue: [ '' ] ifFalse: [ ' with the identity hash ', hash printString ]) ].
	self reply: id result: (self describeClass: class)
]

{ #category : #'operations - browsing' }
ToolSession >> describeClass: aClass [
	"code.class's answer: the summary, the package, the comment, the variables, the header (definitionOf:), the value class's descriptor or the exception's schema, and since slice WS-E8.2 retired, version and, for a retired class, identityHash (ADR-021 C.5: code.class shows the version and whether it is retired); since slice WS-MV2, for a class bound to its name, state — its deciding parts as PackageManager's turn compares them (classStateOf:), the class pane's base with the comment."
	| result |
	result := self classSummary: aClass.
	result
		at: 'package' put: (self packageNameOf: aClass);
		at: 'comment' put: (Behavior commentOf: aClass);
		at: 'instanceVariableNames' put: ((Behavior instanceVariableNamesOf: aClass) collect: [ :each | each asString ]);
		at: 'classVariableNames' put: ((Behavior classVariableNamesOf: aClass) collect: [ :each | each asString ]);
		at: 'classInstanceVariableNames' put: ((Behavior instanceVariableNamesOf: (Behavior classOf: aClass)) collect: [ :each | each asString ]);
		at: 'definition' put: (self definitionOf: aClass);
		at: 'retired' put: (self isRetiredClass: aClass);
		at: 'version' put: (self versionOf: aClass).
	(self isRetiredClass: aClass)
		ifTrue: [ result at: 'identityHash' put: aClass identityHash ]
		ifFalse: [ result at: 'state' put: (self classStateOf: aClass) ].
	(Behavior isValueClass: aClass) ifTrue: [
		(Behavior valueDescriptorOf: aClass) ifNotNil: [ :descriptor | self describeValue: descriptor into: result ] ].
	(ExceptionEscapeSchema for: aClass) ifNotNil: [ :schema |
		result at: 'escapeSchema' put: (self describeSchema: schema) ].
	^ result
]

{ #category : #'operations - browsing' }
ToolSession >> describeValue: aDescriptor into: aDictionary [
	"The value-descriptor keys of code.class: fields, equalityKey, constraints (field -> constraint, declared ones only) and domain (the privileged domain name or nominal)."
	| constraints |
	constraints := Dictionary new.
	aDescriptor fieldNames with: aDescriptor constraints do: [ :field :constraint |
		constraint isNil ifFalse: [ constraints at: field asString put: constraint asString ] ].
	aDictionary
		at: 'fields' put: (aDescriptor fieldNames collect: [ :each | each asString ]);
		at: 'equalityKey' put: (aDescriptor equalityKeyNames collect: [ :each | each asString ]);
		at: 'constraints' put: constraints;
		at: 'domain' put: (aDescriptor domain isSymbol ifTrue: [ aDescriptor domain asString ] ifFalse: [ 'nominal' ])
]

{ #category : #'operations - browsing' }
ToolSession >> describeSchema: aSchema [
	"The escapeSchema summary of code.class: tag, delivery, version, fields (field -> representation kind), omissions (field -> default printString), causalLimit, resumption (a kind, or nil) and summary (field -> alternative)."
	| fields omissions summary |
	fields := Dictionary new.
	aSchema fields do: [ :pair | fields at: (pair at: 1) asString put: (pair at: 2) asString ].
	omissions := Dictionary new.
	aSchema omissions do: [ :pair | omissions at: (pair at: 1) asString put: (pair at: 2) printString ].
	summary := Dictionary new.
	aSchema summary do: [ :pair | summary at: (pair at: 1) asString put: (pair at: 2) asString ].
	^ Dictionary new
		at: 'tag' put: aSchema tagName asString;
		at: 'delivery' put: (aSchema delivery ifNil: [ nil ] ifNotNil: [ :delivery | delivery asString ]);
		at: 'version' put: aSchema version;
		at: 'fields' put: fields;
		at: 'omissions' put: omissions;
		at: 'causalLimit' put: aSchema causalLimit;
		at: 'resumption' put: (aSchema resumption ifNil: [ nil ] ifNotNil: [ :kind | kind asString ]);
		at: 'summary' put: summary;
		yourself
]

{ #category : #'operations - browsing' }
ToolSession >> definitionOf: aClass [
	"The class header definitionOf:extras: renders from the image alone."
	^ self definitionOf: aClass extras: nil
]

{ #category : #'operations - browsing' }
ToolSession >> definitionOf: aClass extras: aDictionaryOrNil [
	"A Tonel-style class header for display and for code.export (the corpus's file form, which mt-syntax's reader and the in-image ClassDefinitionReader read back, ADR-021 B.4's headers leg): #type, #instVars for an identity class only — a value class declares #fields, not #instVars (its slots are its fields) —, the class-side lists with each entry's form and rule (classSideEntriesOf:names:, slice WS-B6.3), the value keys and a value class's #type, the escape schema, the class's own export projection (slice WS-B6.3), #exportDescriber, the category. #type is what Behavior >> instanceShape answers (typeOf:extras:, slice WS-E8.4) — #variableByte, #variableWord, #weak, #immediate, #compiledMethod; nothing for pointers, which a header writes #normal or #variable and no reflection tells apart —, unless aDictionaryOrNil — the #type and #exportDescriber of the class's file, which the sources writer reads under manytalk serve --sources-dir — names it; #exportDescriber only from aDictionaryOrNil, the image keeping no describer (ADR-016 section 4: read and kept as data, never run)."
	| out type |
	out := StringBuilder new.
	type := self typeOf: aClass extras: aDictionaryOrNil.
	out nextPutAll: 'Class {'; lf; tab; nextPutAll: '#name : #'; nextPutAll: (Behavior nameOf: aClass) asString; nextPut: $,; lf.
	out tab; nextPutAll: '#superclass : '.
	out nextPutAll: (self superclassOf: aClass then: [ :superclass | '#', (Behavior nameOf: superclass) asString ] else: 'nil').
	((Behavior isValueClass: aClass) not and: [ type notNil ]) ifTrue: [ out nextPut: $,; lf; tab; nextPutAll: '#type : #'; nextPutAll: type asString ].
	(Behavior isValueClass: aClass) ifFalse: [ self listKey: '#instVars' values: (Behavior instanceVariableNamesOf: aClass) quoted: true on: out ].
	self listKey: '#classVars' values: (self classSideEntriesOf: aClass names: (Behavior classVariableNamesOf: aClass)) quoted: true on: out.
	self listKey: '#classInstVars' values: (self classSideEntriesOf: aClass names: (Behavior instanceVariableNamesOf: (Behavior classOf: aClass))) quoted: true on: out.
	(Behavior isValueClass: aClass) ifTrue: [ self valueKeysOf: aClass on: out ].
	((Behavior isValueClass: aClass) and: [ type notNil ]) ifTrue: [ out nextPut: $,; lf; tab; nextPutAll: '#type : #'; nextPutAll: type asString ].
	(ExceptionEscapeSchema for: aClass) ifNotNil: [ :schema | self schemaKeysOf: schema on: out ].
	(ExportProjection for: aClass) ifNotNil: [ :projection | projection kernel isNil ifTrue: [ self projectionKeysOf: projection on: out ] ].
	(aDictionaryOrNil isNil ifTrue: [ nil ] ifFalse: [ aDictionaryOrNil at: 'exportDescriber' ifAbsent: [ nil ] ])
		ifNotNil: [ :describer | out nextPut: $,; lf; tab; nextPutAll: '#exportDescriber : #'; nextPutAll: describer asString ].
	(Behavior categoryOf: aClass) ifNotNil: [ :category |
		out nextPut: $,; lf; tab; nextPutAll: '#category : '; nextPutAll: category asString printString ].
	out lf; nextPutAll: '}'.
	^ out contents
]

{ #category : #'operations - browsing' }
ToolSession >> typeOf: aClass extras: aDictionaryOrNil [
	"The #type a header of aClass declares, a Symbol in the corpus's spelling, or nil for none: the extras' (the class's file's) when they name one the image's shape agrees with — a pointers shape for #normal and #variable, the same word otherwise —, else from Behavior >> instanceShape: #variableByte for bytes, #variableWord for words, #weak, #immediate and #compiledMethod as they are, nothing for pointers."
	| shape declared |
	shape := Behavior instanceShapeOf: aClass.
	declared := aDictionaryOrNil isNil ifTrue: [ nil ] ifFalse: [ aDictionaryOrNil at: 'type' ifAbsent: [ nil ] ].
	declared notNil ifTrue: [
		((#(#normal #variable) includes: declared) and: [ shape == #pointers ]) ifTrue: [ ^ declared == #normal ifTrue: [ nil ] ifFalse: [ declared ] ].
		(self typeOfShape: shape) = declared ifTrue: [ ^ declared ] ].
	^ self typeOfShape: shape
]

{ #category : #'operations - browsing' }
ToolSession >> typeOfShape: aShape [
	"The #type word of an instance shape Behavior >> instanceShape answers, in the corpus's spelling, or nil for pointers; #ephemeron since slice WS-W2.2 (ADR-023 D.1)."
	aShape == #bytes ifTrue: [ ^ #variableByte ].
	aShape == #words ifTrue: [ ^ #variableWord ].
	(#(#weak #ephemeron #immediate #compiledMethod) includes: aShape) ifTrue: [ ^ aShape ].
	^ nil
]

{ #category : #'operations - browsing' }
ToolSession >> classSideEntriesOf: aClass names: aCollection [
	"The header entries of the class-side variables aCollection names, as the class declares them (ADR-014 §2, ADR-021 F.1; slice WS-B6.3): the form the class side's declarations record gives the name (Class >> classSideDeclarations) — var, local, dynamic, once — before it, and for local, dynamic and once the rule the class's generated initializeDeclaredBindings binds the facility from after := (declaredRulesOf:); a constant is its name alone."
	| forms rules |
	forms := Behavior classSideDeclarationsOf: aClass.
	rules := self declaredRulesOf: aClass.
	^ aCollection asArray collect: [ :each |
		| name pair rule |
		name := each asSymbol.
		pair := forms detect: [ :entry | (entry at: 1) == name ] ifNone: [ nil ].
		rule := rules at: name ifAbsent: [ nil ].
		(pair isNil ifTrue: [ '' ] ifFalse: [ (pair at: 2) asString , ' ' ]) , name asString , (rule isNil ifTrue: [ '' ] ifFalse: [ ' := ' , rule ]) ]
]

{ #category : #'operations - browsing' }
ToolSession >> declaredRulesOf: aClass [
	"name -> rule text of every class-side binding the class's generated class-side initializeDeclaredBindings binds (ADR-021 F.1; mt_boot::plan::declared_bindings_source): `N := ProcessLocal fresh: [ ... ] asSafeCallable` and `N := WriteOnce rule: [ ... ] asSafeCallable` give the block, `N := ProcessLocal default: value` and `N := DynamicBinding default: value` the value — the header's rule as written, a default of nil none (local N and local N := nil bind the same facility). Empty for a class without the method or its source."
	| rules method node |
	rules := Dictionary new.
	method := Behavior methodOf: (Behavior classOf: aClass) at: #initializeDeclaredBindings.
	(method isNil or: [ method sourceCode isNil ]) ifTrue: [ ^ rules ].
	node := [ Parser parseMethod: method sourceCode ] on: Error do: [ :error | error return: nil ].
	node isNil ifTrue: [ ^ rules ].
	node statements do: [ :statement |
		(statement isAssignmentNode and: [ statement value isSendNode and: [ statement value arguments size = 1 ] ]) ifTrue: [
			| argument rule |
			argument := statement value arguments first.
			rule := (argument isSendNode and: [ argument selector == #asSafeCallable ]) ifTrue: [ argument receiver ] ifFalse: [ argument ].
			(rule isLiteralNode and: [ rule kind == #nil ]) ifFalse: [
				rules at: statement variable name put: (Scanner textOf: method sourceCode from: rule start to: rule end) ] ] ].
	^ rules
]

{ #category : #'operations - browsing' }
ToolSession >> projectionKeysOf: aProjection on: out [
	"The #exportProjection line of a class that declares its own export projection (ADR-016 §3; slice WS-B6.3): the described fields with their kinds, then the declared limits."
	out nextPut: $,; lf; tab; nextPutAll: '#exportProjection : { #fields : { '.
	aProjection fields
		do: [ :pair | out nextPutAll: '#'; nextPutAll: (pair at: 1) asString; nextPutAll: ' : #'; nextPutAll: (pair at: 2) asString ]
		separatedBy: [ out nextPutAll: ', ' ].
	out nextPutAll: ' }'.
	aProjection limits isEmpty ifFalse: [
		out nextPutAll: ', #limits : { '.
		aProjection limits
			do: [ :each | out nextPutAll: '#'; nextPutAll: each key asString; nextPutAll: ' : '; print: each value ]
			separatedBy: [ out nextPutAll: ', ' ].
		out nextPutAll: ' }' ].
	out nextPutAll: ' }'
]

{ #category : #'operations - browsing' }
ToolSession >> listKey: aKey values: aCollection quoted: aBoolean on: out [
	"Append a header line aKey : [ 'a', 'b' ] (quoted) or aKey : [ #a, #b ] to out when aCollection is not empty."
	aCollection isEmpty ifTrue: [ ^ self ].
	out nextPut: $,; lf; tab; nextPutAll: aKey; nextPutAll: ' : [ '.
	aCollection
		do: [ :each | out nextPutAll: (aBoolean ifTrue: [ each asString printString ] ifFalse: [ '#', each asString ]) ]
		separatedBy: [ out nextPutAll: ', ' ].
	out nextPutAll: ' ]'
]

{ #category : #'operations - browsing' }
ToolSession >> valueKeysOf: aClass on: out [
	"The #kind, #domain, #fields, #equalityKey and #constraints lines of a value class header. #fields and #constraints are the class's own: the inherited fields stand in its superclasses' headers. #equalityKey stands only when the key is not the default of section 1.7.1, every representation field in declaration order, the inherited ones first: a default written out would leave out the field that the class, or a superclass, gains later. It names inherited fields too, and is [ ] for a key without fields. An abstract value class has no descriptor: its fields and their constraints (Behavior fieldConstraintsOf:)."
	| descriptor |
	descriptor := Behavior valueDescriptorOf: aClass.
	out nextPut: $,; lf; tab; nextPutAll: '#kind : '; nextPutAll: (descriptor isNil ifTrue: [ '#abstract' ] ifFalse: [ '#value' ]).
	(descriptor notNil and: [ descriptor domain isSymbol ]) ifTrue: [ out nextPut: $,; lf; tab; nextPutAll: '#domain : #'; nextPutAll: descriptor domain asString ].
	self listKey: '#fields' values: (Behavior instanceVariableNamesOf: aClass) quoted: false on: out.
	(descriptor isNil or: [ descriptor equalityKeyNames asArray = descriptor fieldNames asArray ]) ifFalse: [
		descriptor equalityKeyNames isEmpty
			ifTrue: [ out nextPut: $,; lf; tab; nextPutAll: '#equalityKey : [ ]' ]
			ifFalse: [ self listKey: '#equalityKey' values: descriptor equalityKeyNames quoted: false on: out ] ].
	self constraintsKeyOf: aClass on: out
]

{ #category : #'operations - browsing' }
ToolSession >> constraintsKeyOf: aClass on: out [
	"The #constraints line of a value class header: the constraints of the fields aClass declares, in layout order; nothing when none is constrained."
	| constraints own constrained |
	constraints := Behavior fieldConstraintsOf: aClass.
	constraints isNil ifTrue: [ ^ self ].
	own := (Behavior instanceVariableNamesOf: aClass) collect: [ :each | each asSymbol ].
	constrained := OrderedCollection new.
	(Behavior allInstanceVariableNamesOf: aClass) with: constraints do: [ :field :constraint |
		(constraint isNil not and: [ own includes: field asSymbol ]) ifTrue: [ constrained add: field -> constraint ] ].
	constrained isEmpty ifTrue: [ ^ self ].
	out nextPut: $,; lf; tab; nextPutAll: '#constraints : { '.
	constrained
		do: [ :each | out nextPutAll: '#'; nextPutAll: each key asString; nextPutAll: ' : #'; nextPutAll: each value asString ]
		separatedBy: [ out nextPutAll: ', ' ].
	out nextPutAll: ' }'
]

{ #category : #'operations - browsing' }
ToolSession >> schemaKeysOf: aSchema on: out [
	"The #escapeSchema line of an exception class header."
	out nextPut: $,; lf; tab; nextPutAll: '#escapeSchema : { #tag : #'; nextPutAll: aSchema tagName asString.
	aSchema delivery ifNotNil: [ :delivery | out nextPutAll: ', #delivery : #'; nextPutAll: delivery asString ].
	self symbolPairs: aSchema fields key: '#fields' on: out.
	aSchema omissions isEmpty ifFalse: [
		out nextPutAll: ', #omitting : { '.
		aSchema omissions
			do: [ :pair | out nextPutAll: '#'; nextPutAll: (pair at: 1) asString; nextPutAll: ' : '; nextPutAll: (pair at: 2) printString ]
			separatedBy: [ out nextPutAll: ', ' ].
		out nextPutAll: ' }' ].
	aSchema causalLimit ifNotNil: [ :limit | out nextPutAll: ', #causalLimit : '; print: limit ].
	aSchema resumption ifNotNil: [ :kind | out nextPutAll: ', #resumption : #'; nextPutAll: kind asString ].
	self symbolPairs: aSchema summary key: '#summary' on: out.
	out nextPutAll: ' }'
]

{ #category : #'operations - browsing' }
ToolSession >> symbolPairs: pairs key: aKey on: out [
	"The entry aKey of a schema that maps names to names; nothing when there are none."
	pairs isEmpty ifTrue: [ ^ self ].
	out nextPutAll: ', '; nextPutAll: aKey; nextPutAll: ' : { '.
	pairs
		do: [ :pair | out nextPutAll: '#'; nextPutAll: (pair at: 1) asString; nextPutAll: ' : #'; nextPutAll: (pair at: 2) asString ]
		separatedBy: [ out nextPutAll: ', ' ].
	out nextPutAll: ' }'
]

{ #category : #'operations - browsing' }
ToolSession >> behaviorFor: args id: id [
	"The class or metaclass named by the class and side arguments — with identityHash, the retired version code.classes listed under it (classNamed:identityHash:; slice WS-E8.2) — or nil after the matching error reply."
	| name side hash class |
	name := self stringArgument: 'class' of: args.
	side := args at: 'side' ifAbsent: [ 'instance' ].
	hash := args at: 'identityHash' ifAbsent: [ nil ].
	name isNil ifTrue: [
		self replyError: id tag: 'badRequest' text: 'code.protocols, code.source, code.save and code.removeMethod need a class string'.
		^ nil ].
	(side = 'instance' or: [ side = 'class' ]) ifFalse: [
		self replyError: id tag: 'badRequest' text: 'side must be instance or class'.
		^ nil ].
	(hash isNil or: [ hash isInteger ]) ifFalse: [
		self replyError: id tag: 'badRequest' text: 'identityHash must be an integer: the one code.classes answers for a retired class'.
		^ nil ].
	class := self classNamed: name identityHash: hash.
	class == nil ifTrue: [
		self replyError: id tag: 'notFound' text: 'no class named ', name.
		^ nil ].
	^ side = 'class' ifTrue: [ (Behavior classOf: class) ] ifFalse: [ class ]
]

{ #category : #'operations - browsing' }
ToolSession >> editableBehaviorFor: args id: id [
	"behaviorFor:id: for code.save and code.removeMethod, which change a class through PackageManager: the class bound to the name, never a retired version — one a request addresses by its identityHash, or a removed class its name still finds through the class enumeration (Smalltalk classNamed:), whose methods its instances run —, which is read-only: refused { reason: null, properties: [retired] } (slice WS-E8.2). nil after the matching error reply. ADR-021 C.5."
	| behavior |
	behavior := self behaviorFor: args id: id.
	behavior == nil ifTrue: [ ^ nil ].
	(self isRetiredClass: (Behavior instanceSideOf: behavior)) ifFalse: [ ^ behavior ].
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'refused';
		at: 'text' put: (Behavior nameOf: (Behavior instanceSideOf: behavior)) asString, ' version ', (self versionOf: (Behavior instanceSideOf: behavior)) printString, ' is retired — its name no longer finds it: a new version took it, or it was removed (section 28.6.6) —, so its methods are read-only: the browser edits the class bound to a name';
		at: 'reason' put: nil;
		at: 'properties' put: #('retired');
		yourself).
	^ nil
]

{ #category : #'operations - browsing' }
ToolSession >> protocols: args id: id [
	"code.protocols: the protocols of one side of a class with their selectors, both sorted. One walk over the methods, not one for each protocol."
	| behavior protocols |
	behavior := self behaviorFor: args id: id.
	behavior == nil ifTrue: [ ^ self ].
	protocols := Behavior selectorsByProtocolOf: behavior.
	self reply: id result: (protocols keys sorted collect: [ :name |
		Dictionary new at: 'name' put: name; at: 'selectors' put: (protocols at: name); yourself ])
]

{ #category : #'operations - browsing' }
ToolSession >> source: args id: id [
	"code.source: the source, category, primitive name and pragmas of one method, and the code-modification epoch at the read (read before the method, so that a change between the two makes a later save stale rather than fresh), which code.save takes back as its epoch for PackageManager's staleness check (ADR-021 C.2); since slice WS-MV2 retired, whether the class is a retired version — which a name finds when no class is bound to it any more: the browser takes such a method for a removed one —; and since slice WS-E8.2 generated, whether the method is the class side's initializeDeclaredBindings the class header generates (isGeneratedMethod:; ADR-021 F.1): derived, never saved or removed — the browser shows it read-only."
	| behavior selector epoch method |
	behavior := self behaviorFor: args id: id.
	behavior == nil ifTrue: [ ^ self ].
	selector := self stringArgument: 'selector' of: args.
	selector isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.source needs a selector string' ].
	epoch := RuntimeDiagnostics codeModificationEpoch.
	method := Behavior methodOf: behavior at: selector asSymbol.
	method isNil ifTrue: [ ^ self replyError: id tag: 'notFound' text: (Behavior nameOf: behavior) asString, ' does not define ', selector ].
	self reply: id result: (Dictionary new
		at: 'source' put: method sourceCode;
		at: 'category' put: (method category ifNil: [ nil ] ifNotNil: [ :category | category asString ]);
		at: 'primitive' put: (method primitiveName ifNil: [ nil ] ifNotNil: [ :name | name asString ]);
		at: 'pragmas' put: (method pragmas collect: [ :each | self describePragma: each ]);
		at: 'epoch' put: epoch;
		at: 'generated' put: (self isGeneratedMethod: method);
		at: 'retired' put: (self isRetiredClass: (Behavior instanceSideOf: behavior));
		yourself)
]

{ #category : #'operations - references' }
ToolSession >> implementors: args id: id [
	"code.implementors { selector, from?, limit? } (ADR-022 J row 7; slice WS-E9.1): the classes bound to their names whose instance side or class side defines the selector in its own method dictionary — PackageManager implementorsOf:, answered from the selector index the manager maintains at every installation and removal, exact when it answers —, sorted by class and side (the instance side first), as methodListOf:selector:operation:from:limit: renders them."
	self references: args id: id operation: #implementors
]

{ #category : #'operations - references' }
ToolSession >> senders: args id: id [
	"code.senders { selector, from?, limit? } (ADR-022 J row 7; slice WS-E9.1): the methods whose literal frame, or one of their blocks', holds the selector — PackageManager sendersOf:, every method of the index read in the manager's turn —, sorted by class, side and selector; a selector the compiler inlines or sends by sendSpecial is named as such (selectorKindOf:), its sends naming no literal."
	self references: args id: id operation: #senders
]

{ #category : #'operations - references' }
ToolSession >> references: args id: id operation: aSymbol [
	"code.implementors (aSymbol #implementors) or code.senders (#senders): the arguments checked — selector a non-empty String, from a positive Integer (1 when absent), limit a positive Integer up to methodListLimitMaximum (methodListLimit when absent) —, PackageManager asked in its turn (refused { reason, properties } when it cannot be: inside a transaction, TransactionEffectError), the answer paged."
	| selector page from limit entries |
	selector := self stringArgument: 'selector' of: args.
	(selector isNil or: [ selector isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.implementors and code.senders need a selector string' ].
	page := self pageArgumentsOf: args id: id.
	page isNil ifTrue: [ ^ self ].
	from := page at: 1.
	limit := page at: 2.
	entries := [ aSymbol == #senders
			ifTrue: [ PackageManager sendersOf: selector asSymbol ]
			ifFalse: [ PackageManager implementorsOf: selector asSymbol ] ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	self reply: id result: (self methodListOf: entries selector: selector asSymbol operation: aSymbol from: from limit: limit)
]

{ #category : #'operations - references' }
ToolSession >> methodListOf: entries selector: aSymbol operation: anOperation from: from limit: limit [
	"The answer of code.implementors and code.senders: { selector, kind, note, total, from, limit, methods } — kind and note as selectorKindOf: and selectorNoteOf:operation: name the selector, total how many methods the manager answered, methods at most limit of them from the 1-based position from on, each a row of methodRowOf:selector: (none past the last)."
	| rows last |
	rows := OrderedCollection new.
	last := (from + limit - 1) min: entries size.
	from to: last do: [ :index | rows add: (self methodRowOf: (entries at: index) selector: aSymbol) ].
	^ Dictionary new
		at: 'selector' put: aSymbol asString;
		at: 'kind' put: (self selectorKindOf: aSymbol);
		at: 'note' put: (self selectorNoteOf: aSymbol operation: anOperation);
		at: 'total' put: entries size;
		at: 'from' put: from;
		at: 'limit' put: limit;
		at: 'methods' put: rows asArray;
		yourself
]

{ #category : #'operations - references' }
ToolSession >> methodRowOf: anEntry selector: aSymbol [
	"One method of a list, the browser's address of it: { class, side, selector, package, protocol } — the entry's class name and side, its selector (an implementor's pair carries none: aSymbol), the package the browser lists the class under (packageNameOf:) and the protocol the method is filed under (Behavior >> protocolOf:), both read now through the logical reflection the browser reads (section 28.1); package and protocol null for a class or a method that went since the manager answered."
	| name side selector class behavior method |
	name := anEntry at: 1.
	side := anEntry at: 2.
	selector := anEntry size >= 3 ifTrue: [ anEntry at: 3 ] ifFalse: [ aSymbol ].
	class := self boundClassNamed: name.
	behavior := class == nil ifTrue: [ nil ] ifFalse: [ side == #class ifTrue: [ (Behavior classOf: class) ] ifFalse: [ class ] ].
	method := behavior == nil ifTrue: [ nil ] ifFalse: [ Behavior methodOf: behavior at: selector ].
	^ Dictionary new
		at: 'class' put: name asString;
		at: 'side' put: side asString;
		at: 'selector' put: selector asString;
		at: 'package' put: (class == nil ifTrue: [ nil ] ifFalse: [ self packageNameOf: class ]);
		at: 'protocol' put: (method isNil ifTrue: [ nil ] ifFalse: [ Behavior protocolOfMethod: method ]);
		yourself
]

{ #category : #'operations - references' }
ToolSession >> selectorKindOf: aSymbol [
	"How the compilers treat the selector: special — one of the fourteen the instruction sendSpecial sends, naming no literal (Bytecodes specialSelectors, mt_bytecode's SpecialSelector; ADR-005) —, inlined — compiled inline where its receiver or argument is a literal block of the form it takes (inlinedSelectors) —, or ordinary."
	(Bytecodes specialSelectors includes: aSymbol) ifTrue: [ ^ 'special' ].
	(self class inlinedSelectors includes: aSymbol) ifTrue: [ ^ 'inlined' ].
	^ 'ordinary'
]

{ #category : #'operations - references' }
ToolSession >> selectorNoteOf: aSymbol operation: anOperation [
	"The sentence the browser shows over the list of a special, an inlined or a protected selector, nil for an ordinary one. The implementors of a protected selector (§1.7.4): of ==, ~~, ~= and identityHash there are none, and = and hash are methods of identity classes alone."
	| kind |
	kind := self selectorKindOf: aSymbol.
	anOperation == #implementors ifTrue: [
		(Behavior protectedSelectors includes: aSymbol) ifTrue: [
			^ '#' , aSymbol asString , ' is an operation of the runtime: every object understands it, the runtime answers it before any lookup, and no class defines it' ].
		(Behavior protectedValueSelectors includes: aSymbol) ifTrue: [
			^ '#' , aSymbol asString , ' is an operation of the runtime for a value: ' , (aSymbol == #=
				ifTrue: [ 'these methods run only between two identity objects; with a value or a stand-in of a remote object on either side the runtime answers = itself' ]
				ifFalse: [ 'these methods run only for identity objects' ]) ] ].
	kind = 'special' ifTrue: [
		^ anOperation == #senders
			ifTrue: [ '#' , aSymbol asString , ' is a special selector: the compiler sends it with the instruction sendSpecial, which names no literal, so the methods that send it are not found by their literals; those listed name it as a literal' ]
			ifFalse: [ '#' , aSymbol asString , ' is a special selector: the instruction sendSpecial that sends it answers small integers and the like without a send (its fast path); these methods run for the others' ] ].
	kind = 'inlined' ifTrue: [
		^ anOperation == #senders
			ifTrue: [ 'the compiler inlines #' , aSymbol asString , ' where its receiver or argument is a literal block: those uses are no sends and name no literal; the methods listed send it otherwise, or name it as a literal' ]
			ifFalse: [ 'the compiler inlines #' , aSymbol asString , ' where its receiver or argument is a literal block: these methods run only for the sends it leaves' ] ].
	^ nil
]

{ #category : #'operations - references' }
ToolSession >> pageArgumentsOf: args id: id [
	"{ from. limit } of a list that is asked for by pages (code.implementors, code.senders, code.references; code.packages and code.classes where one of the two is given): from a positive Integer, 1 when absent, limit an Integer from 1 to methodListLimitMaximum, methodListLimit when absent; nil after a badRequest reply for either mistyped."
	| from limit |
	from := args at: 'from' ifAbsent: [ 1 ].
	(from isInteger and: [ from >= 1 ]) ifFalse: [
		self replyError: id tag: 'badRequest' text: 'from must be an Integer of at least 1: the position of the first one answered'.
		^ nil ].
	limit := args at: 'limit' ifAbsent: [ self class methodListLimit ].
	(limit isInteger and: [ limit between: 1 and: self class methodListLimitMaximum ]) ifFalse: [
		self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class methodListLimitMaximum printString.
		^ nil ].
	^ Array with: from with: limit
]

{ #category : #'operations - references' }
ToolSession >> classReferences: args id: id [
	"code.references { name, from?, limit? } → { name, total, from, limit, methods: [{ class, side, selector, package, protocol }], retired?, retiredTotal?, retiredText? } (slice WS-E10.1): the browser's Class references — the methods of the classes bound to their names whose literal frame, or the literal frame of one of their blocks (nested ones included), holds the global binding of the class bound to name: Smalltalk bindingAt:, the object a compiled method's frame holds for a global, compared by identity (ADR-021 B.2, C.3). They are found as code.senders finds a selector's Symbol, by a walk of the session's own bracketed by the code-modification epoch (referencesTo:binding:), sorted by class, side and selector, paged as code.senders pages (pageArgumentsOf:id:) and rendered as its rows (methodRowOf:selector:). The binding is the class's whichever side the browser shows: a class-side method that names the class refers to it, and so does one that names its metaclass (Foo class sends class to the binding's value). A name used as a Symbol — #Foo, Smalltalk at: #Foo — is no reference. Since slice WS-K43 (ADR-021 C.5, C.6; section 28.6.2, 28.6.6) the same walk answers, apart, the methods whose frame or a block's holds a retired binding of the name instead (isRetiredBinding:of:current:): the binding of a class removed since, which keeps its value for the code compiled against it — a class defined again under the name has a binding of its own, which that code does not take; a new version rebinds the name's binding in place (C.5), so the code compiled before it refers to the new version and is among methods —, answered only when there are any: under retired, paged by the same from and limit as methods (the review of slice WS-K43: a page of either list is a page of both), each a row with retiredVersion { name, version, identityHash } of the class its binding holds (retiredReferenceRowOf:), counted apart in retiredTotal, and retiredText saying that saving such a method again with its source rebinds it (retiredReferencesText:of:bound:); no method is rebound by itself (section 28.6.2). notFound for a name no class is bound to and no method holds a retired binding of (a retired version: its name finds another class or none); badRequest for a missing or empty name or a mistyped from or limit."
	| name page from limit class references entries retired rows last result |
	name := self stringArgument: 'name' of: args.
	(name isNil or: [ name isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.references needs the name of a class' ].
	page := self pageArgumentsOf: args id: id.
	page isNil ifTrue: [ ^ self ].
	from := page at: 1.
	limit := page at: 2.
	class := self boundClassNamed: name.
	references := self referencesTo: name asSymbol binding: (class == nil ifTrue: [ nil ] ifFalse: [ Smalltalk bindingAt: (Behavior nameOf: class) asSymbol ]).
	entries := references at: 1.
	retired := references at: 2.
	(class == nil and: [ retired isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no class is bound to the name ', name ].
	rows := OrderedCollection new.
	last := (from + limit - 1) min: entries size.
	from to: last do: [ :index | rows add: (self methodRowOf: (entries at: index) selector: nil) ].
	result := Dictionary new
		at: 'name' put: (class == nil ifTrue: [ name asString ] ifFalse: [ (Behavior nameOf: class) asString ]);
		at: 'total' put: entries size;
		at: 'from' put: from;
		at: 'limit' put: limit;
		at: 'methods' put: rows asArray;
		yourself.
	retired isEmpty ifFalse: [
		result
			at: 'retired' put: ((from to: ((from + limit - 1) min: retired size)) collect: [ :index | self retiredReferenceRowOf: (retired at: index) ]) asArray;
			at: 'retiredTotal' put: retired size;
			at: 'retiredText' put: (self retiredReferencesText: retired size of: name bound: class ~~ nil) ].
	self reply: id result: result
]

{ #category : #'operations - references' }
ToolSession >> referencesTo: aSymbol binding: aBindingOrNil [
	"{ bound. retired } (code.references; slice WS-K43): the { className. side. selector } triples of the methods of the classes bound to their names whose literal frame, or a block's, holds aBindingOrNil — the name's bound binding, nil when no class is bound to it —, and the { className. side. selector. class } quadruples of those whose frame holds a retired binding of aSymbol instead, class the class that binding holds (collectReferencesTo:binding:into:retired:), each sorted by name, the instance side first, then by selector (reference:precedes:). The walk is bracketed by the code-modification epoch and repeated when a modification came between, at most three times, so that the answer is one moment's, as PackageManager sendersOf: brackets its own."
	| var answer |
	answer := { #(). #() }.
	1 to: 3 do: [ :attempt |
		| epoch bound retired |
		epoch := RuntimeDiagnostics codeModificationEpoch.
		bound := OrderedCollection new.
		retired := OrderedCollection new.
		self collectReferencesTo: aSymbol binding: aBindingOrNil into: bound retired: retired.
		answer := {
			bound asArray sorted: [ :a :b | self reference: a precedes: b ].
			retired asArray sorted: [ :a :b | self reference: a precedes: b ] }.
		epoch = RuntimeDiagnostics codeModificationEpoch ifTrue: [ ^ answer ] ].
	^ answer
]

{ #category : #'operations - references' }
ToolSession >> retiredReferenceCountOf: aName [
	"How many methods of the classes bound to their names hold a retired binding of aName (referencesTo:binding:): the code that still refers to a removed class of that name — what code.defineClass and code.removeClass warn of (slice WS-K43)."
	| class |
	class := self boundClassNamed: aName.
	^ ((self referencesTo: aName asSymbol binding: (class == nil ifTrue: [ nil ] ifFalse: [ Smalltalk bindingAt: (Behavior nameOf: class) asSymbol ])) at: 2) size
]

{ #category : #'operations - references' }
ToolSession >> collectReferencesTo: aSymbol binding: aBindingOrNil into: bound retired: retired [
	"Add to bound the { className. side. selector } of every method of a class bound to its name (a retired version's methods left out), either side, whose literal frame or a block's holds aBindingOrNil, and to retired the { className. side. selector. class } of every one whose frame holds a retired binding of aSymbol instead (isRetiredBinding:of:current:), class the class that binding holds. The methods are those Behavior methodsHoldingBindingsNamed: answers — a primitive's walk over the class table that copies no method dictionary and no literal frame (the review of slice WS-K43: the walk in Smalltalk over those copies took about 0.4 s in a release build) —, each told by its behavior's own state (Behavior instanceSideOf:, isMeta:, nameOf:)."
	| found |
	found := Behavior methodsHoldingBindingsNamed: aSymbol.
	1 to: found size by: 3 do: [ :index |
		| behavior class binding |
		behavior := found at: index.
		binding := found at: index + 2.
		class := Behavior instanceSideOf: behavior.
		(self isRetiredClass: class) ifFalse: [
			| name side |
			name := (Behavior nameOf: class) asSymbol.
			side := (Behavior isMeta: behavior) ifTrue: [ #class ] ifFalse: [ #instance ].
			binding == aBindingOrNil
				ifTrue: [ bound add: (Array with: name with: side with: (found at: index + 1)) ]
				ifFalse: [
					((self isClassVariable: binding of: aSymbol in: class) not and: [ self isRetiredBinding: binding of: aSymbol current: aBindingOrNil ])
						ifTrue: [ retired add: (Array with: name with: side with: (found at: index + 1) with: (binding at: 2)) ] ] ] ]
]

{ #category : #'operations - references' }
ToolSession >> isClassVariable: aBinding of: aSymbol in: aClass [
	"Whether aBinding, which a method of aClass holds, is that of the class variable aSymbol that aClass or a superclass declares: a variable by the name of a class refers to no class of that name, whatever it holds."
	^ [ (Behavior classVariableBindingOf: aClass at: aSymbol) == aBinding ]
		on: KeyNotFound
		do: [ :error | error return: false ]
]

{ #category : #'operations - references' }
ToolSession >> isRetiredBinding: anObject of: aSymbol current: aBindingOrNil [
	"Whether anObject, a literal of a compiled method's frame, is a retired binding of the name aSymbol (slice WS-K43; ADR-021 C.6, section 28.6.6): a global binding — the read-only { key. value } Array Smalltalk bindingAt: answers — of that key, whose value is a class of that defined name (Behavior nameOf:), other than aBindingOrNil, the name's bound binding. A removed class's binding is such a binding: Smalltalk removeKey: leaves it its value for the code that holds it."
	^ anObject ~~ aBindingOrNil
		and: [ (Behavior classOf: anObject) == Array
		and: [ anObject size >= 2
		and: [ (anObject at: 1) == aSymbol
		and: [ (Behavior isClass: (anObject at: 2))
		and: [ (Behavior nameOf: (anObject at: 2)) == aSymbol ] ] ] ] ]
]

{ #category : #'operations - references' }
ToolSession >> retiredReferenceRowOf: aQuadruple [
	"One row of code.references' retired list (slice WS-K43): the method's row (methodRowOf:selector:) with retiredVersion { name, version, identityHash } of the class its retired binding holds, under which code.class addresses that version (classNamed:identityHash:)."
	| class |
	class := aQuadruple at: 4.
	^ (self methodRowOf: aQuadruple selector: nil)
		at: 'retiredVersion' put: (Dictionary new
			at: 'name' put: (Behavior nameOf: class) asString;
			at: 'version' put: (self versionOf: class);
			at: 'identityHash' put: class identityHash;
			yourself);
		yourself
]

{ #category : #'operations - references' }
ToolSession >> retiredReferencesText: anInteger of: aName bound: aBoolean [
	"What code.references, code.defineClass and code.removeClass say of the anInteger methods that hold a retired binding of aName (slice WS-K43; ADR-021 C.6, section 28.6.2, 28.6.6): they still refer to a removed class of that name, which their compiled code keeps; nothing rebinds them by itself, and saving one again with its source compiles it against the class bound to the name — with aBoolean false none is bound yet: define the class first."
	| one |
	one := anInteger = 1.
	^ anInteger printString, (one ifTrue: [ ' method refers' ] ifFalse: [ ' methods refer' ]), ' to a retired version of ', aName asString, ' — a class of that name removed since, whose binding ', (one ifTrue: [ 'its' ] ifFalse: [ 'their' ]), ' compiled code keeps (section 28.6.2, 28.6.6) —',
		(aBoolean
			ifTrue: [ ', not to the class bound to ', aName asString, ': save ', (one ifTrue: [ 'it' ] ifFalse: [ 'each' ]), ' again with its source to rebind it to the bound class (class_references lists ', (one ifTrue: [ 'it' ] ifFalse: [ 'them' ]), ' under retired)' ]
			ifFalse: [ ': no class is bound to ', aName asString, ' now; once one is defined, save ', (one ifTrue: [ 'it' ] ifFalse: [ 'each' ]), ' again with its source to rebind it (class_references lists ', (one ifTrue: [ 'it' ] ifFalse: [ 'them' ]), ' under retired)' ])
]

{ #category : #'operations - references' }
ToolSession >> reference: aTriple precedes: anotherTriple [
	"The order of code.references' methods: by class name, the instance side first, then by selector."
	| name other |
	name := (aTriple at: 1) asString.
	other := (anotherTriple at: 1) asString.
	name = other ifFalse: [ ^ name < other ].
	(aTriple at: 2) == (anotherTriple at: 2) ifFalse: [ ^ (aTriple at: 2) == #instance ].
	^ (aTriple at: 3) asString <= (anotherTriple at: 3) asString
]

{ #category : #'operations - finding' }
ToolSession >> findClass: args id: id [
	"code.findClass { pattern, limit? } → { pattern, total, limit, classes: [{ name, package, match }] } (slice WS-E10.1): the browser's Find class — the classes bound to their names whose name matches the pattern, its spaces trimmed, case-insensitively (matchRankOf:pattern:parts:): match exact, prefix, capitals (each part of the pattern that begins at an uppercase letter begins one of the name's humps, in order, those between skipped — OC, OrdCol and Col find OrderedCollection, as Pharo and VisualWorks find a class) or substring; sorted in that order, a capitals match from the name's first hump before one further on, then by name. total is how many match, classes at most limit of them (findClassLimit when absent; 1 to findClassLimitMaximum), each with the package the browser lists it under (packageNameOf:), where the page selects it. A retired version is never found — a name a new version took, a removed class, a class declared at run time and never bound: its name finds another class or none —, and an empty pattern finds nothing. badRequest for a missing pattern or a mistyped limit."
	| text limit pattern found sorted rows |
	text := self stringArgument: 'pattern' of: args.
	text isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.findClass needs a pattern string' ].
	limit := args at: 'limit' ifAbsent: [ self class findClassLimit ].
	(limit isInteger and: [ limit between: 1 and: self class findClassLimitMaximum ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class findClassLimitMaximum printString ].
	pattern := text trimmed.
	found := OrderedCollection new.
	pattern isEmpty ifFalse: [ self collectClassesMatching: pattern into: found ].
	sorted := found asArray sorted: [ :a :b | (a at: 1) < (b at: 1) or: [ (a at: 1) = (b at: 1) and: [ (a at: 2) <= (b at: 2) ] ] ].
	rows := OrderedCollection new.
	1 to: (limit min: sorted size) do: [ :index |
		| each |
		each := sorted at: index.
		rows add: (Dictionary new
			at: 'name' put: (each at: 2);
			at: 'package' put: (self packageNameOf: (each at: 3));
			at: 'match' put: (self class findClassMatches at: (each at: 1));
			yourself) ].
	self reply: id result: (Dictionary new
		at: 'pattern' put: pattern;
		at: 'total' put: sorted size;
		at: 'limit' put: limit;
		at: 'classes' put: rows asArray;
		yourself)
]

{ #category : #'operations - finding' }
ToolSession >> collectClassesMatching: aPattern into: found [
	"Add to found a { rank. name. class } for every class bound to its name whose name matches aPattern, a non-empty String (matchRankOf:pattern:parts:). Since slice WS-K46 the classes are those of the global table, a name's value that is a class of that name (as PackageManager >> classesInPackage: reads them), where they were linkedClasses less the retired versions: the same classes, without a visit to a retired version; since slice WS-K76 (the size audit's F7) from Smalltalk boundClasses, one pass over the table, where a walk of Smalltalk keys looked each name up. The names are read in place, character by character: a query allocates for the pattern and the classes found, not for every name it reads."
	| caseless parts |
	caseless := self caseless: aPattern.
	parts := self humpsOf: aPattern.
	Smalltalk boundClasses do: [ :class |
		| rank |
		rank := self matchRankOf: (Behavior nameOf: class) pattern: caseless parts: parts.
		rank > 0 ifTrue: [ found add: (Array with: rank with: (Behavior nameOf: class) asString with: class) ] ]
]

{ #category : #'operations - finding' }
ToolSession >> matchRankOf: aName pattern: aCaselessPattern parts: someParts [
	"How the class name aName matches Find class's pattern (code.findClass), case-insensitively: 1 exactly, 2 as a prefix, 3 by its capitals from the name's first hump, 4 by its capitals further on, 5 as a substring, 0 not at all. aCaselessPattern is the pattern as caseless: answers it, someParts its humps (humpsOf:): the capitals match when each part begins at one of the name's humps — its first character, or an uppercase letter —, in order, each after the part before, the humps between them skipped (hump:in:): OC, OrdCol and Coll find OrderedCollection, oc does not (it has no capital past its first character, and no hump of the name begins with it)."
	| first |
	(self name: aName holds: aCaselessPattern at: 1) ifTrue: [
		^ aName size = aCaselessPattern size ifTrue: [ 1 ] ifFalse: [ 2 ] ].
	first := self hump: someParts in: aName.
	first = 1 ifTrue: [ ^ 3 ].
	first > 1 ifTrue: [ ^ 4 ].
	(self name: aName includes: aCaselessPattern) ifTrue: [ ^ 5 ].
	^ 0
]

{ #category : #'operations - finding' }
ToolSession >> humpsOf: aString [
	"The humps of Find class's pattern, each as caseless: answers it: the parts that begin at its first character and at each uppercase letter after it — of OC the O and the C, of OrdCol the Ord and the Col."
	| humps var start |
	humps := OrderedCollection new.
	start := 1.
	2 to: aString size do: [ :index |
		(aString at: index) isUppercase ifTrue: [
			humps add: (self caseless: (aString copyFrom: start to: index - 1)).
			start := index ] ].
	aString isEmpty ifFalse: [ humps add: (self caseless: (aString copyFrom: start to: aString size)) ].
	^ humps asArray
]

{ #category : #'operations - finding' }
ToolSession >> caseless: aString [
	"aString in one case, character by character as name:holds:at: compares it and String >> match: does, so of the same length, and one for both small sigmas."
	^ aString collect: [ :each | each asLowercase asUppercase ]
]

{ #category : #'operations - finding' }
ToolSession >> hump: someParts in: aName [
	"The index in aName where the first of someParts matched, when each part matches, case-insensitively, at a hump of aName — its first character or an uppercase letter — after the characters the part before matched, the humps between them skipped; 0 when they do not."
	| var next var first |
	next := 1.
	first := 0.
	someParts do: [ :part |
		[ next <= aName size and: [ ((next = 1 or: [ (aName at: next) isUppercase ]) and: [ self name: aName holds: part at: next ]) not ] ]
			whileTrue: [ next := next + 1 ].
		next > aName size ifTrue: [ ^ 0 ].
		first = 0 ifTrue: [ first := next ].
		next := next + part size ].
	^ first
]

{ #category : #'operations - finding' }
ToolSession >> name: aName holds: aCaselessString at: start [
	"Whether the characters of aName from start on begin with those of aCaselessString (caseless:)."
	start + aCaselessString size - 1 > aName size ifTrue: [ ^ false ].
	1 to: aCaselessString size do: [ :offset |
		(aName at: start + offset - 1) asLowercase asUppercase = (aCaselessString at: offset) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #'operations - finding' }
ToolSession >> name: aName includes: aCaselessString [
	"Whether aName holds the characters of aCaselessString (caseless:) somewhere."
	1 to: aName size - aCaselessString size + 1 do: [ :start |
		(self name: aName holds: aCaselessString at: start) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #'operations - browsing' }
ToolSession >> describePragma: anAssociation [
	"A pragma as { selector, arguments } with the arguments as printStrings."
	^ Dictionary new
		at: 'selector' put: anAssociation key asString;
		at: 'arguments' put: (anAssociation value collect: [ :each | each printString ]);
		yourself
]

{ #category : #replying }
ToolSession >> reply: id result: anObject [
	self send: (Dictionary new at: 'id' put: id; at: 'result' put: anObject; yourself)
]

{ #category : #replying }
ToolSession >> replyError: id tag: aTag text: aText [
	self replyError: id tag: aTag text: aText warnings: #()
]

{ #category : #replying }
ToolSession >> replyError: id tag: aTag text: aText warnings: someWarnings [
	| error |
	error := Dictionary new at: 'tag' put: aTag; at: 'text' put: aText; yourself.
	someWarnings isEmpty ifFalse: [ error at: 'warnings' put: someWarnings ].
	self send: (Dictionary new at: 'id' put: id; at: 'error' put: error; yourself)
]

{ #category : #replying }
ToolSession >> pushEvent: aName data: anObject [
	self send: (Dictionary new at: 'event' put: aName; at: 'data' put: anObject; yourself)
]

{ #category : #replying }
ToolSession >> send: aDictionary [
	self sendText: (Json render: aDictionary)
]

{ #category : #replying }
ToolSession >> sendText: aString [
	"Send one frame of JSON text. A durable session whose connection is gone detaches instead of failing (slice WS-E9.0): the piece is lost, the session lives on; any other session's NetError reaches its caller, as before."
	requests isNil ifTrue: [ ^ connection sendText: aString ].
	connection isNil ifTrue: [ ^ self ].
	[ connection sendText: aString ] on: NetError do: [ :error | self detach ]
]

{ #category : #transcript }
ToolSession >> subscribeTranscript [
	"Switch transcript.output events on (ADR-017 J): create this session's queue once and subscribe its reference with the Transcript service, which offers it every later piece of output."
	subscribed ifTrue: [ ^ self ].
	queue isNil ifTrue: [ queue := self watched: (SharedQueue new: self class transcriptQueueCapacity producers: #one consumers: #one) ].
	subscribed := true.
	Transcript subscribe: queue reference
]

{ #category : #transcript }
ToolSession >> unsubscribeTranscript [
	"Switch transcript.output events off: withdraw the subscription (a one-way message, so this is safe while the session ends); what is still queued is dropped at the next pump."
	subscribed ifFalse: [ ^ self ].
	subscribed := false.
	queue isNil ifFalse: [ Transcript unsubscribe: queue reference ]
]

{ #category : #transcript }
ToolSession >> transcriptOutput: aString [
	"Push one piece of Transcript output; answers whether it went out. When the connection is gone, the subscription is withdrawn."
	[ self pushEvent: 'transcript.output' data: (Dictionary new at: 'text' put: aString; yourself) ]
		on: NetError
		do: [:ex | self unsubscribeTranscript. ^ false ].
	^ true
]

{ #category : #'operations - lifecycle' }
ToolSession >> selfDescription [
	"lifecycle.self: the lifecycle facts this session's own process holds authority for (section 8.11.7; ADR-011 H.10) — its name (connection <handle>, set by the connection task) and its base priority. Nothing about another process is answered here, and no attempt: a transaction in progress is provisional state, shown only as diagnostics (diag.attempts; section 4.16.7, ADR-019 N)."
	| process |
	process := Processor activeProcess.
	^ Dictionary new
		at: 'name' put: process name;
		at: 'priority' put: process priority;
		yourself
]

{ #category : #'operations - lifecycle' }
ToolSession >> regionsDescription [
	"lifecycle.regions (ADR-018 K, ADR-019 J.9): the ordinary authority state of the regions this session keeps, newest first, as this session's task inspects it — the OwnedRegions as their owner, the SharedRegions as their manager or as any holder: section 4.16.7's second treatment, the ordinary state reported without claiming that an access is available now (no attempt and, from M6, no transaction-local grant is listed: those are diagnostics, ADR-019 N). { kept, limit, regions }."
	^ Dictionary new
		at: 'kept' put: regions size;
		at: 'limit' put: self class keptRegionsLimit;
		at: 'regions' put: (regions reversed collect: [ :region | self describeRegion: region ]) asArray;
		yourself
]

{ #category : #'operations - lifecycle' }
ToolSession >> describeRegion: aRegion [
	"One kept region with its kind: a SharedRegion as describeSharedRegion: answers it, an OwnedRegion as describeOwnedRegion: does."
	^ (aRegion isKindOf: SharedRegion)
		ifTrue: [ self describeSharedRegion: aRegion ]
		ifFalse: [ self describeOwnedRegion: aRegion ]
]

{ #category : #'operations - lifecycle' }
ToolSession >> describeOwnedRegion: anOwnedRegion [
	"One kept OwnedRegion (section 4.12) as { id, kind, sealed, owner, registrations, grants }: the region's id (RegionDescriptor >> regionId), kind owned, whether a transfer unit seals it, and — through the owner-only protocol (registeredFootprints, grants) — its valid registrations and the ordinary grants lent from it now (what a holder lends on from its lease is the holder's, not listed); owner false, registrations and grants nil, once the region belongs to another domain."
	| result |
	result := Dictionary new.
	result
		at: 'id' put: anOwnedRegion descriptor regionId;
		at: 'kind' put: 'owned';
		at: 'sealed' put: anOwnedRegion isSealed.
	[ result
		at: 'registrations' put: (anOwnedRegion registeredFootprints collect: [ :each | self describeFootprint: each ]) asArray;
		at: 'grants' put: (anOwnedRegion grants collect: [ :each | self describeRecord: each named: self class grantFieldNames ]) asArray;
		at: 'owner' put: true ]
		on: OwnershipError
		do: [ :e |
			result
				at: 'registrations' put: nil;
				at: 'grants' put: nil;
				at: 'owner' put: false ].
	^ result
]

{ #category : #'operations - lifecycle' }
ToolSession >> describeSharedRegion: aSharedRegion [
	"One kept SharedRegion — a shared region of ordinary objects, section 4.14.5 — as { id, kind, sealed, managed, registrations, grants }, as this session's task sees it (ADR-019 J.9): kind shared; sealed false, for a shared region never becomes a transfer unit; managed whether the task manages the region, which is whether control answers it the RegionControl (the manager is the process that created the region, or its actor; J.1). For a managed region its id (the RegionDescriptor its control names) and, through the management capability as an owned region's through its owner (registeredFootprints, SharedRegion >> grants; ADR-018 K's ordinary treatment), its valid registrations and the ordinary grants its manager lends from it now. For a region the task holds without managing it — another process created it and handed it over — only what any holder may know: that it is a shared region, never sealed, not managed here; id, registrations and grants nil, being the manager's to inspect. Every holder may allocate into the region and read and write its objects (section 4.14.5); nothing here claims that an access is available now."
	| result |
	result := Dictionary new.
	result
		at: 'kind' put: 'shared';
		at: 'sealed' put: aSharedRegion isSealed.
	[ | control |
	control := aSharedRegion control.
	result
		at: 'id' put: control descriptor regionId;
		at: 'registrations' put: (control registeredFootprints collect: [ :each | self describeFootprint: each ]) asArray;
		at: 'grants' put: (aSharedRegion grants collect: [ :each | self describeRecord: each named: self class grantFieldNames ]) asArray;
		at: 'managed' put: true ]
		on: OwnershipError
		do: [ :e |
			result
				at: 'id' put: nil;
				at: 'registrations' put: nil;
				at: 'grants' put: nil;
				at: 'managed' put: false ].
	^ result
]

{ #category : #'operations - lifecycle' }
ToolSession >> describeFootprint: aFootprintDescriptor [
	"One registration as { kind, valid, first, length, target, parts }: kind subregion, range or union (section 4.13.1), whether it is still established (section 4.13.4), a range's first slot, its length and the class name of its target object (nil for a range of a shared storage), a union's number of parts; nil where a key does not apply."
	| range union |
	range := aFootprintDescriptor isRange.
	union := aFootprintDescriptor kind == #union.
	^ Dictionary new
		at: 'kind' put: aFootprintDescriptor kind asString;
		at: 'valid' put: aFootprintDescriptor isValid;
		at: 'first' put: (range ifTrue: [ aFootprintDescriptor first ] ifFalse: [ nil ]);
		at: 'length' put: (range ifTrue: [ aFootprintDescriptor length ] ifFalse: [ nil ]);
		at: 'target' put: ((range and: [ aFootprintDescriptor target notNil ]) ifTrue: [ (Behavior nameOf: aFootprintDescriptor target class) asString ] ifFalse: [ nil ]);
		at: 'parts' put: (union ifTrue: [ aFootprintDescriptor parts size ] ifFalse: [ nil ]);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> processesDiagnostics [
	"diag.processes: the section 31 diagnostics RuntimeDiagnostics answers — one row per process the scheduler knows and the admission ledger's counts. Implementation observations, not lifecycle state: the page labels them diagnostics (ADR-008)."
	^ Dictionary new
		at: 'processes' put: (RuntimeDiagnostics processes collect: [ :row | self describeProcessRow: row ]);
		at: 'ledger' put: self ledgerDiagnostics;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeProcessRow: anArray [
	"One record of RuntimeDiagnostics processes ({ pid. name. band. state. waitKind. steps. pool. inTransaction. workers. workerParts }) as { pid, name, band, pool, state, waitKind, steps, inTransaction, workers, workerParts }: the name a String or null, pool default or secondary (the pool the process is eligible for, section 6.6), state runnable, running, waiting or terminal, waitKind the logical kind of the wait or null, inTransaction whether the process runs a transaction — inside an attempt, at its retry point or as a closed-child family's member, as diag.attempts lists it (ADR-019 N, ADR-020 N.1) —, false for a record without the element; since slice WS-E9.2 (ADR-022 L.5 as amended by D43) workers the workers active for the process — running it, its speculative attempts and the members of its structured operations, at any depth — and workerParts those three as { running, attempts, members }, 0 and null for a record without them; since slice WS-Y4 (ADR-037) localWords and localFreezes, the process's local domain's chunk words and freezes under manytalk --low-latency, null without it or for a record without them."
	^ Dictionary new
		at: 'pid' put: (anArray at: 1);
		at: 'name' put: (anArray at: 2);
		at: 'band' put: (anArray at: 3);
		at: 'pool' put: (anArray at: 7) asString;
		at: 'state' put: (anArray at: 4) asString;
		at: 'waitKind' put: ((anArray at: 5) isNil ifTrue: [ nil ] ifFalse: [ (anArray at: 5) asString ]);
		at: 'steps' put: (anArray at: 6);
		at: 'inTransaction' put: (anArray size >= 8 and: [ (anArray at: 8) == true ]);
		at: 'workers' put: ((anArray size >= 9 and: [ (anArray at: 9) isInteger ]) ifTrue: [ anArray at: 9 ] ifFalse: [ 0 ]);
		at: 'workerParts' put: ((anArray size >= 10 and: [ (anArray at: 10) isArray ])
			ifTrue: [ self describeRecord: (anArray at: 10) named: self class workerPartNames ]
			ifFalse: [ nil ]);
		at: 'localWords' put: ((anArray size >= 11 and: [ (anArray at: 11) isInteger ]) ifTrue: [ anArray at: 11 ] ifFalse: [ nil ]);
		at: 'localFreezes' put: ((anArray size >= 12 and: [ (anArray at: 12) isInteger ]) ifTrue: [ anArray at: 12 ] ifFalse: [ nil ]);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> workersDiagnostics [
	"diag.workers (ADR-021 D.7, ADR-022 J row 9; slice WS-E9.2; section 31): RuntimeDiagnostics workers as { executor, total, busy, attempts, spinning, sleeping, pools: [{ pool, workers, busy, attempts, spinning, sleeping }] } — the executor (reference or parallel), its worker threads, those running a process or a speculative attempt now, those of them running an attempt, the idle ones polling for work and asleep, and the same counts per pool (default, and secondary under --secondary-pool N; the reference executor's one worker is the default pool's) —, read generically (describeRecord:named:, so an element a later runtime appends appears as field8). Counts only: never which worker runs what, nor a worker's identity."
	| snapshot record pools |
	snapshot := RuntimeDiagnostics workers.
	record := self describeRecord: snapshot named: self class workersFieldNames.
	pools := snapshot at: 7.
	pools isArray ifTrue: [
		record at: 'pools' put: (pools collect: [ :each | self describeRecord: each named: self class workerPoolFieldNames ]) asArray ].
	^ record
]

{ #category : #'operations - diagnostics' }
ToolSession >> limitArgument: args [
	"The limit argument of diag.actors, diag.waitChains, diag.grants and diag.attempts: a positive Integer up to diagnosticsLimitMaximum, diagnosticsLimit when absent, nil when invalid."
	| limit |
	limit := args at: 'limit' ifAbsent: [ ^ self class diagnosticsLimit ].
	(limit isInteger and: [ limit between: 1 and: self class diagnosticsLimitMaximum ]) ifFalse: [ ^ nil ].
	^ limit
]

{ #category : #'operations - diagnostics' }
ToolSession >> actors: args id: id [
	"diag.actors: the bounded answer of actorsDiagnosticsLimitedTo:."
	| limit |
	limit := self limitArgument: args.
	limit isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class diagnosticsLimitMaximum printString ].
	self reply: id result: (self actorsDiagnosticsLimitedTo: limit)
]

{ #category : #'operations - diagnostics' }
ToolSession >> actorsDiagnostics [
	"diag.actors with the default limit."
	^ self actorsDiagnosticsLimitedTo: self class diagnosticsLimit
]

{ #category : #'operations - diagnostics' }
ToolSession >> actorsDiagnosticsLimitedTo: limit [
	"diag.actors: { total, terminated, reclaimed, capacity, actors } over RuntimeDiagnostics actors and actorCounts (section 31.1; ADR-017 F.1, M4 slice 0) — counts and pids, never actor contents. The answer is bounded: at most limit records, the actors that are not terminated first, then terminated ones whose records are not reclaimed yet, each group in spawn order; total and terminated count them all, reclaimed counts the records reclaimed in this session (no longer listed) and capacity the actors that may exist at once."
	| rows counts live ended shown |
	rows := RuntimeDiagnostics actors.
	counts := RuntimeDiagnostics actorCounts.
	live := rows reject: [ :row | (row at: 2) == #terminated ].
	ended := rows select: [ :row | (row at: 2) == #terminated ].
	shown := OrderedCollection new.
	live do: [ :row | shown size < limit ifTrue: [ shown add: (self describeActorRow: row) ] ].
	ended do: [ :row | shown size < limit ifTrue: [ shown add: (self describeActorRow: row) ] ].
	^ Dictionary new
		at: 'total' put: rows size;
		at: 'terminated' put: ended size;
		at: 'reclaimed' put: (counts at: 2);
		at: 'capacity' put: (counts at: 3);
		at: 'actors' put: shown asArray;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeActorRow: anArray [
	"One record of RuntimeDiagnostics actors ({ name. state. activeTurn. queued. capacity. pendingSenders. turns. failures. referenceHash }) as { name, state, activeTurn, queued, capacity, pendingSenders, turns, failures, referenceHash }: the name a String or null, state accepting, closing or terminated, activeTurn the active turn's pid or null, capacity null for an unbounded mailbox, referenceHash the identity hash of the actor's reference (no table index is exposed)."
	^ Dictionary new
		at: 'name' put: (anArray at: 1);
		at: 'state' put: (anArray at: 2) asString;
		at: 'activeTurn' put: (anArray at: 3);
		at: 'queued' put: (anArray at: 4);
		at: 'capacity' put: (anArray at: 5);
		at: 'pendingSenders' put: (anArray at: 6);
		at: 'turns' put: (anArray at: 7);
		at: 'failures' put: (anArray at: 8);
		at: 'referenceHash' put: (anArray at: 9);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> waitChains: args id: id [
	"diag.waitChains: the bounded answer of waitChainsDiagnosticsLimitedTo:."
	| limit |
	limit := self limitArgument: args.
	limit isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class diagnosticsLimitMaximum printString ].
	self reply: id result: (self waitChainsDiagnosticsLimitedTo: limit)
]

{ #category : #'operations - diagnostics' }
ToolSession >> waitChainsDiagnostics [
	"diag.waitChains with the default limit."
	^ self waitChainsDiagnosticsLimitedTo: self class diagnosticsLimit
]

{ #category : #'operations - diagnostics' }
ToolSession >> waitChainsDiagnosticsLimitedTo: limit [
	"diag.waitChains: { total, cycles, chains } over the known wait chains of RuntimeDiagnostics waitChains (section 31.1; ADR-017 F.2), each chain { cycle, edges }; at most limit chains, the cycles first — the page highlights them —, total and cycles counting them all."
	| chains cycles others shown |
	chains := RuntimeDiagnostics waitChains.
	cycles := chains select: [ :chain | (chain at: 2) == true ].
	others := chains reject: [ :chain | (chain at: 2) == true ].
	shown := OrderedCollection new.
	cycles do: [ :chain | shown size < limit ifTrue: [ shown add: (self describeChain: chain) ] ].
	others do: [ :chain | shown size < limit ifTrue: [ shown add: (self describeChain: chain) ] ].
	^ Dictionary new
		at: 'total' put: chains size;
		at: 'cycles' put: cycles size;
		at: 'chains' put: shown asArray;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeChain: anArray [
	"One chain { edges. cycle } as { cycle, edges }."
	^ Dictionary new
		at: 'cycle' put: (anArray at: 2);
		at: 'edges' put: ((anArray at: 1) collect: [ :edge | self describeWaitEdge: edge ]);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeWaitEdge: anArray [
	"One edge { pid. actor. waitKind. request. target. targetPid. known } as { pid, actor, waitKind, request, target, targetPid, known }: the waiting process, the actor whose turn it runs (or null), the logical kind of its wait, for a request to an actor whether it is queued or active (pending: a sender waiting for mailbox capacity), the actor waited on, the process the wait depends on, and whether the edge is known (section 31.1: unknown edges — services, sleeps, checkpoints — end their chain). A waiting shared-storage access (waitKind access; ADR-019 I.4, section 31) has no actor, request or target: its targetPid is a holder of an ordinary grant that suspends it — always, for a transaction waiting at its retry point — or, while it only waits for its turn, the access queued ahead of it in the storage's queue; the edge does not say which."
	^ Dictionary new
		at: 'pid' put: (anArray at: 1);
		at: 'actor' put: (anArray at: 2);
		at: 'waitKind' put: ((anArray at: 3) isNil ifTrue: [ nil ] ifFalse: [ (anArray at: 3) asString ]);
		at: 'request' put: ((anArray at: 4) isNil ifTrue: [ nil ] ifFalse: [ (anArray at: 4) asString ]);
		at: 'target' put: (anArray at: 5);
		at: 'targetPid' put: (anArray at: 6);
		at: 'known' put: (anArray at: 7);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> grants: args id: id [
	"diag.grants: the bounded answer of grantsDiagnosticsLimitedTo:."
	| limit |
	limit := self limitArgument: args.
	limit isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class diagnosticsLimitMaximum printString ].
	self reply: id result: (self grantsDiagnosticsLimitedTo: limit)
]

{ #category : #'operations - diagnostics' }
ToolSession >> grantsDiagnostics [
	"diag.grants with the default limit."
	^ self grantsDiagnosticsLimitedTo: self class diagnosticsLimit
]

{ #category : #'operations - diagnostics' }
ToolSession >> grantsDiagnosticsLimitedTo: limit [
	"diag.grants (ADR-018 K; section 31, section 4.16.7: diagnostics, which report grants of every class): { leases, scopes, ledger } over RuntimeDiagnostics leases, scopes and ledgerCounts — counts, kinds, states and pids, with the names of the holders' and owners' processes as diag.processes shows them; never contents or another process's storage. At most limit records of each kind."
	| names |
	names := self processNames.
	^ Dictionary new
		at: 'leases' put: (self leasesDiagnostics: RuntimeDiagnostics leases limitedTo: limit names: names);
		at: 'scopes' put: (self scopesDiagnostics: RuntimeDiagnostics scopes limitedTo: limit names: names);
		at: 'ledger' put: self structuredLedgerDiagnostics;
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> leasesDiagnostics: rows limitedTo: limit names: names [
	"The leases of diag.grants: { total, byKind, byClass, byState, byCoverage, byDepth, maxDepth, records } — the live leases counted by kind (exclusive, readOnly, allocation, ...), grant class, state, coverage (a range coverage is a range-granted subdivision's grant) and depth in their lease tree, the deepest depth (nil without a lease), and at most limit records, the active leases first, then the returning ones, then the rest (a sequential lending's record between two grants), each with holderName, the holder's process name or nil."
	| records |
	records := rows collect: [ :row | self describeRecord: row named: self class leaseFieldNames ].
	^ Dictionary new
		at: 'total' put: records size;
		at: 'byKind' put: (self tally: records key: 'kind');
		at: 'byClass' put: (self tally: records key: 'class');
		at: 'byState' put: (self tally: records key: 'state');
		at: 'byCoverage' put: (self tally: records key: 'coverage');
		at: 'byDepth' put: (self tally: records key: 'depth');
		at: 'maxDepth' put: (self largest: records key: 'depth');
		at: 'records' put: ((self first: limit of: (self in: records key: 'state' leading: #('active' 'returning')))
			collect: [ :each | self name: each pidKey: 'holderPid' nameKey: 'holderName' from: names ]);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> scopesDiagnostics: rows limitedTo: limit names: names [
	"The structured operations of diag.grants: { total, byKind, byState, unsettled, records } — the live task scopes, collections and reductions counted by kind (scope, collect, do, collectTransfer, fold, fixedTree, associative) and state, their members not settled yet summed, and at most limit records, the open scopes first, then the settling operations, then the rest, each with ownerName, the owner's process name or nil."
	| records |
	records := rows collect: [ :row | self describeRecord: row named: self class scopeFieldNames ].
	^ Dictionary new
		at: 'total' put: records size;
		at: 'byKind' put: (self tally: records key: 'kind');
		at: 'byState' put: (self tally: records key: 'state');
		at: 'unsettled' put: (records inject: 0 into: [ :sum :each | | count |
			count := each at: 'unsettled' ifAbsent: [ 0 ].
			count isInteger ifTrue: [ sum + count ] ifFalse: [ sum ] ]);
		at: 'records' put: ((self first: limit of: (self in: records key: 'state' leading: #('open' 'settling')))
			collect: [ :each | self name: each pidKey: 'ownerPid' nameKey: 'ownerName' from: names ]);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> structuredLedgerDiagnostics [
	"The ledger of diag.grants: the counts structuredLedgerCounts names, and any element a later runtime appends to RuntimeDiagnostics ledgerCounts beyond the seventeen it has under count<n>."
	| counts result |
	counts := RuntimeDiagnostics ledgerCounts.
	result := Dictionary new.
	self class structuredLedgerCounts do: [ :pair |
		(pair at: 1) <= counts size ifTrue: [ result at: (pair at: 2) put: (self jsonValue: (counts at: (pair at: 1))) ] ].
	18 to: counts size do: [ :index | result at: 'count', index printString put: (self jsonValue: (counts at: index)) ].
	^ result
]

{ #category : #'operations - diagnostics' }
ToolSession >> processNames [
	"pid -> name of every process RuntimeDiagnostics processes lists (the names diag.processes shows), which names the holders and owners of diag.grants."
	| names |
	names := Dictionary new.
	RuntimeDiagnostics processes do: [ :row | names at: (row at: 1) put: (row at: 2) ].
	^ names
]

{ #category : #'operations - diagnostics' }
ToolSession >> name: aRecord pidKey: pidKey nameKey: nameKey from: names [
	"Put the name of the process whose pid aRecord holds under pidKey — nil when no process row has it (an invocation not materialised yet, a process gone meanwhile) — under nameKey; answer aRecord."
	| pid |
	pid := aRecord at: pidKey ifAbsent: [ nil ].
	aRecord at: nameKey put: (pid isNil ifTrue: [ nil ] ifFalse: [ names at: pid ifAbsent: [ nil ] ]).
	^ aRecord
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeRecord: anArray named: fieldNames [
	"A diagnostic record (an Array) as a Dictionary: element i under fieldNames at: i, an element beyond fieldNames under field<i> — so a record a later runtime extends stays readable and its new elements reach the page, which shows unknown keys as columns of their own —, each value made JSON-safe by jsonValue:."
	| result |
	result := Dictionary new.
	anArray doWithIndex: [ :value :index |
		result
			at: (index <= fieldNames size ifTrue: [ fieldNames at: index ] ifFalse: [ 'field', index printString ])
			put: (self jsonValue: value) ].
	^ result
]

{ #category : #'operations - diagnostics' }
ToolSession >> jsonValue: anObject [
	"anObject as a diagnostic answer carries it: nil, a Boolean, a number or a String as itself, a Symbol as its String, an Array element by element, anything else as its class name in angle brackets — never its printString, so an answer reveals no contents (section 31.1) whatever a later runtime puts into a record."
	(anObject isNil or: [ anObject == true or: [ anObject == false ] ]) ifTrue: [ ^ anObject ].
	anObject isSymbol ifTrue: [ ^ anObject asString ].
	(anObject isString or: [ anObject isNumber ]) ifTrue: [ ^ anObject ].
	anObject isArray ifTrue: [ ^ anObject collect: [ :each | self jsonValue: each ] ].
	^ '<', (Behavior nameOf: anObject class) asString, '>'
]

{ #category : #'operations - diagnostics' }
ToolSession >> tally: records key: aKey [
	"How many records hold each value under aKey: a Dictionary from the value's text (null for nil) to the count."
	| counts |
	counts := Dictionary new.
	records do: [ :each | | value text |
		value := each at: aKey ifAbsent: [ nil ].
		text := value == nil ifTrue: [ 'null' ] ifFalse: [ value isString ifTrue: [ value ] ifFalse: [ value printString ] ].
		counts at: text put: (counts at: text ifAbsent: [ 0 ]) + 1 ].
	^ counts
]

{ #category : #'operations - diagnostics' }
ToolSession >> largest: records key: aKey [
	"The largest Integer the records hold under aKey, nil when none holds one."
	^ records inject: nil into: [ :largest :each | | value |
		value := each at: aKey ifAbsent: [ nil ].
		(value isInteger and: [ largest isNil or: [ value > largest ] ]) ifTrue: [ value ] ifFalse: [ largest ] ]
]

{ #category : #'operations - diagnostics' }
ToolSession >> in: records key: aKey leading: leadingValues [
	"records reordered: those holding the first of leadingValues under aKey, then those holding the second, ..., then the others, each group in its original order."
	| ordered |
	ordered := OrderedCollection new.
	leadingValues do: [ :value | ordered addAll: (records select: [ :each | (each at: aKey ifAbsent: [ nil ]) = value ]) ].
	ordered addAll: (records reject: [ :each | leadingValues includes: (each at: aKey ifAbsent: [ nil ]) ]).
	^ ordered
]

{ #category : #'operations - diagnostics' }
ToolSession >> first: limit of: aCollection [
	"At most the first limit elements of aCollection, as an Array."
	^ aCollection size <= limit
		ifTrue: [ aCollection asArray ]
		ifFalse: [ (aCollection copyFrom: 1 to: limit) asArray ]
]

{ #category : #'operations - diagnostics' }
ToolSession >> attempts: args id: id [
	"diag.attempts: the bounded answer of attemptsDiagnosticsLimitedTo:."
	| limit |
	limit := self limitArgument: args.
	limit isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class diagnosticsLimitMaximum printString ].
	self reply: id result: (self attemptsDiagnosticsLimitedTo: limit)
]

{ #category : #'operations - diagnostics' }
ToolSession >> attemptsDiagnostics [
	"diag.attempts with the default limit."
	^ self attemptsDiagnosticsLimitedTo: self class diagnosticsLimit
]

{ #category : #'operations - diagnostics' }
ToolSession >> attemptsDiagnosticsLimitedTo: limit [
	"diag.attempts (ADR-019 N, ADR-020 N.2; section 31, section 4.16.7: provisional transactional state is shown only as diagnostics, never under lifecycle): { total, byState, retries, families, members, byMember, attempts } over one snapshot of RuntimeDiagnostics attempts — every live transaction of a process the scheduler holds and every member of a closed-child family, up to the snapshot's own bound: the records by state (running, parked, committing, retrying), the retries summed, the families and the members counted, the members by their state (running, complete, awaitingTurn, reexecuting, abandoning), and at most limit records in the order of their tree (treeOf:) — each { pid, name, retries, state, waitKind, reads, redo, undo, grants, layers, parent, position, mode, member, outcome, reexecutions, family, depth } read generically (describeRecord:named:, so an element a later runtime appends past attemptFieldNames appears as field22, ...), the family of a parent's record { owner, positions, frontier, succeeded, failed, cancelled, invalidations, reexecutions, window, unstarted, doomed, members } with the pids of its listed members, depth 0 for a record whose parent is not listed. Since slice WS-L1.2 the snapshot also lists the live speculative attempts of restricted Level 0, whose records go on with kind, class, selector and slot (attemptFieldNames), counted apart (attemptsAnswerOver:limitedTo:). Counts and pids, never contents, locations or versions."
	^ self
		attemptsAnswerOver: (self treeOf: (RuntimeDiagnostics attempts collect: [ :row | self describeAttempt: row ]))
		limitedTo: limit
]

{ #category : #'operations - diagnostics' }
ToolSession >> attemptsAnswerOver: records limitedTo: limit [
	"diag.attempts' answer over records, RuntimeDiagnostics attempts' records described (describeAttempt:) in the order of their tree (treeOf:): total every record; byState, retries, families, members and byMember the transactions' records — their states (running, parked, committing, retrying), their retries summed, the families, the members and the members by state —; since slice WS-E9.2 level0 the speculative attempts of restricted Level 0 among them (ADR-022 N.1, N.3: kind level0) and level0ByState their states (issued, running, done, dropped), so that a transaction's state and a Level 0 attempt's are never tallied together; and attempts the first limit records of them all."
	| level0 transactions members |
	level0 := records select: [ :each | self isLevelZeroAttempt: each ].
	transactions := records reject: [ :each | self isLevelZeroAttempt: each ].
	members := transactions reject: [ :each | (each at: 'member' ifAbsent: [ nil ]) isNil ].
	^ Dictionary new
		at: 'total' put: records size;
		at: 'byState' put: (self tally: transactions key: 'state');
		at: 'retries' put: (transactions inject: 0 into: [ :sum :each | | count |
			count := each at: 'retries' ifAbsent: [ 0 ].
			count isInteger ifTrue: [ sum + count ] ifFalse: [ sum ] ]);
		at: 'families' put: (transactions count: [ :each | (each at: 'family' ifAbsent: [ nil ]) notNil ]);
		at: 'members' put: members size;
		at: 'byMember' put: (self tally: members key: 'member');
		at: 'level0' put: level0 size;
		at: 'level0ByState' put: (self tally: level0 key: 'state');
		at: 'attempts' put: (self first: limit of: records);
		yourself
]

{ #category : #'operations - diagnostics' }
ToolSession >> isLevelZeroAttempt: aRecord [
	"Whether aRecord, a record diag.attempts answers, is a speculative attempt of restricted Level 0 (ADR-022 N.1: its kind level0) rather than a transaction's, which has no kind."
	^ (aRecord at: 'kind' ifAbsent: [ nil ]) = 'level0'
]

{ #category : #'operations - diagnostics' }
ToolSession >> levelZeroDiagnostics [
	"diag.levelZero (ADR-022 N.1, N.3; slice WS-E9.2; section 31, section 21.6): RuntimeDiagnostics levelZero under levelZeroFieldNames — { mode, candidates, attempts, accepted, dropped, droppedByGuard, droppedByException, droppedByEpoch, droppedByCancellation, droppedByPressure, helped, waited, rewinds, suppressed, liveAttempts } and since slice M9.0 the chain's fifteen (ADR-028 R.1: segments to resolvedAtPickEnd): the session's mode, restricted under manytalk --level0, broad under --level0=broad and disabled otherwise, then the session's counts, every one 0 without the flag —, read generically (describeRecord:named:, so an element a later runtime appends appears as field31). Counts only, implementation observations outside the Level 0 refinement guarantee: the page shows them while the mode is restricted, and decides nothing with them. The read is a barrier of the reading process (ADR-022 E.1 row 12): this session's own live attempts are resolved first."
	^ self describeRecord: RuntimeDiagnostics levelZero named: self class levelZeroFieldNames
]

{ #category : #'operations - diagnostics' }
ToolSession >> describeAttempt: anArray [
	"One RuntimeDiagnostics attempts record as diag.attempts answers it: read generically (describeRecord:named:), its family entry, when it carries one — an Array of numbers and a Boolean —, under the names of familyFieldNames (ADR-020 N.1)."
	| record family |
	record := self describeRecord: anArray named: self class attemptFieldNames.
	family := anArray size >= 17 ifTrue: [ anArray at: 17 ] ifFalse: [ nil ].
	family isArray ifTrue: [ record at: 'family' put: (self describeRecord: family named: self class familyFieldNames) ].
	^ record
]

{ #category : #'operations - diagnostics' }
ToolSession >> treeOf: records [
	"diag.attempts' records in the order of their tree (ADR-020 N.2: families as a tree under their parent's attempt): every record whose parent is not listed — an outer attempt, or a member whose parent is not (out of its slot, or past the snapshot's bound) — in the snapshot's order, each followed by the members of its family in position order, depth first; each record gains its depth, and each family entry the pids of its listed members (members)."
	| pids placed gathered children ordered |
	pids := Set new.
	records do: [ :each | pids add: (each at: 'pid') ].
	placed := Set new.
	gathered := Dictionary new.
	records do: [ :each | | parent |
		parent := each at: 'parent' ifAbsent: [ nil ].
		(parent notNil and: [ (pids includes: parent) and: [ parent ~= (each at: 'pid') ] ]) ifTrue: [
			placed add: (each at: 'pid').
			(gathered at: parent ifAbsentPut: [ OrderedCollection new ]) add: each ] ].
	children := Dictionary new.
	gathered keysAndValuesDo: [ :parent :members |
		children at: parent put: (members asArray sorted: [ :a :b | (self positionOf: a) <= (self positionOf: b) ]) ].
	ordered := OrderedCollection new.
	records do: [ :each |
		(placed includes: (each at: 'pid')) ifFalse: [ self add: each depth: 0 children: children to: ordered ] ].
	^ ordered asArray
]

{ #category : #'operations - diagnostics' }
ToolSession >> positionOf: aRecord [
	"A member record's position, 0 for a record without one."
	| position |
	position := aRecord at: 'position' ifAbsent: [ nil ].
	^ position isInteger ifTrue: [ position ] ifFalse: [ 0 ]
]

{ #category : #'operations - diagnostics' }
ToolSession >> add: aRecord depth: anInteger children: children to: ordered [
	"Add aRecord at depth anInteger to ordered, then the members of its family, one level deeper, depth first; its family entry, if it has one, names their pids."
	| members family |
	aRecord at: 'depth' put: anInteger.
	ordered add: aRecord.
	members := children at: (aRecord at: 'pid') ifAbsent: [ #() ].
	family := aRecord at: 'family' ifAbsent: [ nil ].
	(family isKindOf: Dictionary) ifTrue: [ family at: 'members' put: (members collect: [ :each | each at: 'pid' ]) asArray ].
	members do: [ :each | self add: each depth: anInteger + 1 children: children to: ordered ]
]

{ #category : #'operations - diagnostics' }
ToolSession >> collectionsDiagnostics [
	"diag.collections (ADR-021 D.7, E.1; section 29.1, section 31): RuntimeDiagnostics collections under collectionFieldNames — the collections so far, the total and the longest pause in milliseconds, the words the last collection left live, the root slots it visited —, read generically (describeRecord:named:), so an element a later runtime appends appears as field6. Counts only: no address, no object."
	^ self describeRecord: RuntimeDiagnostics collections named: self class collectionFieldNames
]

{ #category : #'operations - system' }
ToolSession >> systemDiagnostics [
	"diag.system (slice WS-E10.2, the System reporter; section 31, 29.1, 21.6): one answer with every section the view shows, built from RuntimeDiagnostics — { wordBytes, options, heap, collections, compactions, copyThreads, ledger, actors, weakReferences, levelZero, localSpace, triggers, pauses, idleTrigger, transactions, jit, tunables }. options is what the session runs with (docs/use/cli.md): the executor, its worker threads and pools, the secondary pool's workers (null without one), the seed (a label under the parallel executor), Level 0's mode, the speculation window, the ledger's capacities, the mailbox capacity, the ceiling or the fixed heap in words, the copy threads and V0 in force, the start's knee and whether it counted up, the placement and the compaction setting in force, and since slice WS-M2 the method cache (RuntimeDiagnostics methodCache: { sets, fixed, methods }). heap is the heap now (heapNow:collections:compactions:). collections, compactions, copyThreads (its steps as records), ledger, actors and weakReferences are those records under their names, read generically (describeRecord:named:, so an element a later runtime appends appears as field<n>); levelZero is diag.levelZero's record under a Level 0 form and null otherwise; localSpace the young space's groups (localSpaceDiagnostics); since slice WS-E11 the pressure counters: triggers and pauses, the collections by what asked for them and by their pause (triggersOver:, pausesOver:), idleTrigger, RuntimeDiagnostics idleTrigger's counts, transactions, the session's transaction totals, and jit, the JIT's reading (jitDiagnostics), each read generically; tunables are the settings system.set changes (tunablesOver:compactions:). Counts, names and settings only: implementation observations outside the logical lifecycle APIs and the refinement guarantee, which the page labels diagnostics."
	| workers heap collections compactions copyThreads ledger actors pools secondary mode options |
	workers := self workersDiagnostics.
	heap := self describeRecord: RuntimeDiagnostics heap named: self class heapFieldNames.
	collections := self collectionsDiagnostics.
	compactions := self describeRecord: RuntimeDiagnostics compactions named: self class compactionFieldNames.
	copyThreads := self copyThreadsDiagnostics.
	ledger := self describeRecord: RuntimeDiagnostics ledgerCounts named: self class ledgerFieldNames.
	actors := self describeRecord: RuntimeDiagnostics actorCounts named: self class actorCountNames.
	pools := ((workers at: 'pools' ifAbsent: [ #() ]) select: [ :each | each isKindOf: Dictionary ]) collect: [ :each |
		Dictionary new
			at: 'pool' put: (each at: 'pool' ifAbsent: [ nil ]);
			at: 'workers' put: (each at: 'workers' ifAbsent: [ nil ]);
			yourself ].
	secondary := pools detect: [ :each | (each at: 'pool') = 'secondary' ] ifNone: [ nil ].
	mode := RuntimeDiagnostics levelZeroMode.
	options := Dictionary new.
	options
		at: 'executor' put: (workers at: 'executor' ifAbsent: [ nil ]);
		at: 'workers' put: (workers at: 'total' ifAbsent: [ nil ]);
		at: 'pools' put: pools asArray;
		at: 'secondaryPool' put: (secondary isNil ifTrue: [ nil ] ifFalse: [ secondary at: 'workers' ]);
		at: 'seed' put: RuntimeDiagnostics seed;
		at: 'levelZero' put: mode asString;
		at: 'speculationWindow' put: RuntimeDiagnostics speculationWindow;
		at: 'ledgerCapacities' put: (Dictionary new
			at: 'children' put: (ledger at: 'childrenCapacity' ifAbsent: [ nil ]);
			at: 'endpoints' put: (ledger at: 'endpointsCapacity' ifAbsent: [ nil ]);
			at: 'actors' put: (actors at: 'capacity' ifAbsent: [ nil ]);
			at: 'leases' put: (ledger at: 'leasesCapacity' ifAbsent: [ nil ]);
			at: 'aggregates' put: (ledger at: 'aggregatesCapacity' ifAbsent: [ nil ]);
			yourself);
		at: 'mailboxCapacity' put: Actor defaultMailboxCapacity;
		at: 'ceilingWords' put: (heap at: 'ceilingWords' ifAbsent: [ nil ]);
		at: 'fixedWords' put: (heap at: 'fixedWords' ifAbsent: [ nil ]);
		at: 'copyThreads' put: (heap at: 'copyThreads' ifAbsent: [ nil ]);
		at: 'breakEvenWords' put: (heap at: 'breakEvenWords' ifAbsent: [ nil ]);
		at: 'knee' put: (copyThreads at: 'knee' ifAbsent: [ nil ]);
		at: 'countedUp' put: (copyThreads at: 'countUpMicros' ifAbsent: [ nil ]) notNil;
		at: 'placement' put: (copyThreads at: 'placement' ifAbsent: [ nil ]);
		at: 'compaction' put: (compactions at: 'setting' ifAbsent: [ nil ]);
		at: 'methodCache' put: (self describeRecord: RuntimeDiagnostics methodCache named: self class methodCacheFieldNames).
	^ Dictionary new
		at: 'wordBytes' put: 8;
		at: 'options' put: options;
		at: 'heap' put: (self heapNow: heap collections: collections compactions: compactions);
		at: 'collections' put: collections;
		at: 'compactions' put: compactions;
		at: 'copyThreads' put: copyThreads;
		at: 'ledger' put: ledger;
		at: 'actors' put: actors;
		at: 'weakReferences' put: (self describeRecord: RuntimeDiagnostics weakReferences named: self class weakReferenceNames);
		at: 'levelZero' put: (mode = #disabled ifTrue: [ nil ] ifFalse: [ self levelZeroDiagnostics ]);
		at: 'localSpace' put: self localSpaceDiagnostics;
		at: 'triggers' put: (self triggersOver: collections);
		at: 'pauses' put: (self pausesOver: collections);
		at: 'idleTrigger' put: (self describeRecord: RuntimeDiagnostics idleTrigger named: self class idleTriggerFieldNames);
		at: 'transactions' put: (self describeRecord: RuntimeDiagnostics transactions named: self class transactionFieldNames);
		at: 'jit' put: self jitDiagnostics;
		at: 'tunables' put: (self tunablesOver: heap compactions: compactions);
		yourself
]

{ #category : #'operations - system' }
ToolSession >> triggersOver: collections [
	"diag.system's triggers (ADR-032 E, E.10; slice WS-E11, the System view's group C; section 31, 29.1): the collections by what asked for them, from collections (diag.collections' record) — { threshold, requested, idle, save, backstop, localSpaceFull, layoutChange } (collectionTriggers), each a count, summing to the collections. Counts only."
	| triggers |
	triggers := Dictionary new.
	self class collectionTriggers do: [ :pair | triggers at: (pair at: 1) put: (collections at: (pair at: 2) ifAbsent: [ nil ]) ].
	^ triggers
]

{ #category : #'operations - system' }
ToolSession >> pausesOver: collections [
	"diag.system's pauses (slice WS-E11, the System view's group C; section 31, 29.1): the collections by their pause, from collections (diag.collections' record) — { below1Ms, from1To10Ms, from10To50Ms, from50To100Ms, from100Ms } (pauseBuckets), each a count, summing to the collections — and hiccups, those of 50 ms and more, the holds' measure. Counts only."
	| pauses hiccups |
	pauses := Dictionary new.
	self class pauseBuckets do: [ :pair | pauses at: (pair at: 1) put: (collections at: (pair at: 2) ifAbsent: [ nil ]) ].
	hiccups := #('from50To100Ms' 'from100Ms') inject: 0 into: [ :sum :key | | n |
		n := pauses at: key ifAbsent: [ nil ].
		n isInteger ifTrue: [ sum + n ] ifFalse: [ sum ] ].
	pauses at: 'hiccups' put: hiccups.
	^ pauses
]

{ #category : #'operations - system' }
ToolSession >> jitDiagnostics [
	"diag.system's jit (ADR-036 as amended; slice WS-E11, the System view's group D; section 31): RuntimeDiagnostics jit under jitFieldNames, read generically, its exits — while MANYTALK_JIT_STATS merges them — each { cause, count }, null otherwise. Counts only, never an address or a method."
	| record result exits |
	record := RuntimeDiagnostics jit.
	result := self describeRecord: record named: self class jitFieldNames.
	exits := record size >= 11 ifTrue: [ record at: 11 ] ifFalse: [ nil ].
	exits isArray ifTrue: [
		result at: 'exits' put: (exits collect: [ :each |
			each isArray
				ifTrue: [ self describeRecord: each named: #('cause' 'count') ]
				ifFalse: [ self jsonValue: each ] ]) asArray ].
	^ result
]

{ #category : #'operations - system' }
ToolSession >> localSpaceDiagnostics [
	"diag.system's localSpace (ADR-037; the administrator's decision D193 (6); slice WS-Y4, the System view's group B; section 31, 29.1): RuntimeDiagnostics localSpace grouped as the page shows it. Without manytalk --low-latency { on } alone, false: nothing of the local space is counted then. With it { on, inForce, words, freezes, collections, escapes, now, stops, topRows, checks }: what is in force — the budget, the live bound, the footprint bound and the size cut, in words —; the words allocated locally and the objects, the words the route left global, by reason (localGlobalReasons) and in all, and the local share of their sum (null before any word); the freezes by cause — the footprint bound's first, the fragmentation pressure D193 (6) asks the page to show, then the live bound's, an attempt's entry, an unaudited primitive (a Freeze row), a native step, the escape walk's overflow and reflection — and the words frozen whole; the local collections with their total and longest time in milliseconds, those over 1 ms, the words they marked and the frames their roots read; the escapes — the walks, the objects and words escaped, the largest walk, the escapes at the runtime's crossings —; the space now — the domains alive, the words carved in space 3, the frozen words awaiting the next global stop, the free pool's words —; the global stops that took the space, the chunk words they took, the live local words they took out (copied or evacuated: what E.3's (a') would have kept local) and the stops the space's exhaustion asked; the Freeze rows that froze the most, each { row, freezes } (B.2's audit's next candidates); and the checks' counts (foreign, violations). Counts only: never an object or an address."
	| raw record get global globalWords local rows |
	raw := RuntimeDiagnostics localSpace.
	(raw at: 1) == true ifFalse: [ ^ Dictionary new at: 'on' put: false; yourself ].
	record := self describeRecord: raw named: self class localSpaceFieldNames.
	get := [ :key | record at: key ifAbsent: [ 0 ] ].
	global := Dictionary new.
	self class localGlobalReasons do: [ :pair | global at: (pair at: 1) put: (get value: (pair at: 2)) ].
	globalWords := self class localGlobalReasons inject: 0 into: [ :sum :pair | sum + (get value: (pair at: 2)) ].
	local := get value: 'words'.
	rows := ((raw size >= 50 and: [ (raw at: 50) isArray ]) ifTrue: [ raw at: 50 ] ifFalse: [ #() ]) collect: [ :each |
		Dictionary new
			at: 'row' put: (each at: 1) asString;
			at: 'freezes' put: (each at: 2);
			yourself ].
	^ Dictionary new
		at: 'on' put: true;
		at: 'inForce' put: (Dictionary new
			at: 'budgetWords' put: (get value: 'budgetWords');
			at: 'liveBoundWords' put: (get value: 'liveBoundWords');
			at: 'footprintBoundWords' put: (get value: 'footprintBoundWords');
			at: 'sizeCutWords' put: (get value: 'sizeCutWords');
			yourself);
		at: 'words' put: (Dictionary new
			at: 'localWords' put: local;
			at: 'localObjects' put: (get value: 'objects');
			at: 'globalWords' put: globalWords;
			at: 'global' put: global;
			at: 'localShare' put: (local + globalWords = 0 ifTrue: [ nil ] ifFalse: [ local asFloat / (local + globalWords) ]);
			yourself);
		at: 'freezes' put: (Dictionary new
			at: 'footprint' put: (get value: 'freezeFootprint');
			at: 'bound' put: (get value: 'freezeBound');
			at: 'attempt' put: (get value: 'freezeAttempt');
			at: 'primitive' put: (get value: 'freezePrimitive');
			at: 'native' put: (get value: 'freezeNative');
			at: 'overflow' put: (get value: 'freezeOverflow');
			at: 'reflection' put: (get value: 'freezeReflection');
			at: 'frozenWords' put: (get value: 'frozenWords');
			yourself);
		at: 'collections' put: (Dictionary new
			at: 'count' put: (get value: 'collections');
			at: 'totalMillis' put: (get value: 'collectionNanos') / 1000000.0;
			at: 'longestMillis' put: (get value: 'longestNanos') / 1000000.0;
			at: 'overOneMs' put: (get value: 'slowCollections');
			at: 'markedWords' put: (get value: 'markedWords');
			at: 'framesRead' put: (get value: 'framesRead');
			yourself);
		at: 'escapes' put: (Dictionary new
			at: 'walks' put: (get value: 'walks');
			at: 'escapedObjects' put: (get value: 'escapedObjects');
			at: 'escapedWords' put: (get value: 'escapedWords');
			at: 'largestWalk' put: (get value: 'largestWalk');
			at: 'crossings' put: (get value: 'crossings');
			yourself);
		at: 'now' put: (Dictionary new
			at: 'domains' put: (get value: 'domains') - (get value: 'domainsEnded');
			at: 'carvedWords' put: (get value: 'carvedWords');
			at: 'frozenPendingWords' put: (get value: 'frozenPendingWords');
			at: 'poolWords' put: (get value: 'poolWords');
			yourself);
		at: 'stops' put: (Dictionary new
			at: 'stops' put: (get value: 'stops');
			at: 'chunkWords' put: (get value: 'stopChunkWords');
			at: 'copiedWords' put: (get value: 'stopWords');
			at: 'spaceFull' put: (get value: 'spaceFull');
			yourself);
		at: 'topRows' put: rows asArray;
		at: 'checks' put: (Dictionary new
			at: 'foreign' put: (get value: 'foreign');
			at: 'violations' put: (get value: 'violations');
			yourself);
		yourself
]

{ #category : #'operations - system' }
ToolSession >> heapNow: heap collections: collections compactions: compactions [
	"diag.system's heap (slice WS-E10.2; section 29.1, 31): { liveWords, thresholdWords, carvedWords, touchedWords, sideTableWords, switched, collections, lastMillis, maxMillis, totalMillis, elapsedMillis, pauseShare, compactions, compactionLastMillis, compactionMaxMillis, switches, lowSpace, lowSpaceEpisodes, lowSpaceCriticals, lowestRoomWords } — the words the last collection left live, the threshold, the carved and the touched words, the side tables' words, auto's switch, the collections with their last, longest and total pause in milliseconds, the session's wall time and the share of it in pauses (totalMillis over elapsedMillis, null before any time passed), the compactions with their last and longest pause and auto's switches, and since slice WS-LS2 the low-space level (normal, low or critical), its episodes, its entries into critical and the least room of the last episode (RuntimeDiagnostics lowSpace; ADR-032 E.11)."
	| total elapsed low |
	low := RuntimeDiagnostics lowSpace.
	total := collections at: 'totalMillis' ifAbsent: [ nil ].
	elapsed := heap at: 'elapsedMillis' ifAbsent: [ nil ].
	^ Dictionary new
		at: 'liveWords' put: (collections at: 'lastLiveWords' ifAbsent: [ nil ]);
		at: 'thresholdWords' put: (heap at: 'thresholdWords' ifAbsent: [ nil ]);
		at: 'carvedWords' put: (heap at: 'carvedWords' ifAbsent: [ nil ]);
		at: 'touchedWords' put: (heap at: 'touchedWords' ifAbsent: [ nil ]);
		at: 'sideTableWords' put: (compactions at: 'sideTableWords' ifAbsent: [ nil ]);
		at: 'switched' put: (heap at: 'switched' ifAbsent: [ nil ]);
		at: 'collections' put: (collections at: 'count' ifAbsent: [ nil ]);
		at: 'lastMillis' put: (heap at: 'lastMillis' ifAbsent: [ nil ]);
		at: 'maxMillis' put: (collections at: 'maxMillis' ifAbsent: [ nil ]);
		at: 'totalMillis' put: total;
		at: 'elapsedMillis' put: elapsed;
		at: 'pauseShare' put: ((total isNumber and: [ elapsed isInteger and: [ elapsed > 0 ] ])
			ifTrue: [ total / elapsed ]
			ifFalse: [ nil ]);
		at: 'compactions' put: (compactions at: 'compactions' ifAbsent: [ nil ]);
		at: 'compactionLastMillis' put: (compactions at: 'lastMillis' ifAbsent: [ nil ]);
		at: 'compactionMaxMillis' put: (compactions at: 'maxMillis' ifAbsent: [ nil ]);
		at: 'switches' put: (compactions at: 'switches' ifAbsent: [ nil ]);
		at: 'lowSpace' put: (low at: 1) asString;
		at: 'lowSpaceEpisodes' put: (low at: 3);
		at: 'lowSpaceCriticals' put: (low at: 4);
		at: 'lowestRoomWords' put: (low at: 8);
		yourself
]

{ #category : #'operations - system' }
ToolSession >> copyThreadsDiagnostics [
	"RuntimeDiagnostics copyThreads under copyThreadFieldNames (ADR-032 D.3 to D.5; slice WS-E10.2), its steps each { threads, words, nanos }; read generically, so the measuring build's twelfth field appears as field12."
	| record result steps |
	record := RuntimeDiagnostics copyThreads.
	result := self describeRecord: record named: self class copyThreadFieldNames.
	steps := record size >= 6 ifTrue: [ record at: 6 ] ifFalse: [ nil ].
	steps isArray ifTrue: [
		result at: 'steps' put: (steps collect: [ :each |
			each isArray
				ifTrue: [ self describeRecord: each named: self class copyThreadStepNames ]
				ifFalse: [ self jsonValue: each ] ]) asArray ].
	^ result
]

{ #category : #'operations - system' }
ToolSession >> tunablesOver: heap compactions: compactions [
	"The settings system.set changes at run time (slice WS-E10.2), each { name, option, kind, value, settable, reason } with min and max for an integer and choices for a choice: copyThreads (manytalk --gc-threads; ADR-032 B, D.4 as amended), the count in force, 1 to the processors the process may use less one (RuntimeDiagnostics heap's copyThreadsMaximum; the start's count is always taken), not settable under the reference executor with a Level 0 form — every copy at one thread, so that a seed repeats — nor in the oracle's builds (a count of 0); compaction (--gc-compact; ADR-034 B.1 as amended), the setting in force, one of compactionSettings — never where the heap holds what never from the start would (not switched, the ceiling at least twice the live words, the threshold within half the ceiling, no pages a compaction touched beyond what never holds), which system.set's refusal names."
	| count serial reason |
	count := heap at: 'copyThreads' ifAbsent: [ nil ].
	serial := (RuntimeDiagnostics workers at: 1) = #reference and: [ RuntimeDiagnostics levelZeroMode ~= #disabled ].
	reason := serial
		ifTrue: [ 'the reference executor with a Level 0 form copies every collection at one thread, so that a seed repeats' ]
		ifFalse: [ (count isInteger and: [ count > 0 ]) ifTrue: [ nil ] ifFalse: [ 'this build copies by the serial copy, the collector''s oracle' ] ].
	^ Array
		with: (Dictionary new
			at: 'name' put: 'copyThreads';
			at: 'option' put: '--gc-threads';
			at: 'kind' put: 'integer';
			at: 'value' put: count;
			at: 'min' put: 1;
			at: 'max' put: (heap at: 'copyThreadsMaximum' ifAbsent: [ self class copyThreadsMaximum ]);
			at: 'settable' put: reason isNil;
			at: 'reason' put: reason;
			yourself)
		with: (Dictionary new
			at: 'name' put: 'compaction';
			at: 'option' put: '--gc-compact';
			at: 'kind' put: 'choice';
			at: 'value' put: (compactions at: 'setting' ifAbsent: [ nil ]);
			at: 'choices' put: self class compactionSettings;
			at: 'settable' put: true;
			at: 'reason' put: nil;
			yourself)
]

{ #category : #'operations - system' }
ToolSession >> heapSample [
	"The heap's words around a requested collection (system.collectGarbage): { liveWords, carvedWords, touchedWords, thresholdWords, sideTableWords } — the live words the last collection left, the active semispace's carved words, the touched words, the threshold and the side tables' words."
	| heap |
	heap := RuntimeDiagnostics heap.
	^ Dictionary new
		at: 'liveWords' put: (RuntimeDiagnostics collections at: 4);
		at: 'carvedWords' put: (heap at: 4);
		at: 'touchedWords' put: (heap at: 5);
		at: 'thresholdWords' put: (heap at: 3);
		at: 'sideTableWords' put: (RuntimeDiagnostics compactions at: 10);
		yourself
]

{ #category : #'operations - system' }
ToolSession >> collectGarbage: args id: id [
	"system.collectGarbage { compacting? } (slice WS-E10.2; ADR-034 B.4, section 29, 31): one requested collection led by this session's process — RuntimeDiagnostics collectGarbage, or with compacting true collectGarbageCompacting, which compacts the heap in place and gives memory back under every setting but never, where it copies — answering { compacting, compacted, collections, pauseMillis, before, after }: what was asked, whether a compaction ran (the compactions' count grew: under always a plain request compacts too), the collections so far, the pause the collection took in milliseconds (heap's lastMillis after it) and the heap's words before and after it (heapSample). A control of the implementation, like the diagnostics it reads: it changes no reference semantics. badRequest for a compacting that is not a Boolean."
	| compacting before compactions count |
	compacting := args at: 'compacting' ifAbsent: [ false ].
	(compacting == true or: [ compacting == false ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'compacting must be true or false' ].
	before := self heapSample.
	compactions := RuntimeDiagnostics compactions at: 1.
	count := compacting
		ifTrue: [ RuntimeDiagnostics collectGarbageCompacting ]
		ifFalse: [ RuntimeDiagnostics collectGarbage ].
	self reply: id result: (Dictionary new
		at: 'compacting' put: compacting;
		at: 'compacted' put: (RuntimeDiagnostics compactions at: 1) > compactions;
		at: 'collections' put: count;
		at: 'pauseMillis' put: (RuntimeDiagnostics heap at: 6);
		at: 'before' put: before;
		at: 'after' put: self heapSample;
		yourself)
]

{ #category : #'operations - system' }
ToolSession >> setSystem: args id: id [
	"system.set { name, value } (slice WS-E10.2; ADR-032 B, D.4 and ADR-034 B.1 as amended; section 31): change one of the collector's settings at run time and answer { name, value, previous } — the setting in force afterwards and the one it replaced —, from the next collection on (RuntimeDiagnostics copyThreads: and compactionSetting:, each inside a world stop). copyThreads takes an Integer from 1 to copyThreadsMaximum, --gc-threads' meaning (V0's rule off; the start's count brings the start's V0 back); compaction one of compactionSettings. Refusals, before any change: badRequest for another name or a value of the wrong type or range; refused { reason: InvalidArgument, text } when the runtime refuses — the copy threads above the processors the process may use less one (but the start's count) or under the reference executor with a Level 0 form; never while auto has switched, with the ceiling below twice the live words, with the threshold past half the ceiling or with pages a compaction touched beyond what never from the start holds —, its text naming why. After either change the runtime decides auto's switch again."
	| name value |
	name := args at: 'name' ifAbsent: [ nil ].
	value := args at: 'value' ifAbsent: [ nil ].
	name = 'copyThreads' ifTrue: [
		| answer |
		(value isInteger and: [ value between: 1 and: self class copyThreadsMaximum ]) ifFalse: [
			^ self replyError: id tag: 'badRequest' text: 'copyThreads takes an Integer from 1 to ', self class copyThreadsMaximum printString ].
		answer := [ RuntimeDiagnostics copyThreads: value ] on: InvalidArgument do: [ :e | e return: e ].
		(answer isKindOf: InvalidArgument) ifTrue: [ ^ self replyClosedRefused: id reason: 'InvalidArgument' text: answer messageText ].
		^ self reply: id result: (Dictionary new
			at: 'name' put: name;
			at: 'value' put: (RuntimeDiagnostics heap at: 8);
			at: 'previous' put: answer;
			yourself) ].
	name = 'compaction' ifTrue: [
		| answer |
		(self class compactionSettings includes: value) ifFalse: [
			^ self replyError: id tag: 'badRequest' text: 'compaction takes auto, always or never' ].
		answer := [ RuntimeDiagnostics compactionSetting: value asSymbol ] on: InvalidArgument do: [ :e | e return: e ].
		(answer isKindOf: InvalidArgument) ifTrue: [ ^ self replyClosedRefused: id reason: 'InvalidArgument' text: answer messageText ].
		^ self reply: id result: (Dictionary new
			at: 'name' put: name;
			at: 'value' put: (RuntimeDiagnostics compactions at: 8) asString;
			at: 'previous' put: answer asString;
			yourself) ].
	self replyError: id tag: 'badRequest' text: 'system.set takes the name copyThreads or compaction'
]

{ #category : #'operations - server' }
ToolSession >> cancelConnection: args id: id [
	"server.cancelConnection { pid } (ADR-021 D.5; slice WS-E8.4): ask the listener actor to cancel the connection task of another tab, the one whose process has pid (as diag.processes shows it), through the cancellation capability its connection table keeps (HttpServer >> cancelConnection:); answer true once it is requested. The cancelled task unwinds at its next send, backward jump or park — its evaluation ends with the cancellation, its socket closes — and that tab reconnects. A control of the server over its own capabilities, not a debug authority: nothing of the cancelled process is read (section 28.2). Refused: badRequest without an Integer pid, unavailable without a listener, ownConnection for this session's own task (a tab does not cancel itself), notFound for a pid no connection of the server has."
	| pid answer |
	pid := args at: 'pid' ifAbsent: [ nil ].
	pid isInteger ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'server.cancelConnection needs a pid integer' ].
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor' ].
	pid = self ownPid ifTrue: [ ^ self replyError: id tag: 'ownConnection' text: 'process ', pid printString, ' serves this tab: a tab does not cancel its own connection (close the tab, or cancel it from another tab''s Processes view)' ].
	answer := [ (listener request: #cancelConnection: with: pid) value ] on: ActorUnavailable do: [ :e | e return: #unavailable ].
	answer == #cancelled ifTrue: [ ^ self reply: id result: true ].
	answer == #unavailable ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'the listener actor no longer serves' ].
	self replyError: id tag: 'notFound' text: 'no connection of this server runs in process ', pid printString
]

{ #category : #'operations - server' }
ToolSession >> ownPid [
	"The pid of this session's own process, as the diagnostics name it (ConnectionTask class >> activeProcessPid), or nil."
	^ ConnectionTask activeProcessPid
]

{ #category : #'operations - server' }
ToolSession >> stopServer: id [
	"server.stop (ADR-008, ADR-017 J): answer true, or the sentences for what the sources writer could not write into the files, which it tries for the last time here (writeOwedAtTheEnd), since the page is the one that can show them; then ask the listener actor to stop. The reply goes out first, because the stop cancels every connection task, this one included; the connection then closes, and manytalk serve exits once the listener actor has terminated. Authenticated like every operation: the WebSocket was opened with the session token."
	| missing |
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor' ].
	missing := sourcesWriter isNil ifTrue: [ #() ] ifFalse: [ [ (self askSourcesWriter: #writeOwedAtTheEnd with: #()) at: 2 ] on: Error do: [ :error | error return: #() ] ].
	self reply: id result: (missing isEmpty ifTrue: [ true ] ifFalse: [ missing ]).
	[ listener send: #stop ] on: ActorUnavailable do: [ :e | e return: nil ]
]

{ #category : #'operations - diagnostics' }
ToolSession >> ledgerDiagnostics [
	"The ten counts of RuntimeDiagnostics ledgerCounts under their names."
	| counts result |
	counts := RuntimeDiagnostics ledgerCounts.
	result := Dictionary new.
	#('children' 'childrenCapacity' 'endpoints' 'endpointsCapacity' 'pendingEndpoints' 'readyEndpoints' 'abandonedEndpoints' 'discardedUnits' 'regions' 'sharedStorages')
		doWithIndex: [ :name :index | result at: name put: (counts at: index) ].
	^ result
]

{ #category : #'operations - editing' }
ToolSession >> save: args id: id [
	"code.save { class, side, source, category, epoch? | absent? } (ADR-021 D.1, D.2, C.2; section 28.3; absent since slice WS-MV2, ADR-035 K.3: a New method pane's base — refused stale { exists: true } when the method exists by the manager's turn, applyExpectingAbsent:change:): one PackageManager apply: of a MethodSave (WS-C8.1). In the manager's turn the source is compiled as a method of the class or metaclass, the save is refused as stale when the method changed since the epoch the page read it at (any announced writer's change), and the method is installed through Behavior >> addSelector:withMethod:, which publishes the method dictionary's new version, advances the code-modification epoch and announces #methodAdded or #methodChanged; the answer is { selector, category, epoch, warnings } with the epoch read after the install. Every refusal comes before any effect and maps onto D.1's error tags (reply:refusal:): compileFailed { line, column, text }, stale { epoch }, refused { reason, properties } (a protected selector of a value class: ProtectedSemanticsError, section 1.10), notFound. A request the manager cannot be asked — inside a transaction, TransactionEffectError — is refused { reason, properties } here, and so, since slice WS-E8.2, are a save of the class side's generated initializeDeclaredBindings, which the class header derives (ADR-021 F.1; refusedDerived:), and a save addressed to a retired version (editableBehaviorFor:id:). warnings are the saved method's boundary-capture warnings since slice WS-E8.2 (methodWarningsFor:in:, MethodCompiler warningsFor:in:, worded as eval.evaluate words its own), and since slice WS-K43 a class-side name's warning that the tools go by the class's defined name, since its review that of every one of the ownStateSelectors (overrideWarningsOf:in:). With a sources writer (manytalk serve --sources-dir) the class's Tonel files are rewritten after the install (writeSourcesOf:in:categories:into:): the reply gains written, and a file not written adds a sentence to warnings; the image keeps the change either way."
	| behavior source category epoch absent categories outcome result |
	behavior := self editableBehaviorFor: args id: id.
	behavior == nil ifTrue: [ ^ self ].
	source := self stringArgument: 'source' of: args.
	source isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.save needs a source string' ].
	category := args at: 'category' ifAbsent: [ nil ].
	(category isNil or: [ category isKindOf: String ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'category must be a string or null' ].
	epoch := args at: 'epoch' ifAbsent: [ nil ].
	(epoch isNil or: [ epoch isInteger ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'epoch must be an integer or null' ].
	absent := self absentArgumentOf: args id: id.
	absent isNil ifTrue: [ ^ self ].
	(absent and: [ epoch notNil ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'a save names the epoch it read the method at, or absent for a new method: not both' ].
	(self isSaveOfGeneratedMethod: source in: behavior) ifTrue: [ ^ self refusedDerived: id ].
	(self applicationPackages ifNotNil: [ :application | | selector |
		selector := [ (Parser parseMethod: source) selector ] on: Error do: [ :error | error return: nil ].
		selector ifNotNil: [ self kernelRefusalOfMethod: selector in: behavior category: (self categorySymbol: category) application: application ] ])
			ifNotNil: [ :text | ^ self replyRefusedKernel: id text: text properties: { Behavior nameOf: behavior } ].
	categories := sourcesWriter isNil ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: (Behavior instanceSideOf: behavior) ].
	outcome := [ self applyExpectingAbsent: absent change: (MethodSave behavior: behavior source: source category: (self categorySymbol: category) epoch: epoch) ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	(absent and: [ outcome isRefusal and: [ outcome tag == #stale ] ]) ifTrue: [
		^ self replyExists: id text: (Behavior nameOf: behavior) asString, ' >> ', (self selectorOfSource: source), ' exists in the image, and a new method''s save expects none: nothing changed — compare the two' ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := Dictionary new
		at: 'selector' put: outcome selector asString;
		at: 'category' put: (outcome category ifNil: [ nil ] ifNotNil: [ :each | each asString ]);
		at: 'epoch' put: outcome epoch;
		at: 'warnings' put: outcome warnings asArray, (self methodWarningsFor: source in: behavior), (self blockBodyWarningsOf: source classSide: (Behavior isMeta: behavior)), (self overrideWarningsOf: outcome selector in: behavior);
		yourself.
	self writeSourcesOf: outcome selector in: behavior categories: categories into: result.
	self journalFilesOfResult: result change: outcome.
	self reply: id result: result
]

{ #category : #'operations - tests' }
ToolSession >> runTests: args id: id [
	"test.run { package?, class?, selector?, kernel?, timeoutMillis? } (ADR-035 E.3; slice WS-MC2): run tests in this live image, in a turn of a durable session's evaluator — so that it is cancelled as an evaluation is —, each with TestRunner isolated, the fork of a TaskScope of its own, its outcome recorded as data, under a time limit (timeoutMillis, 10 s by default, manytalk test's under --parallel), with manytalk test's hygiene between tests (TestRunner >> beHygienic). The selection (testClassesFor:...): by default the test classes of the application's packages (B.4); a package or a class names its tests — the kernel's too, which the default leaves out —, a selector narrows the classes' tests to it, and kernel true adds every test class of the kernel's packages to the default. Answers { passed, failed, errors, skipped, selected, listed, unlisted, limitMillis, millis, tests: [{ name, outcome, message, stack, millis }], stillRunning?, note? }: name Package.Class>>selector, outcome passed, failed, error or skipped, the message cut at testMessageLimit characters, the stack the failure's frames as text (nil for a pass or a skip), at most testListLimit tests listed — every failure, error and skip before the passes that fill the list, in the order they ran —, stillRunning the tests cancelled at their limit whose cleanup has not ended, with their processes (slice WS-LIM): the run went on beside them. The run passes the change journal's one seam (journalTestRun:counts:outcome:) with its selection and counts — #succeeded once it ran to its end, #cancelled as a cancelled run unwinds, #failed when the runner itself failed —, and it runs under ChangeJournal origin bound to this session's origin, so that what its tests change carries the workspace's handle. A workspace's evaluator writes its progress into the control cell's fifth to eleventh cells (noteTest:index:of:, noteTestsDone:counts:next:): the tests done, the tests selected, the running test's name — at a test's end the next one's, written before the count (slice WS-K31) — and the counts so far, which the MCP endpoint reports as progress and, when its cap or a cancel ends the run, as the partial counts. Refused before any test runs: badRequest for a mistyped argument, notFound for a package, class or selector that names no test."
	| package className selector kernel limit classes cases records runner text started var failure var finished |
	package := args at: 'package' ifAbsent: [ nil ].
	className := args at: 'class' ifAbsent: [ nil ].
	selector := args at: 'selector' ifAbsent: [ nil ].
	kernel := args at: 'kernel' ifAbsent: [ nil ].
	limit := args at: 'timeoutMillis' ifAbsent: [ nil ].
	((package isNil or: [ package isKindOf: String ]) and: [ (className isNil or: [ className isKindOf: String ]) and: [ selector isNil or: [ selector isKindOf: String ] ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'test.run takes package, class and selector as strings' ].
	(kernel isNil or: [ kernel == true or: [ kernel == false ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'kernel must be true or false' ].
	(limit isNil or: [ limit isInteger and: [ limit >= 1 ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'timeoutMillis must be a positive Integer: the time limit of each test' ].
	classes := self testClassesFor: package class: className kernel: kernel == true application: (self applicationPackagesFor: args) id: id.
	classes isNil ifTrue: [ ^ self ].
	cases := TestRunner casesOf: classes selector: selector.
	(selector notNil and: [ cases isEmpty and: [ classes notEmpty ] ]) ifTrue: [
		^ self replyError: id tag: 'notFound' text: 'no test selected is named ', selector, ': name the selector of a test method (test...)' ].
	records := OrderedCollection new.
	runner := TestRunner isolated beHygienic limitMillis: (limit ifNil: [ self class testLimitMillis ]) clock: SystemClock.
	(self testGraceMillisFor: args) ifNotNil: [ :grace | runner graceMillis: grace ].
	runner whenStarting: [ :case :index :total | self noteTest: case index: index of: total ].
	runner whenEnded: [ :case :outcome :message :stack :millis |
		records add: (self describeTest: case outcome: outcome message: message stack: stack millis: millis).
		self
			noteTestsDone: records size
			counts: (self countsOf: runner result)
			next: (records size < cases size ifTrue: [ cases at: records size + 1 ] ifFalse: [ nil ]).
		runner stillRunning isEmpty ifFalse: [ self noteTestsStillRunning: runner stillRunning ] ].
	text := self selectionTextOf: args.
	started := SystemClock monotonicMillis.
	failure := nil.
	finished := false.
	[ [ self asEvaluationDo: [ runner runCases: cases ] ]
		on: Error
		do: [ :error |
			failure := self failureText: error.
			error return: nil ].
	  "As in evaluate:id: (slice WS-LIM): a cancel that waited is accepted here, and the one entry is written in the cleanup."
	  Processor checkCancellation.
	  finished := true ]
		ensure: [
			self
				journalTestRun: text
				counts: (self countsOf: runner result)
				outcome: (finished ifFalse: [ #cancelled ] ifTrue: [ failure isNil ifTrue: [ #succeeded ] ifFalse: [ #failed ] ]).
			self noteTestsStillRunning: runner stillRunning.
			self clearTestProgress ].
	failure isNil ifFalse: [ ^ self replyError: id tag: 'unavailable' text: 'the test run failed: ', failure ].
	self reply: id result: (self testRunAnswerOf: runner result records: records selected: cases size limit: runner limitMillis millis: SystemClock monotonicMillis - started stillRunning: runner stillRunning note: (classes isEmpty ifTrue: [ self emptySelectionNoteFor: package class: className ] ifFalse: [ nil ]))
]

{ #category : #'operations - tests' }
ToolSession >> applicationPackagesFor: args [
	"The application's package names the default selection of test.run takes (ADR-035 B.4, E.3): this session's (applicationPackages), nil without a project. A workspace's evaluator, which holds no sources writer, reads them from the request instead (ToolEvaluator), as the front process forwarded it."
	^ self applicationPackages
]

{ #category : #'operations - tests' }
ToolSession >> forwardedTestRun: args id: id [
	"The text of a test.run request as the front process forwards it to its evaluator: args with application, the application's package names as Strings (or null without a project), which the evaluator, holding no sources writer, cannot ask for itself, and since slice WS-LIM with graceMillis, two fifths of cancelGraceMillis — the runner's 2 s of the session's 5 —, so that a cancelled run whose test does not end answers before I give it up."
	| forwarded application |
	forwarded := Dictionary new.
	args keysAndValuesDo: [ :key :value | forwarded at: key put: value ].
	application := self applicationPackages.
	forwarded at: 'application' put: (application isNil ifTrue: [ nil ] ifFalse: [ (application collect: [ :each | each asString ]) asArray ]).
	forwarded at: 'graceMillis' put: self cancelGraceMillis * 2 // 5.
	^ Json render: (Dictionary new
		at: 'id' put: id;
		at: 'op' put: 'test.run';
		at: 'args' put: forwarded;
		yourself)
]

{ #category : #'operations - tests' }
ToolSession >> testClassesFor: aPackageOrNil class: aClassNameOrNil kernel: aBoolean application: someApplicationPackagesOrNil id: id [
	"The test classes test.run selects (ADR-035 E.3), or nil after replying the refusal: a class named — a concrete TestCase subclass bound to its name, in the package named when one is —, else a package's test classes, else the application's packages' (none without a project) and with kernel true every package's."
	aClassNameOrNil isNil ifFalse: [ | class |
		class := self boundClassNamed: aClassNameOrNil.
		(class ~~ nil and: [ ((Behavior withAllSuperclassesOf: class) anySatisfy: [ :each | each == TestCase ]) and: [ class isAbstract not ] ]) ifFalse: [
			self replyError: id tag: 'notFound' text: 'no test class ', aClassNameOrNil, ' is bound in this image: name a concrete subclass of TestCase'.
			^ nil ].
		(aPackageOrNil notNil and: [ ((Behavior packageOf: class) ifNil: [ '' ]) asString ~= aPackageOrNil ]) ifTrue: [
			self replyError: id tag: 'notFound' text: 'the test class ', aClassNameOrNil, ' is not in the package ', aPackageOrNil.
			^ nil ].
		^ Array with: class ].
	aPackageOrNil isNil ifFalse: [ | found |
		found := TestRunner testClassesIn: (Array with: aPackageOrNil).
		(found isEmpty and: [ (self registeredPackageNames includes: aPackageOrNil) not ]) ifTrue: [
			self replyError: id tag: 'notFound' text: 'no package ', aPackageOrNil, ' is in this image'.
			^ nil ].
		^ found ].
	aBoolean ifTrue: [ ^ TestRunner testClassesIn: nil ].
	(someApplicationPackagesOrNil isNil or: [ someApplicationPackagesOrNil isEmpty ]) ifTrue: [ ^ #() ].
	^ TestRunner testClassesIn: someApplicationPackagesOrNil
]

{ #category : #'operations - tests' }
ToolSession >> emptySelectionNoteFor: aPackageOrNil class: aClassNameOrNil [
	"What test.run says when its selection holds no test class: a package named that has none, or the default selection without one — none without a project."
	aPackageOrNil isNil ifFalse: [ ^ 'the package ', aPackageOrNil, ' has no test class' ].
	^ 'no test class in the application''s packages (none without a project): name a package or a class, or pass kernel true for the kernel''s tests'
]

{ #category : #'operations - tests' }
ToolSession >> selectionTextOf: args [
	"A test run's selection as the journal's entry keeps it: the selection arguments given, as JSON ({} for the default: the application's tests)."
	| selection |
	selection := Dictionary new.
	#('package' 'class' 'selector' 'kernel' 'timeoutMillis') do: [ :key |
		(args at: key ifAbsent: [ nil ]) ifNotNil: [ :value | selection at: key put: value ] ].
	^ Json render: selection
]

{ #category : #'operations - tests' }
ToolSession >> countsOf: aTestResult [
	"{ passed. failed. errors. skipped }, as the journal's entry keeps them."
	^ Array with: aTestResult passedCount with: aTestResult failureCount with: aTestResult errorCount with: aTestResult skippedCount
]

{ #category : #'operations - tests' }
ToolSession >> describeTest: aTestCase outcome: aSymbol message: aStringOrNil stack: someLinesOrNil millis: anIntegerOrNil [
	"One test as test.run lists it: { name, outcome, message, stack, millis }, the message cut at testMessageLimit characters with a mark saying how much was cut."
	^ Dictionary new
		at: 'name' put: aTestCase qualifiedName;
		at: 'outcome' put: (aSymbol == #error ifTrue: [ 'error' ] ifFalse: [ aSymbol asString ]);
		at: 'message' put: (aStringOrNil isNil ifTrue: [ nil ] ifFalse: [ self cut: aStringOrNil asString at: self class testMessageLimit ]);
		at: 'stack' put: someLinesOrNil;
		at: 'millis' put: anIntegerOrNil;
		yourself
]

{ #category : #'operations - tests' }
ToolSession >> cut: aString at: aLimit [
	"aString, or its first aLimit characters and a mark saying how many were cut."
	aString size <= aLimit ifTrue: [ ^ aString ].
	^ (aString copyFrom: 1 to: aLimit), '… (', (aString size - aLimit) printString, ' more characters cut)'
]

{ #category : #'operations - tests' }
ToolSession >> testRunAnswerOf: aTestResult records: someRecords selected: aCount limit: aLimitMillis millis: someMillis stillRunning: someItems note: aNoteOrNil [
	"test.run's answer: the counts, the tests listed — at most testListLimit, every failure, error and skip kept before the passes that fill the list, in the order they ran — and how many were not; since slice WS-LIM, when a test cancelled at its limit has not ended, stillRunning (describeStillRunning:), so that a failure of a later test beside it can be told."
	| listed answer |
	listed := self listOfTests: someRecords.
	answer := Dictionary new
		at: 'passed' put: aTestResult passedCount;
		at: 'failed' put: aTestResult failureCount;
		at: 'errors' put: aTestResult errorCount;
		at: 'skipped' put: aTestResult skippedCount;
		at: 'selected' put: aCount;
		at: 'listed' put: listed size;
		at: 'unlisted' put: someRecords size - listed size;
		at: 'limitMillis' put: aLimitMillis;
		at: 'millis' put: someMillis;
		at: 'tests' put: listed;
		yourself.
	aNoteOrNil isNil ifFalse: [ answer at: 'note' put: aNoteOrNil ].
	someItems isEmpty ifFalse: [ answer at: 'stillRunning' put: (self describeStillRunning: someItems) ].
	^ answer
]

{ #category : #'operations - tests' }
ToolSession >> describeStillRunning: someItems [
	"TestRunner >> stillRunning's items as stillRunning lists them (slice WS-LIM): an Array of { test, pid, process }, the test's name beside the process that still runs it."
	^ (someItems collect: [ :each | Dictionary new at: 'test' put: (each at: 1); at: 'pid' put: (each at: 2); at: 'process' put: (each at: 3); yourself ]) asArray
]

{ #category : #'operations - tests' }
ToolSession >> noteTestsStillRunning: someItems [
	"After each test once one was left, and at the run's end, however it ended (slice WS-LIM): the tests the run left running, in the control cell's twelfth cell as the JSON text of stillRunning, nil for none — what the MCP endpoint adds to a cancelled run's partial counts, since such a run answers no result, and one I give up has not come to its end."
	(control notNil and: [ control size >= 12 ]) ifFalse: [ ^ self ].
	control at: 12 put: (someItems isEmpty ifTrue: [ nil ] ifFalse: [ Json render: (self describeStillRunning: someItems) ])
]

{ #category : #'operations - tests' }
ToolSession >> testGraceMillisFor: args [
	"How long a cancelled test of a run has to end before the runner leaves it, or nil for the runner's own (TestRunner class >> graceMillis). A durable session's evaluator reads it from the request its front process forwarded (ToolEvaluator)."
	^ nil
]

{ #category : #'operations - tests' }
ToolSession >> listOfTests: someRecords [
	"At most testListLimit of someRecords, in their order: every one that did not pass (up to the limit), and the passes that fill the rest."
	| limit var failing var passes |
	limit := self class testListLimit.
	someRecords size <= limit ifTrue: [ ^ someRecords asArray ].
	failing := (someRecords reject: [ :each | (each at: 'outcome') = 'passed' ]) size min: limit.
	passes := limit - failing.
	^ (someRecords select: [ :each |
		(each at: 'outcome') = 'passed'
			ifTrue: [ passes > 0 and: [ passes := passes - 1. true ] ]
			ifFalse: [ failing > 0 and: [ failing := failing - 1. true ] ] ]) asArray
]

{ #category : #'operations - tests' }
ToolSession >> noteTest: aTestCase index: anInteger of: aTotal [
	"Progress for the MCP endpoint (ADR-035 E.4): a workspace's evaluator writes the tests selected and the running test's name into its control cell's sixth and seventh cells, and at the first then none done yet into the fifth; a session whose cell has no such cells writes nothing. The count is written last, as noteTestsDone:counts:next: says why (slice WS-K31)."
	(control notNil and: [ control size >= 11 ]) ifFalse: [ ^ self ].
	control at: 6 put: aTotal.
	control at: 7 put: aTestCase qualifiedName.
	anInteger = 1 ifTrue: [ control at: 5 put: 0 ]
]

{ #category : #'operations - tests' }
ToolSession >> noteTestsDone: anInteger counts: someCounts next: aTestCaseOrNil [
	"Progress for the MCP endpoint at a test's end: in the control cell's eighth to eleventh cells { passed. failed. errors. skipped } so far — the partial counts a run's reply carries when its cap or a cancel ends it (ADR-035 E.4) —, in its seventh the name of the test that runs next, aTestCaseOrNil (nil after the last), and then the tests done in its fifth. The count comes last because the endpoint reads it first and the name after it (McpEndpoint >> serveTestRun:), each cell access one linearizable event (SharedStorage): a count it reads is never paired with the name of a test that already ended. Slice WS-K31: the count used to be written here and the next test's name only at that test's start, and an endpoint slice in between sent the ended test's name as the running one — and never the next test's while it ran, since progress follows only a new count."
	(control notNil and: [ control size >= 11 ]) ifFalse: [ ^ self ].
	1 to: 4 do: [ :index | control at: 7 + index put: (someCounts at: index) ].
	control at: 7 put: (aTestCaseOrNil isNil ifTrue: [ nil ] ifFalse: [ aTestCaseOrNil qualifiedName ]).
	control at: 5 put: anInteger
]

{ #category : #'operations - tests' }
ToolSession >> clearTestProgress [
	"No test runs any more: the running test's name, the control cell's seventh cell, cleared, whatever ended the run; the tests done and the counts stay for the endpoint, which clears them before it sends the next run."
	(control notNil and: [ control size >= 11 ]) ifFalse: [ ^ self ].
	control at: 7 put: nil
]

{ #category : #'operations - project' }
ToolSession >> applicationPackages [
	"Under manytalk serve --project (ADR-035 B.4, B.5; slice WS-AP1): the names of the application's packages, a read-only Array of Symbols, as the sources writer holds them (SourcesWriter >> applicationPackages); nil without a project — no sources writer, or one that is not confined —, when every change the browser makes is the image's own and the writer writes what it wrote. A writer that cannot be asked answers #(): the changes of the kernel are refused, since the session cannot tell they would be allowed."
	sourcesWriter isNil ifTrue: [ ^ nil ].
	^ [ self askSourcesWriter: #applicationPackages with: #() ] on: Error do: [ :error | error return: #() ]
]

{ #category : #'operations - project' }
ToolSession >> isKernelPackage: aPackageName among: someApplicationPackages [
	"Under a project (ADR-035 B.5): whether aPackageName, a String or a Symbol, is a package of the kernel's root — a package the image was built with (Smalltalk packages, the records of the manifests) that is not one of someApplicationPackages. A package defined at run time is the application's: it has no other root (B.4). nil, a class's package when it has none, is no package of the kernel."
	| name |
	aPackageName isNil ifTrue: [ ^ false ].
	name := aPackageName asSymbol.
	^ (self isBuiltPackage: name) and: [ (someApplicationPackages includes: name) not ]
]

{ #category : #'operations - project' }
ToolSession >> isBuiltPackage: aSymbol [
	"Whether the image was built with a package of this name (Smalltalk packages, which never changes while the image runs: read once)."
	builtPackages isNil ifTrue: [ builtPackages := (Smalltalk packages collect: [ :each | each name asSymbol ]) asSet ].
	^ builtPackages includes: aSymbol
]

{ #category : #'operations - project' }
ToolSession >> extensionPackageOf: aCategoryOrNil [
	"The package an extension category names — *Package, or *Package-protocol: the longest package name PackageManager knows that fits —, or nil for a category that is not one, or names no package."
	(self isExtensionCategory: aCategoryOrNil) ifFalse: [ ^ nil ].
	^ (PackageManager packageOfCategory: aCategoryOrNil) ifNotNil: [ :package | package asString ]
]

{ #category : #'operations - project' }
ToolSession >> packageOfMethodIn: aBehavior category: aCategoryOrNil [
	"The package a method of aBehavior filed under aCategoryOrNil belongs to, the package whose file holds it: the one its extension category names (*Package, Tonel's convention), else its class's (ADR-035 B.5: a method belongs to the kernel unless it is filed under an extension category of an application package)."
	^ (self extensionPackageOf: aCategoryOrNil) ifNil: [ (Behavior packageOf: aBehavior) ]
]

{ #category : #'operations - project' }
ToolSession >> kernelRefusalOfMethod: aSelector in: aBehavior category: aCategoryOrNil application: someApplicationPackages [
	"Under a project (ADR-035 B.5, the administrator's decision D119 question 4: overrides refused): why saving the method aSelector into aBehavior filed under aCategoryOrNil would change what the kernel's root defines — the selector names a method of the kernel there, under any category, or the new category would file the method into a kernel package's file —, or nil when the save is the application's. The text says how to make the change instead."
	| existing target |
	existing := Behavior methodOf: aBehavior at: aSelector.
	existing isNil ifFalse: [ | owner |
		owner := self packageOfMethodIn: aBehavior category: existing category.
		(self isKernelPackage: owner among: someApplicationPackages) ifTrue: [
			^ (Behavior nameOf: aBehavior) asString, ' >> ', aSelector asString, ' is a method of the kernel''s package ', owner asString, ': under a project it is never saved over, under any category, since an override would change the kernel for every process of the image and the next build would refuse the method two files define. Define a method of a selector of your own instead, under an extension category of an application package (', (self extensionCategoryExampleFrom: someApplicationPackages), ')' ] ].
	target := self packageOfMethodIn: aBehavior category: aCategoryOrNil.
	(self isKernelPackage: target among: someApplicationPackages) ifTrue: [
		^ 'a method filed under ', (aCategoryOrNil ifNil: [ 'no category' ] ifNotNil: [ :each | each asString ]), ' in ', (Behavior nameOf: aBehavior) asString, ' would belong to the kernel''s package ', target asString, ', whose files a project never writes: file it under an extension category of an application package (', (self extensionCategoryExampleFrom: someApplicationPackages), '), which writes it to that package''s ', (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asString, '.extension.st' ].
	(existing isNil and: [ self isKernelPackage: (Behavior packageOf: aBehavior) among: someApplicationPackages ]) ifTrue: [
		(self superclassOf: aBehavior then: [ :superclass | Behavior lookupSelector: aSelector in: superclass ] else: nil) ifNotNil: [ :inherited | | owner |
			owner := self packageOfMethodIn: inherited methodClass category: inherited category.
			(self isKernelPackage: owner among: someApplicationPackages) ifTrue: [
				^ (Behavior nameOf: aBehavior) asString, ' >> ', aSelector asString, ' would override ', (Behavior nameOf: inherited methodClass) asString, ' >> ', aSelector asString, ', a method of the kernel''s package ', owner asString, ': an extension of a kernel class adds only a selector the class does not understand from the kernel, since an override in effect would change the kernel for every process of the image. Choose a selector of your own' ] ] ].
	^ nil
]

{ #category : #'operations - project' }
ToolSession >> kernelRefusalOfMethods: someTriples forClassNamed: aName application: someApplicationPackages [
	"Under a project: why the methods that come with a class, { side. source. category } or with the name of a class below it, would change what the kernel has or go into none of the project's files, a star in a category naming a package of the kernel (kernelRefusalOfMethod:in:category:application: has the same of a method saved by itself); nil where they don't. All of them are named."
	| wrong |
	wrong := someTriples select: [ :each | self isKernelPackage: (self extensionPackageOf: (each at: 3)) among: someApplicationPackages ].
	wrong isEmpty ifTrue: [ ^ nil ].
	^ (wrong inject: '' into: [ :text :each | | selector |
		selector := [ (Parser parseMethod: (each at: 2)) selector asString ] on: Error do: [ :error | error return: 'a method that does not parse' ].
		text, (text isEmpty ifTrue: [ '' ] ifFalse: [ ', ' ]), (each size = 3 ifTrue: [ aName ] ifFalse: [ each at: 4 ]) asString, ((each at: 1) == #class ifTrue: [ ' class >> ' ] ifFalse: [ ' >> ' ]), selector, ' in `', (each at: 3) asString, '`' ]),
		': a category with the star of a package of the kernel, whose files a project never writes, so that the method would be in no file. Write a protocol without a star, or the star of a package of yours (', (self extensionCategoryExampleFrom: someApplicationPackages), ')'
]

{ #category : #'operations - project' }
ToolSession >> extensionCategoryExampleFrom: someApplicationPackages [
	"An extension category of the application's first package, for a refusal's fix: *Shapes."
	someApplicationPackages isEmpty ifTrue: [ ^ '*<your package>' ].
	^ '*', (someApplicationPackages at: 1) asString
]

{ #category : #'operations - project' }
ToolSession >> kernelRefusalOfRemoving: someSelectors from: aBehavior application: someApplicationPackages [
	"Under a project (ADR-035 B.5): why removing the methods someSelectors of aBehavior would change what the kernel's root defines — one of them is a method of the kernel —, or nil. A selector aBehavior does not define is passed over (the removal answers notFound for it)."
	someSelectors do: [ :selector | | method |
		method := Behavior methodOf: aBehavior at: selector asSymbol.
		method isNil ifFalse: [ | owner |
			owner := self packageOfMethodIn: aBehavior category: method category.
			(self isKernelPackage: owner among: someApplicationPackages) ifTrue: [
				^ (Behavior nameOf: aBehavior) asString, ' >> ', selector asString, ' is a method of the kernel''s package ', owner asString, ': under a project the kernel''s methods are never removed, so nothing was removed' ] ] ].
	^ nil
]

{ #category : #'operations - project' }
ToolSession >> kernelRefusalOfPackage: aPackageName change: aString application: someApplicationPackages [
	"Under a project (ADR-035 B.5): the refusal of aString — a class defined into, moved into or out of, versioned in or removed from a package, or the package removed — when aPackageName is a package of the kernel's root, or nil."
	(self isKernelPackage: aPackageName among: someApplicationPackages) ifFalse: [ ^ nil ].
	^ aString, ' would change the kernel''s package ', aPackageName asString, ', which a project never changes: its classes, their headers and versions, and its package record are the release''s'
]

{ #category : #'operations - project' }
ToolSession >> replyRefusedKernel: id text: aString properties: someStrings [
	"refused { reason: kernel, properties, text } (ADR-035 B.5): a change of what the kernel's root defines, refused before effect under a project; the browser shows the text with the properties and the reason."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'refused';
		at: 'text' put: aString;
		at: 'reason' put: 'kernel';
		at: 'properties' put: (someStrings collect: [ :each | each asString ]) asArray;
		yourself)
]

{ #category : #'operations - editing' }
ToolSession >> methodWarningsFor: aSource in: aBehavior [
	"The boundary-capture warnings of a saved method — MethodCompiler warningsFor:in:, BoundaryRules over the boundary operations the image declares (the in-image compiler's twin of the doits' Compiler warningsFor:; ADR-021's notes of slices B6.3 and E8.2) —, each worded as eval.evaluate words its own: 'line L:C: message'. The façade analyses no source without a block literal and reads the declarations of the selectors the method sends alone (BoundaryRules tableFromImageFor:, the table slice WS-E8.2 built here as boundaryTableFor: and slice WS-K7 moved into Kernel-Compiler, one implementation for the session and the façade), where BoundaryRules tableFromImage reads every method of the image — a tenth of a second in a release build, minutes under a debug build's collector stress —: the same warnings, since the analysis asks its table for the method's own sends only (BoundaryRules >> specOf:). None when they cannot be had (a source that does not compile)."
	^ [ ((MethodCompiler warningsFor: aSource in: aBehavior) collect: [ :each | 'line ' , each ]) asArray ]
		on: Error
		do: [ :error | error return: #() ]
]

{ #category : #'operations - editing' }
ToolSession >> blockBodyWarningsOf: aSource classSide: aBoolean [
	"The warning of a saved method whose whole body is one block literal, in an Array, or none: nobody
	evaluates the block, so the method answers its receiver — but for a primitive's, whose body is its
	fallback. It is what a source in a Tonel file's form, selector [ statements ], compiles to; a
	source is the selector line and the bare body. A source without a bracket is not parsed."
	(aSource includes: $[) ifFalse: [ ^ #() ].
	^ [ | node |
		node := Parser parseMethod: aSource.
		(node primitivePragma isNil and: [ node temporaries isEmpty and: [ node statements size = 1 and: [ node statements first isBlockNode ] ] ])
			ifTrue: [ { (aBoolean ifTrue: [ 'class >> ' ] ifFalse: [ '' ]), node selector asString, ': the whole body is one block, which nothing evaluates, so the method answers self: write the statements without the brackets of a Tonel file' } ]
			ifFalse: [ #() ] ]
		on: Error
		do: [ :error | error return: #() ]
]

{ #category : #'operations - editing' }
ToolSession >> isSaveOfGeneratedMethod: aSource in: aBehavior [
	"Whether a save of aSource into aBehavior would replace the class side's generated initializeDeclaredBindings (isGeneratedMethod:): aBehavior a metaclass whose method of that selector the class header generated, and aSource the unary method of that selector (its pattern is the selector alone)."
	| text rest |
	(Behavior isMeta: aBehavior) ifFalse: [ ^ false ].
	((Behavior methodOf: aBehavior at: #initializeDeclaredBindings)
		ifNil: [ false ]
		ifNotNil: [ :method | self isGeneratedMethod: method ]) ifFalse: [ ^ false ].
	text := aSource trimmed.
	(text beginsWith: 'initializeDeclaredBindings') ifFalse: [ ^ false ].
	rest := text copyFrom: 'initializeDeclaredBindings' size + 1 to: text size.
	^ rest isEmpty or: [ (rest first isLetter or: [ rest first isDigit or: [ rest first = $_ or: [ rest first = $: ] ] ]) not ]
]

{ #category : #'operations - editing' }
ToolSession >> refusedDerived: id [
	"refused { reason: null, properties: [initializeDeclaredBindings] } (ADR-021 F.1; slice WS-E8.2): the class side's initializeDeclaredBindings is generated from the class header's class-side declarations — by the boot, by classDefine for a class defined at run time and again by classUpdate —, so the browser shows it derived and neither saves nor removes it; the header is what changes it."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'refused';
		at: 'text' put: 'initializeDeclaredBindings is generated from the class header: it is derived, never saved or removed — change the class-side declarations of the header instead';
		at: 'reason' put: nil;
		at: 'properties' put: #('initializeDeclaredBindings');
		yourself)
]

{ #category : #'operations - editing' }
ToolSession >> categorySymbol: aStringOrNil [
	"The protocol a save files its method under: nil for no category (null, an empty string or the browser's 'as yet unclassified'), else the Symbol."
	(aStringOrNil isNil or: [ aStringOrNil trimmed isEmpty or: [ aStringOrNil = 'as yet unclassified' ] ]) ifTrue: [ ^ nil ].
	^ aStringOrNil asSymbol
]

{ #category : #'operations - editing' }
ToolSession >> removeMethod: args id: id [
	"code.removeMethod { class, side, selector } → { epoch } (ADR-021 D.1, C.2; section 28.3): one PackageManager apply: of a MethodRemoval (WS-C8.1) — in the manager's turn Behavior >> removeSelector: removes the class's own method, the primitive advances the code-modification epoch and the extension announces #methodRemoved —; notFound when the class does not define the selector itself, refused { reason, properties } when the removal is refused before effect (inside a transaction, TransactionEffectError; since slice WS-E8.2 the class side's generated initializeDeclaredBindings, derived from the header, and a method of a retired version)."
	| behavior selector categories outcome result |
	behavior := self editableBehaviorFor: args id: id.
	behavior == nil ifTrue: [ ^ self ].
	selector := self stringArgument: 'selector' of: args.
	selector isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.removeMethod needs a selector string' ].
	((Behavior isMeta: behavior) and: [ selector = 'initializeDeclaredBindings' and: [
		(Behavior methodOf: behavior at: #initializeDeclaredBindings) ifNil: [ false ] ifNotNil: [ :method | self isGeneratedMethod: method ] ] ])
		ifTrue: [ ^ self refusedDerived: id ].
	(self applicationPackages ifNotNil: [ :application | self kernelRefusalOfRemoving: { selector } from: behavior application: application ])
		ifNotNil: [ :text | ^ self replyRefusedKernel: id text: text properties: { selector } ].
	categories := sourcesWriter isNil ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: (Behavior instanceSideOf: behavior) ].
	outcome := [ self applyCodeChange: (MethodRemoval behavior: behavior selector: selector asSymbol) ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: selector asSymbol ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := Dictionary new at: 'epoch' put: outcome epoch; yourself.
	self writeSourcesOf: selector asSymbol in: behavior categories: categories into: result.
	self journalFilesOfResult: result change: outcome.
	self reply: id result: result
]

{ #category : #'operations - editing' }
ToolSession >> removeProtocol: args id: id [
	"code.removeProtocol { class, side, protocol, selectors? } → { protocol, removed, epoch } (slice WS-E10.1): the browser's Remove protocol of a protocol with methods, as VisualWorks and Pharo remove one — every method of the side filed under it (Behavior >> selectorsInProtocol:; as yet unclassified, the methods without a category) removed in selector order, each one PackageManager apply: of a MethodRemoval as code.removeMethod applies it, with its change record (#methodRemoved) and, under manytalk serve --sources-dir, the class's files rewritten after it (writeSourcesOf:in:categories:into:; the reply's written and warnings) —; removed lists the selectors removed and epoch is the last removal's. A protocol is its methods' categories (ADR-005): one without a method exists in no class, only in a browser's session, which keeps and removes such a one itself, and is notFound here. Every check comes before the first removal, so that a protocol the session refuses keeps all its methods: refused { reason, properties } for a retired version (editableBehaviorFor:id:) and for a protocol that holds the class side's generated initializeDeclaredBindings, which the header derives and code.removeMethod refuses to remove (ADR-021 F.1; properties [initializeDeclaredBindings]); stale { selectors } when selectors — the methods the page counted when it asked for the confirmation — are not the protocol's methods now (another tab added or removed one), so that nothing the user was not asked about is removed. A method that went meanwhile (notFound) is passed over. A removal refused once others were applied — another writer came between the checks and the removals, which are a turn of the manager each — stops the walk: refused, its text naming the methods removed and those kept, with removed (reply:protocol:removed:of:refusedAt:text:reason:). badRequest for a missing or mistyped argument; refused inside a transaction, before effect, as code.removeMethod is."
	| behavior protocol confirmed selectors categories removed outcomes var epoch result |
	behavior := self editableBehaviorFor: args id: id.
	behavior == nil ifTrue: [ ^ self ].
	protocol := self stringArgument: 'protocol' of: args.
	(protocol isNil or: [ protocol isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.removeProtocol needs a protocol string' ].
	confirmed := args at: 'selectors' ifAbsent: [ nil ].
	(confirmed isNil or: [ confirmed isArray and: [ confirmed allSatisfy: [ :each | each isKindOf: String ] ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'selectors must be an array of strings: the methods of the protocol the page asked about' ].
	selectors := Behavior selectorsIn: behavior protocol: protocol.
	selectors isEmpty ifTrue: [ ^ self replyError: id tag: 'notFound' text: (Behavior nameOf: behavior) asString, ' has no method in the protocol ', protocol, ': a protocol without a method lives in a browser session only (Tonel stores no empty protocol)' ].
	(confirmed notNil and: [ (confirmed collect: [ :each | each asString ]) asArray sorted ~= (selectors collect: [ :each | each asString ]) asArray sorted ])
		ifTrue: [ ^ self replyError: id details: (Dictionary new
			at: 'tag' put: 'stale';
			at: 'text' put: 'the protocol ', protocol, ' of ', (Behavior nameOf: behavior) asString, ' holds other methods than those confirmed (another change came between): nothing was removed — ask again';
			at: 'selectors' put: (selectors collect: [ :each | each asString ]) asArray;
			yourself) ].
	((Behavior isMeta: behavior) and: [ (selectors includes: #initializeDeclaredBindings) and: [ (Behavior methodOf: behavior at: #initializeDeclaredBindings) ifNil: [ false ] ifNotNil: [ :method | self isGeneratedMethod: method ] ] ])
		ifTrue: [ ^ self replyError: id details: (Dictionary new
			at: 'tag' put: 'refused';
			at: 'text' put: 'the protocol ', protocol, ' holds initializeDeclaredBindings, generated from the class header: it is derived, never removed, so nothing was removed — remove the other methods one by one, or change the class-side declarations of the header';
			at: 'reason' put: nil;
			at: 'properties' put: #('initializeDeclaredBindings');
			yourself) ].
	(self applicationPackages ifNotNil: [ :application | self kernelRefusalOfRemoving: selectors from: behavior application: application ])
		ifNotNil: [ :text | ^ self replyRefusedKernel: id text: text properties: { protocol } ].
	categories := sourcesWriter isNil ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: (Behavior instanceSideOf: behavior) ].
	removed := OrderedCollection new.
	outcomes := OrderedCollection new.
	epoch := nil.
	selectors do: [ :selector |
		| outcome |
		outcome := [ self applyCodeChange: (MethodRemoval behavior: behavior selector: selector) ]
			on: Error
			do: [ :e |
				removed isEmpty ifTrue: [ ^ self replyRefused: id error: e selector: selector ].
				outcomes do: [ :each | self journalFilesOf: #() change: each ].
				^ self reply: id protocol: protocol removed: removed of: selectors refusedAt: selector text: (self failureText: e) reason: (Behavior nameOf: e class) asString ].
		outcome isRefusal
			ifTrue: [
				outcome tag == #notFound ifFalse: [
					removed isEmpty ifTrue: [ ^ self reply: id refusal: outcome ].
					outcomes do: [ :each | self journalFilesOf: #() change: each ].
					^ self reply: id protocol: protocol removed: removed of: selectors refusedAt: selector text: outcome text reason: (outcome reason ifNil: [ nil ] ifNotNil: [ :each | each asString ]) ] ]
			ifFalse: [
				removed add: selector.
				outcomes add: outcome.
				epoch := outcome epoch ] ].
	result := Dictionary new
		at: 'protocol' put: protocol;
		at: 'removed' put: (removed collect: [ :each | each asString ]) asArray;
		at: 'epoch' put: (epoch ifNil: [ RuntimeDiagnostics codeModificationEpoch ]);
		yourself.
	removed with: outcomes do: [ :selector :each | | before |
		before := (result at: 'written' ifAbsent: [ #() ]) size.
		self writeSourcesOf: selector in: behavior categories: categories into: result.
		self journalFilesOf: ((result at: 'written' ifAbsent: [ #() ]) asArray copyFrom: before + 1 to: (result at: 'written' ifAbsent: [ #() ]) size) change: each ].
	(result includesKey: 'written') ifTrue: [ result at: 'written' put: (self withoutRepeats: (result at: 'written')) ].
	self reply: id result: result
]

{ #category : #'operations - editing' }
ToolSession >> reply: id protocol: aProtocol removed: someSelectors of: allSelectors refusedAt: aSelector text: aString reason: aReasonOrNil [
	"code.removeProtocol's reply when a removal is refused once others were applied (another writer came between the checks and the removals): refused { reason, properties, removed }, its text naming the methods removed and those the protocol keeps. The files of the methods removed are not rewritten here: the next change of the class rewrites them."
	| done kept |
	done := (someSelectors collect: [ :each | each asString ]) asArray.
	kept := ((allSelectors reject: [ :each | someSelectors includes: each ]) collect: [ :each | each asString ]) asArray.
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'refused';
		at: 'text' put: 'removing ', aSelector asString, ' was refused (', aString, ') after ', done size printString, ' methods of the protocol ', aProtocol, ' were removed (', (self joined: done), '); the protocol keeps ', (self joined: kept);
		at: 'reason' put: aReasonOrNil;
		at: 'properties' put: { aSelector asString };
		at: 'removed' put: done;
		yourself)
]

{ #category : #'operations - editing' }
ToolSession >> joined: someStrings [
	"The Strings of the Array someStrings joined by commas."
	| out |
	out := StringBuilder new.
	1 to: someStrings size do: [ :index |
		index > 1 ifTrue: [ out nextPutAll: ', ' ].
		out nextPutAll: (someStrings at: index) ].
	^ out contents
]

{ #category : #'operations - editing' }
ToolSession >> withoutRepeats: someStrings [
	"someStrings as an Array, each once, in the order of its first occurrence: the files a protocol's removals rewrote, the class's file once."
	| seen kept |
	seen := Set new.
	kept := OrderedCollection new.
	someStrings do: [ :each | (seen includes: each) ifFalse: [ seen add: each. kept add: each ] ].
	^ kept asArray
]

{ #category : #'operations - editing' }
ToolSession >> writeSourcesOf: aSelector in: aBehavior categories: someCategories into: aResult [
	"Under manytalk serve --sources-dir (ADR-021 D.6; slice WS-E8.4): ask the sources writer to rewrite the Tonel files holding aBehavior's method aSelector — someCategories the extension categories the class's methods had before the change — and put the files written under written in aResult, a sentence for every file not written under warnings (after any warnings aResult has). The image's change stands whatever the write does. Nothing without a sources writer."
	self
		askSourcesWriter: #syncMethod:side:className:categories:
		with: {
			aSelector.
			(Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ].
			(Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asString.
			someCategories }
		into: aResult
]

{ #category : #'operations - editing' }
ToolSession >> askSourcesWriter: aSelector with: someArguments into: aResult [
	"Under manytalk serve --sources-dir (ADR-021 D.6; slices WS-E8.4 and WS-E8.2): ask the sources writer aSelector with someArguments — syncMethod:side:className:categories: after a method's save or removal, syncClass:categories: after a class definition, a header change or a new version, classRemoved:package: after a class removal, syncPackage: and packageRemoved: after the package operations — and merge its read-only { written. warnings } into aResult: written gains the files it wrote, warnings its sentences, after any aResult has (a removal's sentence names the file or directory to delete by hand: fileWrite deletes nothing). A request that fails is a warning too, never an error: the image keeps its change whatever the write does. Nothing without a sources writer."
	| report warnings |
	sourcesWriter isNil ifTrue: [ ^ self ].
	report := [ self askSourcesWriter: aSelector with: someArguments ]
		on: Error
		do: [ :error | error return: { #(). { 'the source files were not written: ', (self failureText: error), '; the image keeps the change' } } ].
	warnings := OrderedCollection new.
	warnings addAll: (aResult at: 'warnings' ifAbsent: [ #() ]).
	warnings addAll: (report at: 2).
	aResult
		at: 'written' put: ((aResult at: 'written' ifAbsent: [ #() ]) asArray, (report at: 1) asArray);
		at: 'warnings' put: warnings asArray
]

{ #category : #'operations - editing' }
ToolSession >> askSourcesWriter: aSelector with: someArguments [
	"Send a request to the sources writer and answer its reply: an actor's request, waited for (request:withArguments: and value), or, for a writer object of the tests, the message itself."
	^ (sourcesWriter isKindOf: ActorReference)
		ifTrue: [ (sourcesWriter request: aSelector withArguments: someArguments) value ]
		ifFalse: [ sourcesWriter perform: aSelector withArguments: someArguments ]
]

{ #category : #'operations - editing' }
ToolSession >> reply: id refusal: aCodeChangeRefusal [
	"PackageManager's refusal (ADR-021 C.2, D.1, D.2) as D.1's error reply: compileFailed { line, column, text } (the compiler's position parsed from its message — a class header's that does not read; null for a class definition's methods, which its text lists, ADR-021's notes of slice C8.2), stale { epoch } (the epoch of the method's last change: the new base a deliberate replacement names), stale with the refusal's own text alone where the change expected its target's state and not an epoch — a replay's, an MCP write's: the text names the class, the method or the package —, refused { reason, properties } (the refusing exception's class name and what the refusal concerns: the selectors, a header's deciding properties, the subclasses that keep a class) and, for a refused header change or new version, classification { kind, properties, newVersionPossible, subclasses, text } (describeClassification:; slice WS-E8.2), and the other tags — notFound, unavailable — with their text."
	| tag |
	tag := aCodeChangeRefusal tag.
	tag == #compileFailed ifTrue: [ ^ self replyCompileFailed: id text: aCodeChangeRefusal text classification: aCodeChangeRefusal classification ].
	tag == #stale ifTrue: [
		^ aCodeChangeRefusal epoch isNil
			ifTrue: [ self replyError: id tag: 'stale' text: aCodeChangeRefusal text ]
			ifFalse: [ self replyStale: id epoch: aCodeChangeRefusal epoch ] ].
	tag == #refused ifTrue: [
		| error |
		error := Dictionary new
			at: 'tag' put: 'refused';
			at: 'text' put: aCodeChangeRefusal text;
			at: 'reason' put: (aCodeChangeRefusal reason ifNil: [ nil ] ifNotNil: [ :each | each asString ]);
			at: 'properties' put: (aCodeChangeRefusal properties isNil
				ifTrue: [ #() ]
				ifFalse: [ (aCodeChangeRefusal properties collect: [ :each | each asString ]) asArray ]);
			yourself.
		aCodeChangeRefusal classification ifNotNil: [ :classification |
			error at: 'classification' put: (self describeClassification: classification) ].
		^ self replyError: id details: error ].
	^ self replyError: id tag: tag asString text: aCodeChangeRefusal text
]

{ #category : #'operations - editing' }
ToolSession >> replyCompileFailed: id text: aString [
	"replyCompileFailed:text:classification: of a source, which has none."
	self replyCompileFailed: id text: aString classification: nil
]

{ #category : #'operations - editing' }
ToolSession >> replyCompileFailed: id text: aString classification: aClassificationOrNil [
	"compileFailed { line, column, text, classification? } (D.1): the compiler's message names its position as line:column: (Compiler compile:in:classified:, mt-boot's LiveError::Compile); line and column are null when it does not, and text is then the whole message. Where methods have to come along with a change of the instance variables, the classification's changes says which, and how many objects have a value in what goes."
	| parsed details |
	parsed := self parsePosition: aString asString.
	details := Dictionary new
		at: 'tag' put: 'compileFailed';
		at: 'text' put: (parsed at: 3);
		at: 'line' put: (parsed at: 1);
		at: 'column' put: (parsed at: 2);
		yourself.
	aClassificationOrNil ifNotNil: [ :classification | details at: 'classification' put: (self describeClassification: classification) ].
	self replyError: id details: details
]

{ #category : #'operations - editing' }
ToolSession >> parsePosition: aString [
	"{ line. column. rest } of a compiler message 'L:C: rest', or { nil. nil. aString } when the message does not begin so."
	| line column after |
	line := self leadingIntegerOf: aString from: 1.
	(line notNil and: [ (line at: 2) <= aString size and: [ (aString at: (line at: 2)) = $: ] ]) ifFalse: [ ^ { nil. nil. aString } ].
	column := self leadingIntegerOf: aString from: (line at: 2) + 1.
	column isNil ifTrue: [ ^ { nil. nil. aString } ].
	after := column at: 2.
	(after + 1 <= aString size and: [ (aString at: after) = $: and: [ (aString at: after + 1) = Character space ] ]) ifFalse: [ ^ { nil. nil. aString } ].
	^ { line at: 1. column at: 1. aString copyFrom: after + 2 to: aString size }
]

{ #category : #'operations - editing' }
ToolSession >> leadingIntegerOf: aString from: start [
	"{ the Integer the decimal digits of aString from start spell. the index after them }, or nil when there is no digit at start."
	| var index var value |
	index := start.
	value := 0.
	[ index <= aString size and: [ (aString at: index) isDigit ] ] whileTrue: [
		value := value * 10 + (aString at: index) digitValue.
		index := index + 1 ].
	index = start ifTrue: [ ^ nil ].
	^ { value. index }
]

{ #category : #'operations - editing' }
ToolSession >> replyRefused: id error: anException selector: aSelectorOrNil [
	"refused { reason, properties } (D.1, D.2): the change was refused before effect — reason the refusing exception's class name (ProtectedSemanticsError for a protected selector of a value class, section 28.3 and 1.10; TransactionEffectError inside a transaction), properties the selectors it concerns, text the exception's text."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'refused';
		at: 'text' put: (self failureText: anException);
		at: 'reason' put: (Behavior nameOf: anException class) asString;
		at: 'properties' put: (aSelectorOrNil isNil ifTrue: [ #() ] ifFalse: [ { aSelectorOrNil asString } ]);
		yourself)
]

{ #category : #'operations - editing' }
ToolSession >> replyStale: id epoch: anEpoch [
	"stale { epoch } (D.1, C.2): the method changed since the page loaded its source; epoch is the epoch of that change (PackageManager's refusal), the new base a save that replaces it deliberately names — since slice WS-MV2 (ADR-035 K.3) after the page showed the two versions side by side: the second save that overwrote unseen is retired."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'stale';
		at: 'text' put: 'the method changed in the image since its source was loaded: compare the two versions — keep yours, take theirs or merge them —; nothing changed';
		at: 'epoch' put: anEpoch;
		yourself)
]

{ #category : #replying }
ToolSession >> replyError: id details: aDictionary [
	"An error reply whose error object carries keys beside tag and text (compileFailed's line and column, stale's epoch, refused's reason and properties)."
	self send: (Dictionary new at: 'id' put: id; at: 'error' put: aDictionary; yourself)
]

{ #category : #'operations - class editing' }
ToolSession >> classify: args id: id [
	"code.classify { definition, package?, class?, renamed? } → { kind, properties, newVersionPossible, subclasses, text, reason, objects } (ADR-021 D.1, C.4; section 28.6.1; slice WS-E8.2): the dry run of a header edit, which changes nothing — PackageManager classify:package:against:, a request the manager answers in its turn, so it reads its registry and reflects every change it accepted before. definition is the Tonel class header as code.class's definition renders it (read by ClassDefinitionReader: compileFailed { line, column, text } at the header's own position when it does not read; refused for an Extension header, which defines no class); package the package the class is to be in — absent or null: the header's #package, else the class's own —; class the name of the class the header is an edit of — absent: the header's own name —, so a header naming another class classifies as the rename it is, refused (#name). The answer: kind noChange, ordinary, layoutChanging (other instance variables, which the objects that exist get too; section 28.3; renamed as code.defineClass takes it), descriptorChanging or refused, the properties that decide it (in PackageManager classifiedProperties' order), whether the new-version workflow may apply it, the subclasses that prevent one (D37 question 12) and the classification's sentence (describeClassification:). notFound when no class is bound to the name — a new class, which code.defineClass defines —; refused inside a transaction (TransactionEffectError); badRequest for a missing or mistyped argument."
	| text package className definition class classification renamed |
	text := self stringArgument: 'definition' of: args.
	text isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.classify needs a definition string: the Tonel class header' ].
	package := args at: 'package' ifAbsent: [ nil ].
	(package isNil or: [ package isKindOf: String ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'package must be a string or null' ].
	className := args at: 'class' ifAbsent: [ nil ].
	(className isNil or: [ className isKindOf: String ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'class must be a string or null: the name of the class whose header this is' ].
	definition := self readHeader: text id: id.
	definition isNil ifTrue: [ ^ self ].
	class := self boundClassNamed: (className ifNil: [ definition name ]).
	renamed := self renamedOf: args id: id.
	renamed == #refused ifTrue: [ ^ self ].
	class == nil ifTrue: [
		^ self replyError: id tag: 'notFound' text: 'no class named ', (className ifNil: [ definition name asString ]), ' is bound: a header of a new class has nothing to be classified against — code.defineClass defines it' ].
	classification := [ PackageManager classify: definition package: (self packageArgument: package) renamed: renamed against: class ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	self reply: id result: (self describeClassification: classification)
]

{ #category : #'operations - class editing' }
ToolSession >> readHeader: aString id: id [
	"The ClassDefinition the Tonel class header aString reads as (ClassDefinitionReader, the reader PackageManager reads it with), or nil after the error reply: compileFailed { line, column, text } at the header's own position for a header that does not read, refused for an Extension header, which defines no class."
	| definition |
	definition := [ ClassDefinitionReader read: aString ]
		on: CompileError
		do: [ :error |
			self replyCompileFailed: id text: error messageText asString.
			^ nil ].
	definition isExtension ifTrue: [
		self replyError: id details: (Dictionary new
			at: 'tag' put: 'refused';
			at: 'text' put: 'an Extension header defines no class: a class definition is a Class { ... } header';
			at: 'reason' put: nil;
			at: 'properties' put: #();
			yourself).
		^ nil ].
	^ definition
]

{ #category : #'operations - class editing' }
ToolSession >> packageArgument: aStringOrNil [
	"A request's package as PackageManager takes it: a Symbol, or nil for none — the browser's (unpackaged), which names no package, among none."
	(aStringOrNil isNil or: [ aStringOrNil = self unpackagedName ]) ifTrue: [ ^ nil ].
	^ aStringOrNil asSymbol
]

{ #category : #'operations - class editing' }
ToolSession >> describeClassification: aClassification [
	"A Classification (ADR-021 C.4; PackageManager's value) as D.1's code.classify answer: { kind, properties, newVersionPossible, subclasses } — the kind (noChange, ordinary, descriptorChanging, refused), the properties that decide it, whether the new-version workflow may apply the header, the subclasses that prevent one — and text, the classification's sentence for the page, reason, what keeps the change from being made in place and what to write instead, or null, objects, how many objects a change of the instance variables would reach, null for any other change, and changes, what becomes of each variable (describeChanges:), or null."
	^ Dictionary new
		at: 'kind' put: aClassification kind asString;
		at: 'properties' put: (aClassification properties collect: [ :each | each asString ]) asArray;
		at: 'newVersionPossible' put: aClassification newVersionPossible;
		at: 'subclasses' put: (aClassification subclasses collect: [ :each | each asString ]) asArray;
		at: 'text' put: aClassification text;
		at: 'reason' put: aClassification reason;
		at: 'objects' put: aClassification objects;
		at: 'changes' put: (aClassification changes isNil ifTrue: [ nil ] ifFalse: [ self describeChanges: aClassification changes ]);
		yourself
]

{ #category : #'operations - class editing' }
ToolSession >> describeChanges: aVariableChanges [
	"What becomes of a class's instance variables (VariableChanges; section 28.3): { added, removed: [{ name, objects }], renamed: { old: new }, moved, open, classes: [{ name, objects }], users: [{ class, side, selector, variable, why }], methods: [{ class, side, selector }] }. removed's objects are those that have a value other than nil in the variable, null where nobody counted; moved, whether the variables that stay have another order; open, whether nobody has said yet if one that comes is one that goes; classes, the class and those below it that have objects; users, the methods that have to come along corrected, why null for one that uses a variable which goes, else what keeps a new name out of it; methods, those that get a new name into their source in the same save."
	| renamed |
	renamed := Dictionary new.
	aVariableChanges renamed do: [ :pair | renamed at: (pair at: 1) asString put: (pair at: 2) asString ].
	^ Dictionary new
		at: 'added' put: (aVariableChanges added collect: [ :each | each asString ]) asArray;
		at: 'removed' put: (aVariableChanges removed withIndexCollect: [ :each :index |
			Dictionary new
				at: 'name' put: each asString;
				at: 'objects' put: (aVariableChanges held isNil ifTrue: [ nil ] ifFalse: [ aVariableChanges held at: index ]);
				yourself ]) asArray;
		at: 'renamed' put: renamed;
		at: 'moved' put: aVariableChanges isMoved;
		at: 'open' put: aVariableChanges isOpen;
		at: 'classes' put: ((aVariableChanges objects ifNil: [ #() ]) collect: [ :each | Dictionary new at: 'name' put: (each at: 1) asString; at: 'objects' put: (each at: 2); yourself ]) asArray;
		at: 'users' put: (aVariableChanges users collect: [ :each | (self describeMethodKey: each) at: 'variable' put: (each at: 4) asString; at: 'why' put: (each at: 5); yourself ]) asArray;
		at: 'methods' put: (aVariableChanges methods collect: [ :each | self describeMethodKey: each ]) asArray;
		yourself
]

{ #category : #'operations - class editing' }
ToolSession >> describeMethodKey: anArray [
	"{ class, side, selector } of { className. side. selector ... }."
	^ Dictionary new
		at: 'class' put: (anArray at: 1) asString;
		at: 'side' put: (anArray at: 2) asString;
		at: 'selector' put: (anArray at: 3) asString;
		yourself
]

{ #category : #'operations - class editing' }
ToolSession >> defineClass: args id: id [
	"code.defineClass { package, definition, comment?, newVersion?, methods?, renamed?, removed?, absent? | base? } → { name, kind, version, epoch, change, package } (ADR-021 D.1, C.3–C.6; section 28.3, 28.6.1, 28.6.2; slice WS-E8.2; since slice WS-MV2, ADR-035 K.3, the editor's base: absent for a New class pane, refused stale { exists: true } when a class is bound to the header's name by the manager's turn — replyClassExists:name: —, base { definition, comment, state? } for the class pane over an existing class, refused stale { definition, comment, state } when the class's header or comment is no longer what the pane loaded — the header compared here, the deciding parts (state, which code.class answered) and the comment again in PackageManager's turn (classBaseOf:class:) — and stale { removed: true } when no class is bound to the name any more (replyClassStale:class:), so that none overwrites another writer's class unseen or makes a removed one again), one PackageManager apply: — the header read first (readHeader:id:), so that the session knows which change it is: a name bound to no class, or newVersion true, is a ClassSave package:definition:comment:newVersion:methods: — a new class of any kind defined into the package with its methods, every one compiled before anything is defined, or a new version of the class bound to the header's name, its methods recompiled from their sources against the new definition, the name rebound and the old class retired with its descriptor, domain and values (C.5) —; a name bound to a class without newVersion is the header change in place, a ClassUpdate (updateClass:header:definition:package:comment:methods:renamed:id:), which changes the instance variables of the objects that exist too and then takes methods, and renamed, { old: new } of the variables that only get another name, {} for none. methods are [{ side, source, category }] (methodTriplesOf:id:), side instance or class; comment null keeps the header's leading comment or the class's. The answer is D.1's { name, kind, version, epoch } — the class's name and kind (identity, value, abstract), its number among the versions of its name and the code-modification epoch after the change — with change, the change's kind (classDefined, classVersioned; classChanged or noChange for a header change), and package. Every refusal before effect, as reply:refusal: maps the manager's: compileFailed (a header that does not read, at its line and column; methods that do not compile, listed in the text), notFound (no such package, no class bound to a new version's name, no superclass), refused { reason, properties } (the kernel's packages, a bound name, the subclasses that keep a class from a new version — named as the properties —, a protected selector of a value class, a definition whose class-side initialize was abandoned with ADR-011 E.3's violation and ADR-021 C.8's sentence, an invalid declaration) with the classification of a refused header change or new version; refused inside a transaction; badRequest for a missing or mistyped argument. Under manytalk serve --sources-dir the class's Tonel files are rewritten afterwards (syncClass:categories:): the reply gains written and the writer's warnings, and a class moved to another package warns that its old file stays to be deleted by hand. Since slice WS-K43 a definition or a new version warns of a class side that defines name — since the slice's review any of the ownStateSelectors — and of the methods that still hold a retired binding of the name, with their count and the fix (addClassWarningsOf:into:). ADR-035 B.5."
	| package text comment newVersion methods renamed removed absent base definition bound categories oldPackage outcome result |
	package := self stringArgument: 'package' of: args.
	package isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.defineClass needs a package string: the package the class is in' ].
	text := self stringArgument: 'definition' of: args.
	text isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.defineClass needs a definition string: the Tonel class header' ].
	comment := args at: 'comment' ifAbsent: [ nil ].
	(comment isNil or: [ comment isKindOf: String ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'comment must be a string or null' ].
	newVersion := args at: 'newVersion' ifAbsent: [ false ].
	(newVersion == true or: [ newVersion == false ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'newVersion must be true or false' ].
	methods := self methodTriplesOf: args id: id.
	methods isNil ifTrue: [ ^ self ].
	renamed := self renamedOf: args id: id.
	renamed == #refused ifTrue: [ ^ self ].
	removed := self removedOf: args id: id.
	removed isNil ifTrue: [ ^ self ].
	absent := self absentArgumentOf: args id: id.
	absent isNil ifTrue: [ ^ self ].
	(absent and: [ newVersion ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'a new version replaces a class that exists: absent names a new class' ].
	base := args at: 'base' ifAbsent: [ nil ].
	(base isNil or: [ (base isKindOf: Dictionary) and: [ ((base at: 'definition' ifAbsent: [ nil ]) isKindOf: String) and: [ ((base at: 'comment' ifAbsent: [ nil ]) isNil or: [ (base at: 'comment') isKindOf: String ]) and: [ (base at: 'state' ifAbsent: [ nil ]) isNil or: [ (base at: 'state') isKindOf: String ] ] ] ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'base must be { definition, comment, state? }: the header, the comment and the state code.class answered when the pane loaded them' ].
	(absent and: [ base notNil ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'a save names the base it read the class at, or absent for a new class: not both' ].
	definition := self readHeader: text id: id.
	definition isNil ifTrue: [ ^ self ].
	bound := self boundClassNamed: definition name.
	(absent and: [ bound ~~ nil ]) ifTrue: [ ^ self replyClassExists: id name: definition name ].
	base notNil ifTrue: [
		"The class pane's base (ADR-035 K.3): a class removed since is a conflict, never defined again
		silently; the header as rendered here is compared now, the deciding parts and the comment again
		in PackageManager's turn (classBaseOf:class:)."
		bound == nil ifTrue: [ ^ self replyClassStale: id class: nil ].
		(self class: bound isAtBase: base) ifFalse: [ ^ self replyClassStale: id class: bound ] ].
	(self applicationPackages ifNotNil: [ :application | self kernelRefusalOfMethods: methods forClassNamed: definition name application: application ])
		ifNotNil: [ :refusal | ^ self replyRefusedKernel: id text: refusal properties: #(#methods) ].
	(self applicationPackages ifNotNil: [ :application |
		(bound ~~ nil and: [ newVersion not ])
			ifTrue: [
				(self kernelRefusalOfPackage: (Behavior packageOf: bound) change: 'changing the header of ', (Behavior nameOf: bound) asString application: application)
					ifNil: [ self kernelRefusalOfPackage: ((definition extraAt: #package) ifNil: [ package ]) change: 'moving ', (Behavior nameOf: bound) asString application: application ] ]
			ifFalse: [
				((bound == nil and: [ Smalltalk includesKey: definition name asSymbol ])
					ifTrue: [ 'defining the class ', definition name asString, ' would rebind the global ', definition name asString, ', which the image binds already: an application never rebinds a global of the kernel' ]
					ifFalse: [ bound == nil ifTrue: [ nil ] ifFalse: [ self kernelRefusalOfPackage: (Behavior packageOf: bound) change: 'a new version of ', (Behavior nameOf: bound) asString application: application ] ])
					ifNil: [
						(self kernelRefusalOfPackage: package change: 'defining ', definition name asString application: application)
							ifNil: [ self kernelRefusalOfPackage: (definition extraAt: #package) change: 'defining ', definition name asString application: application ] ] ] ])
		ifNotNil: [ :refusal | ^ self replyRefusedKernel: id text: refusal properties: { definition name } ].
	(bound ~~ nil and: [ newVersion not ]) ifTrue: [
		| expected |
		expected := (base isNil ifTrue: [ #() ] ifFalse: [ self classBaseOf: base class: bound ]), (self methodBasesOf: args class: definition name).
		^ self expecting: (expected isEmpty ifTrue: [ expecting ] ifFalse: [ expected asReadOnlyCopy ]) during: [
			self updateClass: bound header: text definition: definition package: package comment: comment methods: methods renamed: renamed removed: removed id: id ] ].
	categories := (sourcesWriter isNil or: [ bound == nil ]) ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: bound ].
	oldPackage := bound == nil ifTrue: [ nil ] ifFalse: [ (Behavior packageOf: bound) ].
	outcome := [ base isNil
		ifTrue: [ self applyExpectingAbsent: absent change: (ClassSave package: package definition: text comment: comment newVersion: newVersion methods: methods) ]
		ifFalse: [ self expecting: (self classBaseOf: base class: bound) during: [
			self applyCodeChange: (ClassSave package: package definition: text comment: comment newVersion: newVersion methods: methods) ] ] ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	(absent and: [ outcome isRefusal and: [ outcome tag == #stale ] ]) ifTrue: [ ^ self replyClassExists: id name: definition name ].
	(base notNil and: [ outcome isRefusal and: [ outcome tag == #stale ] ]) ifTrue: [ ^ self replyClassStale: id class: (self boundClassNamed: definition name) ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := self describeClassChange: outcome.
	self writeSourcesOfClass: outcome categories: categories movedFrom: oldPackage into: result.
	self addClassWarningsOf: outcome into: result.
	self addBlockWarningsOf: methods into: result.
	self journalFilesOfResult: result change: outcome.
	self reply: id result: result
]

{ #category : #'operations - class editing' }
ToolSession >> addClassWarningsOf: aCodeChangeResult into: aResult [
	"code.defineClass's warnings after a definition or a new version (slice WS-K43 and its review; ADR-021 C.3, C.5, C.6): a class side that defines one of the ownStateSelectors (overrideWarningFor:selector:), and the methods that still hold a retired binding of the class's name — compiled against a class of that name removed since —, with their count and the fix (retiredReferencesText:of:bound:), found by the primitive's walk (collectReferencesTo:binding:into:retired:)."
	| name class warnings count |
	(#(#classDefined #classVersioned) includes: aCodeChangeResult kind) ifFalse: [ ^ self ].
	name := aCodeChangeResult className asSymbol.
	class := self boundClassNamed: name.
	class == nil ifTrue: [ ^ self ].
	warnings := OrderedCollection new.
	self class ownStateSelectors do: [ :each |
		(Behavior includesSelector: each in: (Behavior classOf: class)) ifTrue: [ warnings add: (self overrideWarningFor: class selector: each) ] ].
	count := self retiredReferenceCountOf: name.
	count > 0 ifTrue: [ warnings add: (self retiredReferencesText: count of: name bound: true) ].
	warnings isEmpty ifFalse: [ aResult at: 'warnings' put: (aResult at: 'warnings' ifAbsent: [ #() ]) asArray, warnings asArray ]
]

{ #category : #'operations - class editing' }
ToolSession >> overrideWarningFor: aClass selector: aSymbol [
	"The warning of a class side that defines aSymbol, one of the ownStateSelectors (slices WS-K43 and WS-K44; ADR-021 C.5, decision D6): an override that is legal and the application's own business — its printString, its own code —, which only the application's own code sees, since the tools, the change records and the files read the class's state and change its code without a message to the class (Behavior's readers and writers, the behaviorReadOf and behaviorModifyOf primitives)."
	| name |
	name := (Behavior nameOf: aClass) asString.
	^ name, ' class >> ', aSymbol, ' overrides ', aSymbol, ': only the application''s own code sees the override; the tools, the change records and the files read ', name, '''s own state and change its code without a message to the class'
]

{ #category : #'operations - class editing' }
ToolSession >> overrideWarningsOf: aSelector in: aBehavior [
	"The warnings of a method saved as aSelector into aBehavior that concern what the class is (slice WS-K43 and its review): a class-side method of one of the ownStateSelectors, overrideWarningFor:selector:'s."
	^ ((Behavior isMeta: aBehavior) and: [ self class ownStateSelectors includes: aSelector ])
		ifTrue: [ { self overrideWarningFor: (Behavior instanceSideOf: aBehavior) selector: aSelector } ]
		ifFalse: [ #() ]
]

{ #category : #'operations - class editing' }
ToolSession >> updateClass: aClass header: aString definition: aDefinition package: aPackageName comment: aCommentOrNil methods: triples renamed: pairsOrNil removed: otherPairs id: id [
	"code.defineClass of a header whose name is bound to aClass, without newVersion (ADR-021 C.4; slice WS-E8.2): the header change in place, one PackageManager apply: of a ClassUpdate className:definition:comment:, which classifies the header first — #noChange answers without a change record, #ordinary (the comment, the category, the package under equal policies, an added class variable) goes through Class >> primUpdate: and publishes #classChanged, a layoutChanging one changes the instance variables of the class and of the objects that exist in one event with the methods triples (section 28.3; the answer's objects says how many), and a descriptor-changing or refused header is refused with its classification: never applied to the existing class (section 28.6.1); a new version (newVersion: true) is how a descriptor-changing one applies. Any other header change takes no methods (refused: save them with code.save). It moves the class to another package through the header's #package key, which is how PackageManager reads it: a package argument naming another package than the class's or the header's is a badRequest."
	| headerPackage categories oldPackage outcome result |
	headerPackage := aDefinition extraAt: #package.
	(aPackageName = (self packageNameOf: aClass) or: [ headerPackage notNil and: [ headerPackage asString = aPackageName ] ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'a header change of ', (Behavior nameOf: aClass), ' (code.defineClass without newVersion) keeps the class in its package ', (self packageNameOf: aClass), ' unless its header names another with #package: package names the class''s package or the header''s' ].
	categories := sourcesWriter isNil ifTrue: [ #() ] ifFalse: [ self extensionCategoriesOf: aClass ].
	oldPackage := Behavior packageOf: aClass.
	outcome := [ self applyCodeChange: (ClassUpdate className: (Behavior nameOf: aClass) asSymbol definition: aString comment: aCommentOrNil methods: triples renamed: pairsOrNil removed: otherPairs) ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	(outcome isRefusal and: [ outcome tag == #stale and: [ expecting isArray ] ]) ifTrue: [
		| changed |
		changed := self changedMethodsIn: expecting.
		^ changed isEmpty
			ifTrue: [ self replyClassStale: id class: (self boundClassNamed: (Behavior nameOf: aClass)) ]
			ifFalse: [ self replyMethodsStale: id methods: changed ] ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := self describeClassChange: outcome.
	outcome kind == #noChange ifFalse: [
		self writeSourcesOfClass: outcome categories: categories movedFrom: oldPackage into: result.
		self writeSourcesBelow: outcome methods: triples into: result.
		self addBlockWarningsOf: triples into: result.
		self journalFilesOfResult: result change: outcome ].
	self reply: id result: result
]

{ #category : #'operations - class editing' }
ToolSession >> writeSourcesBelow: aCodeChangeResult methods: someMethods into: aResult [
	"The files of the classes below the changed one that have other methods now: those that came along from there (someMethods, which name their class) and those that got a variable's new name."
	| names |
	sourcesWriter isNil ifTrue: [ ^ self ].
	names := Set new.
	someMethods do: [ :each | each size > 3 ifTrue: [ names add: (each at: 4) asSymbol ] ].
	aCodeChangeResult changes isNil ifFalse: [ aCodeChangeResult changes methods do: [ :each | names add: (each at: 1) asSymbol ] ].
	names asArray sorted do: [ :each |
		each == aCodeChangeResult className asSymbol ifFalse: [
			self askSourcesWriter: #syncClass:categories: with: { each asString. self extensionCategoriesOf: (self boundClassNamed: each) } into: aResult ] ]
]

{ #category : #'operations - class editing' }
ToolSession >> addBlockWarningsOf: triples into: aResult [
	"The warnings of the blocks in the methods that came with a class's change (blockBodyWarningsOf:classSide:)."
	triples do: [ :each | | found |
		found := self blockBodyWarningsOf: (each at: 2) classSide: (each at: 1) == #class.
		found isEmpty ifFalse: [ aResult at: 'warnings' put: (aResult at: 'warnings' ifAbsent: [ #() ]) asArray, found ] ]
]

{ #category : #'operations - class editing' }
ToolSession >> renamedOf: args id: id [
	"The instance variables that only get another name (ClassUpdate renamed), which a request gives as { old: new }, {} where none does: { old. new } pairs, nil where it says nothing, or #refused after a badRequest reply."
	| renamed |
	renamed := args at: 'renamed' ifAbsent: [ nil ].
	renamed isNil ifTrue: [ ^ nil ].
	((renamed isKindOf: Dictionary) and: [ renamed values allSatisfy: [ :each | each isKindOf: String ] ]) ifFalse: [
		self replyError: id tag: 'badRequest' text: 'renamed must be an object of names: { old: new } for each instance variable that only gets another name, {} where none does'.
		^ #refused ].
	^ (renamed associations collect: [ :each | { each key. each value } ]) asArray
]

{ #category : #'operations - class editing' }
ToolSession >> removedOf: args id: id [
	"The instance variables whose values may go and how many objects somebody was told to have one (ClassUpdate removed), which a request gives as { name: count }: { name. count } pairs, none where it says nothing, so that no value goes that nobody knows of; nil after a badRequest reply."
	| removed |
	removed := args at: 'removed' ifAbsent: [ nil ].
	removed isNil ifTrue: [ ^ #() ].
	((removed isKindOf: Dictionary) and: [ removed values allSatisfy: [ :each | each isInteger and: [ each >= 0 ] ] ]) ifFalse: [
		self replyError: id tag: 'badRequest' text: 'removed must be an object of numbers: { name: count } for each instance variable that goes, the number of objects that have a value in it as somebody was told'.
		^ nil ].
	^ (removed associations collect: [ :each | { each key. each value } ]) asArray
]

{ #category : #'operations - class editing' }
ToolSession >> methodBasesOf: args class: aClassName [
	"What PackageManager's turn expects of the methods that code.defineClass brings (an expectation list's entries, as classBaseOf:class: has the class's): one for each that has a base, the source that whoever wrote the new one saw, under the selector that it defines."
	| entries |
	entries := OrderedCollection new.
	(args at: 'methods' ifAbsent: [ nil ]) ifNotNil: [ :methods |
		methods do: [ :each |
			(each at: 'base' ifAbsent: [ nil ]) ifNotNil: [ :base |
				| selector |
				selector := [ (Parser parseMethod: base) selector ] on: Error do: [ :error | error return: nil ].
				selector isNil ifFalse: [
					entries add: {
						'method ', ((each at: 'class' ifAbsent: [ nil ]) ifNil: [ aClassName ]) asString, ' ', (each at: 'side' ifAbsent: [ 'instance' ]), ' ', selector asString.
						ChangeJournal textOfState: base } asReadOnlyCopy ] ] ] ].
	^ entries asArray
]

{ #category : #'operations - class editing' }
ToolSession >> changedMethodsIn: someExpectations [
	"The methods of an expectation list (methodBasesOf:class:) that are no longer as it has them, each as { class, side, selector, source, category }, source null for one that is gone."
	| changed |
	changed := OrderedCollection new.
	someExpectations do: [ :entry |
		((entry at: 1) beginsWith: 'method ') ifTrue: [
			(ChangeJournal state: ((PackageManager expectationOf: (entry at: 1)) at: 2) matches: (entry at: 2)) ifFalse: [
				| parts class method |
				parts := (entry at: 1) substrings: ' '.
				class := self boundClassNamed: (parts at: 2).
				method := class == nil ifTrue: [ nil ] ifFalse: [ Behavior methodOf: ((parts at: 3) = 'class' ifTrue: [ Behavior classOf: class ] ifFalse: [ class ]) at: (parts at: 4) asSymbol ].
				changed add: (Dictionary new
					at: 'class' put: (parts at: 2);
					at: 'side' put: (parts at: 3);
					at: 'selector' put: (parts at: 4);
					at: 'source' put: (method isNil ifTrue: [ nil ] ifFalse: [ method sourceCode ]);
					at: 'category' put: ((method isNil or: [ method category isNil ]) ifTrue: [ nil ] ifFalse: [ method category asString ]);
					yourself) ] ] ].
	^ changed asArray
]

{ #category : #'operations - class editing' }
ToolSession >> replyMethodsStale: id methods: someMethods [
	"stale { methods }: another writer saved a method that comes with a class's change since its base was read (changedMethodsIn:), and nothing changed. The error carries theirs, for whoever wrote a new one to look at."
	| names |
	names := VariableChanges textOfMethods: (someMethods collect: [ :each | { each at: 'class'. (each at: 'side') asSymbol. each at: 'selector' } ]).
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'stale';
		at: 'text' put: names, (someMethods size = 1 ifTrue: [ ' was' ] ifFalse: [ ' were' ]), ' saved by somebody else meanwhile: read what is there now and correct that. Nothing changed';
		at: 'methods' put: someMethods;
		yourself)
]

{ #category : #'operations - class editing' }
ToolSession >> methodTriplesOf: args id: id [
	"code.defineClass's methods — [{ class, side, source, category, base }], base the source that whoever wrote the new one saw (methodBasesOf:class:) or null, class the name of a class below the changed one whose method it is (the changed class when absent), side instance or class (instance when absent), source a string, category a string or null (as yet unclassified) — as CodeChange class >> methodTriples: takes them, { #instance or #class. source. category Symbol or nil } with the class's name behind them where one is given, #() without methods, or nil after a badRequest reply: a key that has another name is refused, for whoever wrote it would believe that it was heard."
	| methods |
	methods := args at: 'methods' ifAbsent: [ nil ].
	methods isNil ifTrue: [ ^ #() ].
	methods isArray ifFalse: [
		self replyError: id tag: 'badRequest' text: 'methods must be an array of { class, side, source, category, base }'.
		^ nil ].
	^ methods collect: [ :each |
		| class side source category |
		(each isKindOf: Dictionary) ifFalse: [
			self replyError: id tag: 'badRequest' text: 'a method of code.defineClass is an object { class, side, source, category, base }'.
			^ nil ].
		(each keys detect: [ :key | (#('class' 'side' 'source' 'category' 'base') includes: key) not ] ifNone: [ nil ]) ifNotNil: [ :key |
			self replyError: id tag: 'badRequest' text: 'a method of code.defineClass has class, side, source, category and base, and no ', key asString printString.
			^ nil ].
		((each at: 'base' ifAbsent: [ nil ]) isNil or: [ (each at: 'base') isKindOf: String ]) ifFalse: [
			self replyError: id tag: 'badRequest' text: 'the base of a method of code.defineClass is the source that you read, a string, or null'.
			^ nil ].
		class := each at: 'class' ifAbsent: [ nil ].
		side := each at: 'side' ifAbsent: [ 'instance' ].
		source := each at: 'source' ifAbsent: [ nil ].
		category := each at: 'category' ifAbsent: [ nil ].
		((side = 'instance' or: [ side = 'class' ]) and: [ (source isKindOf: String) and: [ (category isNil or: [ category isKindOf: String ]) and: [ class isNil or: [ (class isKindOf: String) and: [ class notEmpty ] ] ] ] ]) ifFalse: [
			self replyError: id tag: 'badRequest' text: 'a method of code.defineClass has side instance or class, a source string, a category string or null, and as class the name of its class or null'.
			^ nil ].
		class isNil
			ifTrue: [ { side asSymbol. source. self categorySymbol: category } ]
			ifFalse: [ { side asSymbol. source. self categorySymbol: category. class asSymbol } ] ]
]

{ #category : #'operations - class editing' }
ToolSession >> describeClassChange: aCodeChangeResult [
	"code.defineClass's answer (ADR-021 D.1; slice WS-E8.2): { name, kind, version, epoch } — the class's name, its kind (identity, value or abstract), its version among the versions of its name, the code-modification epoch after the change — with change, the kind of the change (classDefined, classVersioned, classChanged, noChange), and package, the class's package after it; for other instance variables also variables, the names of the new ones, objects, how many objects that existed changed with the class (section 28.3), changes, what became of each variable (describeChanges:), and report, the same as the end of a sentence about the class; and the manager's warnings where it has any."
	| result |
	result := Dictionary new
		at: 'name' put: aCodeChangeResult className asString;
		at: 'kind' put: (aCodeChangeResult classKind ifNil: [ nil ] ifNotNil: [ :each | each asString ]);
		at: 'version' put: aCodeChangeResult version;
		at: 'epoch' put: aCodeChangeResult epoch;
		at: 'change' put: aCodeChangeResult kind asString;
		at: 'package' put: (aCodeChangeResult package ifNil: [ nil ] ifNotNil: [ :each | each asString ]);
		yourself.
	aCodeChangeResult objects ifNotNil: [ :count |
		result
			at: 'variables' put: (aCodeChangeResult variables collect: [ :each | each asString ]) asArray;
			at: 'objects' put: count;
			at: 'changes' put: (self describeChanges: aCodeChangeResult changes);
			at: 'report' put: aCodeChangeResult report ].
	aCodeChangeResult warnings isEmpty ifFalse: [ result at: 'warnings' put: aCodeChangeResult warnings asArray ].
	^ result
]

{ #category : #'operations - class editing' }
ToolSession >> writeSourcesOfClass: aCodeChangeResult categories: someCategories movedFrom: anOldPackageOrNil into: aResult [
	"Under manytalk serve --sources-dir (ADR-021 D.6; slice WS-E8.2), after a class definition, a new version or a header change: the sources writer makes the class's files what the image holds (syncClass:categories:, someCategories the class's extension categories before the change; a file that does not exist yet is rendered whole), its answer merged into aResult; and a class that left anOldPackageOrNil for another package warns that its old file stays — the writer deletes nothing, and two files of one class would not build."
	sourcesWriter isNil ifTrue: [ ^ self ].
	self askSourcesWriter: #syncClass:categories: with: { aCodeChangeResult className asString. someCategories } into: aResult.
	(anOldPackageOrNil notNil and: [ aCodeChangeResult package notNil and: [ anOldPackageOrNil ~= aCodeChangeResult package ] ]) ifTrue: [
		aResult at: 'warnings' put: (aResult at: 'warnings' ifAbsent: [ #() ]) asArray, {
			anOldPackageOrNil asString, '/', aCodeChangeResult className asString, '.class.st was not deleted: the class moved to ', aCodeChangeResult package asString, '; remove the old file by hand (the sources writer replaces files and deletes none)' } ]
]

{ #category : #'operations - class editing' }
ToolSession >> removeClass: args id: id [
	"code.removeClass { name } → { epoch, retiredReferences } (ADR-021 D.1, C.6; section 28.6.6; slice WS-E8.2): one PackageManager apply: of a ClassRemoval — the name unbound through Smalltalk removeKey: (#classRemoved), the class left to reachability: retired, still linked, listed by code.classes with its mark, its instances and the code that names it keeping it. Refused before effect: a class of the kernel's packages (Kernel-*, System, SUnit; property package) and one with subclasses bound to their names (the properties name them); notFound when no class is bound to the name; refused inside a transaction; badRequest without a name. Under manytalk serve --sources-dir the reply gains written (none) and the warning naming the class's file to delete by hand (classRemoved:package:): the writer deletes nothing. Since slice WS-K43 (section 28.6.2) the reply says how many methods refer to the class and keep the removed one — retiredReferences, the methods of the classes bound to their names that hold its binding (retiredReferenceCountOf:) —, with a warning when there are any: nothing rebinds them, and saving one again once a class of the name is defined does (retiredReferencesText:of:bound:)."
	| name outcome result count |
	name := self stringArgument: 'name' of: args.
	(name isNil or: [ name isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.removeClass needs a name string' ].
	(self applicationPackages ifNotNil: [ :application |
		(self boundClassNamed: name) == nil ifFalse: [ self kernelRefusalOfPackage: (Behavior packageOf: (self boundClassNamed: name)) change: 'removing ', name application: application ] ])
		ifNotNil: [ :refusal | ^ self replyRefusedKernel: id text: refusal properties: { name } ].
	outcome := [ self applyCodeChange: (ClassRemoval className: name) ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := Dictionary new at: 'epoch' put: outcome epoch; yourself.
	outcome package isNil ifFalse: [
		self askSourcesWriter: #classRemoved:package: with: { outcome className asString. outcome package asString } into: result ].
	count := self retiredReferenceCountOf: outcome className.
	result at: 'retiredReferences' put: count.
	count > 0 ifTrue: [
		result at: 'warnings' put: (result at: 'warnings' ifAbsent: [ #() ]) asArray, { self retiredReferencesText: count of: outcome className bound: false } ].
	self journalFilesOfResult: result change: outcome.
	self reply: id result: result
]

{ #category : #'operations - class editing' }
ToolSession >> definePackage: args id: id [
	"code.definePackage { name, requires?, comment?, redefine? } → { name, epoch } (ADR-021 D.1, C.6; slice WS-E8.2): one PackageManager apply: of a PackageDefinition — the package joins the manager's registry with the #immutable policies of code written in the image (ADR-012, ADR-014), #packageDefined published —; requires the names of packages the registry holds (none when absent), comment a string or null. Refused before effect: a name the registry holds, a requirement it does not; refused inside a transaction; badRequest for a missing or mistyped argument. The package is listed by code.packages at once, without a class. Under manytalk serve --sources-dir its package.st is written (syncPackage:), named under written. Since slice WS-K42 redefine true redefines a package the registry holds instead (redefinePackage:args:id:); without it a name the registry holds stays refused, so that the browser's New package… never redefines one."
	| name requires comment redefine outcome result |
	name := self stringArgument: 'name' of: args.
	(name isNil or: [ name isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.definePackage needs a name string' ].
	redefine := args at: 'redefine' ifAbsent: [ nil ].
	(redefine isNil or: [ redefine == true or: [ redefine == false ] ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'redefine must be true or false' ].
	redefine == true ifTrue: [ ^ self redefinePackage: name args: args id: id ].
	requires := (args at: 'requires' ifAbsent: [ nil ]) ifNil: [ #() ].
	(requires isArray and: [ requires allSatisfy: [ :each | each isKindOf: String ] ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'requires must be an array of package names' ].
	comment := args at: 'comment' ifAbsent: [ nil ].
	(comment isNil or: [ comment isKindOf: String ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'comment must be a string or null' ].
	outcome := [ self applyCodeChange: (PackageDefinition name: name requires: requires comment: comment) ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := Dictionary new
		at: 'name' put: outcome className asString;
		at: 'epoch' put: outcome epoch;
		yourself.
	self askSourcesWriter: #syncPackage: with: { outcome className asString } into: result.
	self journalFilesOfResult: result change: outcome.
	self reply: id result: result
]

{ #category : #'operations - class editing' }
ToolSession >> redefinePackage: aName args: args id: id [
	"code.definePackage with redefine true (slice WS-K42; ADR-035 K.4 item 3, define_package of an existing package): one PackageManager apply: of a PackageDefinition redefining:requires:comment: — the record of the package the registry holds gets the requirements and the comment, its policies kept, #packageChanged published, or #noChange when it stays as it is. An argument absent keeps the record's value: requires absent keeps its requirements (null or [] requires none), comment absent keeps its comment (null removes it); the record is read first, and a write that must find it unchanged meanwhile goes in expecting: (the MCP endpoint's base, compared in the manager's turn). Since slice WS-K45 the browser's Edit package… names the base it read, base { requires, comment, state } as code.package answered it: a record changed since — the requirements or the comment compared here, the state again in the manager's turn (packageBaseOf:name:) — is refused stale with theirs (replyPackageStale:name:record:), as a class pane's stale save is, and a package removed since stale { removed: true }; the MCP endpoint names none, its own base checked and expected before (McpEndpoint >> definePackage:). Refused before effect: under a project a package of the kernel (ADR-035 B.5: its package record is the release's); notFound for a package the registry does not hold; refused for a requirement it does not hold or one that would make the package require itself (a cycle, named); refused inside a transaction; badRequest for a mistyped argument. The answer is { name, epoch, change } — change packageChanged or noChange —; after a change the package.st is written (syncPackage:), named under written."
	| givenRequires givenComment base record requires comment change outcome result |
	(self applicationPackages ifNotNil: [ :application | self kernelRefusalOfPackage: aName change: 'redefining the package ', aName application: application ])
		ifNotNil: [ :refusal | ^ self replyRefusedKernel: id text: refusal properties: { aName } ].
	givenRequires := (args includesKey: 'requires') ifTrue: [ (args at: 'requires') ifNil: [ #() ] ] ifFalse: [ nil ].
	(givenRequires isNil or: [ givenRequires isArray and: [ givenRequires allSatisfy: [ :each | each isKindOf: String ] ] ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'requires must be an array of package names' ].
	givenComment := args at: 'comment' ifAbsent: [ nil ].
	(givenComment isNil or: [ givenComment isKindOf: String ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'comment must be a string or null' ].
	base := args at: 'base' ifAbsent: [ nil ].
	(base isNil or: [ (base isKindOf: Dictionary) and: [ self isPackageBase: base ] ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'base must be the package''s record as code.package answered it: { requires, comment, state }' ].
	record := [ PackageManager packageNamed: aName asSymbol ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	record isNil ifTrue: [
		base isNil ifFalse: [ ^ self replyPackageStale: id name: aName record: nil ].
		^ self replyError: id tag: 'notFound' text: 'no package named ', aName, ': redefine changes a package the image holds (define it without redefine)' ].
	(base notNil and: [ (self package: record isAtBase: base) not ]) ifTrue: [ ^ self replyPackageStale: id name: aName record: record ].
	requires := givenRequires ifNil: [ record requires asArray ].
	comment := (args includesKey: 'comment') ifTrue: [ givenComment ] ifFalse: [ record comment ].
	change := PackageDefinition redefining: aName requires: requires comment: comment.
	outcome := [ base isNil
			ifTrue: [ self applyCodeChange: change ]
			ifFalse: [ self expecting: (self packageBaseOf: base name: aName) during: [ self applyCodeChange: change ] ] ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := Dictionary new
		at: 'name' put: outcome className asString;
		at: 'epoch' put: outcome epoch;
		at: 'change' put: outcome kind asString;
		yourself.
	outcome kind == #noChange ifFalse: [
		self askSourcesWriter: #syncPackage: with: { outcome className asString } into: result.
		self journalFilesOfResult: result change: outcome ].
	self reply: id result: result
]

{ #category : #'operations - class editing' }
ToolSession >> packageRecord: args id: id [
	"code.package { name } → { name, requires, comment, temporaries, classVariables, classes, kernel, state } (slice WS-K45): the record PackageManager's registry holds of the package — what the browser's Edit package… fills its form from and names as its base when it saves (code.definePackage's redefine and base) —, requires the names of the packages it requires in order, comment a String or null, the policies as words, classes how many classes bound to their names it has, kernel whether it is a package of the kernel under a project (its record the release's: B.5) with kernelText, the refusal a redefinition would meet, and state its state as the manager's turn compares it (PackageManager stateTextOf:). notFound for a package the registry does not hold (one the browser lists for its classes alone, (unpackaged) among them); badRequest without a name."
	| name record application kernel state result |
	name := self stringArgument: 'name' of: args.
	(name isNil or: [ name isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.package needs a name string' ].
	record := [ PackageManager packageNamed: name asSymbol ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	record isNil ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no package named ', name, ' in the image''s registry' ].
	state := [ PackageManager stateTextOf: 'package ', name ] on: Error do: [ :e | e return: nil ].
	application := self applicationPackages.
	kernel := application notNil and: [ self isKernelPackage: name among: application ].
	result := Dictionary new
		at: 'name' put: record name asString;
		at: 'requires' put: (record requires collect: [ :each | each asString ]) asArray;
		at: 'comment' put: record comment;
		at: 'temporaries' put: record temporaries asString;
		at: 'classes' put: ((self classesOfPackageNamed: record name asString) at: 2) size;
		at: 'classVariables' put: record classVariables asString;
		at: 'kernel' put: kernel;
		at: 'state' put: state;
		yourself.
	kernel ifTrue: [ result at: 'kernelText' put: (self kernelRefusalOfPackage: name change: 'redefining the package ', name application: application) ].
	self reply: id result: result
]

{ #category : #'operations - conflicts' }
ToolSession >> isPackageBase: aBase [
	"Whether aBase is a package form's base as code.package answered it (slice WS-K45): requires an array of names, comment a string or null, state a string or null."
	| requires comment state |
	requires := aBase at: 'requires' ifAbsent: [ #() ].
	comment := aBase at: 'comment' ifAbsent: [ nil ].
	state := aBase at: 'state' ifAbsent: [ nil ].
	^ (requires isArray and: [ requires allSatisfy: [ :each | each isKindOf: String ] ])
		and: [ (comment isNil or: [ comment isKindOf: String ])
		and: [ state isNil or: [ state isKindOf: String ] ] ]
]

{ #category : #'operations - conflicts' }
ToolSession >> package: aPackage isAtBase: aBase [
	"Whether the record aPackage holds the requirements and the comment of aBase, as code.package answered them when the form loaded (slice WS-K45; a missing comment is the empty one, as a class pane's is)."
	^ (aPackage requires asArray collect: [ :each | each asString ]) = ((aBase at: 'requires' ifAbsent: [ #() ]) asArray collect: [ :each | each asString ])
		and: [ (aPackage comment ifNil: [ '' ]) = ((aBase at: 'comment' ifAbsent: [ nil ]) ifNil: [ '' ]) ]
]

{ #category : #'operations - conflicts' }
ToolSession >> packageBaseOf: aBase name: aName [
	"What PackageManager's turn expects of the package a form's save redefines (slice WS-K45; PackageManager >> apply:…expecting:): the expectation list's entry { 'package <name>'. state } — the state the form loaded (aBase's, which code.package answered) or, from a page that sent none, the record's now —, so that a change between my comparison and the turn is refused stale too, as classBaseOf:class: does for a class pane."
	| var state |
	state := aBase at: 'state' ifAbsent: [ nil ].
	(state isKindOf: String) ifFalse: [ state := [ PackageManager stateTextOf: 'package ', aName ] on: Error do: [ :e | e return: 'absent' ] ].
	^ { { 'package ', aName. state } asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #'operations - conflicts' }
ToolSession >> replyPackageStale: id name: aName record: aPackageOrNil [
	"stale { requires, comment, state } (slice WS-K45; ADR-035 K.3): the package form's save named the record it loaded, and another writer changed the requirements or the comment since; nothing changed. The error carries theirs, the record now, which the page shows beside the base and the form's text in the compare view; a package removed since is stale { removed: true }, its requirements and comment null."
	aPackageOrNil isNil ifTrue: [
		^ self replyError: id details: (Dictionary new
			at: 'tag' put: 'stale';
			at: 'text' put: 'the package ', aName, ' was removed from the image since the form loaded it: nothing changed — New package… defines it again';
			at: 'removed' put: true;
			at: 'requires' put: nil;
			at: 'comment' put: nil;
			yourself) ].
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'stale';
		at: 'text' put: 'the package ', aName, ' changed in the image since the form loaded it: compare the two records — keep yours, take theirs or merge them —; nothing changed';
		at: 'requires' put: (aPackageOrNil requires collect: [ :each | each asString ]) asArray;
		at: 'comment' put: aPackageOrNil comment;
		at: 'state' put: ([ PackageManager stateTextOf: 'package ', aName ] on: Error do: [ :e | e return: nil ]);
		yourself)
]

{ #category : #'operations - class editing' }
ToolSession >> removePackage: args id: id [
	"code.removePackage { name } → { name, epoch } (ADR-021 D.1, C.6; slice WS-E8.2): one PackageManager apply: of a PackageRemoval — the record leaves the registry, #packageRemoved published; the package's retired classes, still linked, no longer list it (code.packages). Refused before effect: a package with classes bound to their names (remove them first), one another package requires; notFound for a name the registry does not hold; refused inside a transaction; badRequest without a name. Under manytalk serve --sources-dir the reply gains the warning naming the directory to delete by hand (packageRemoved:)."
	| name outcome result |
	name := self stringArgument: 'name' of: args.
	(name isNil or: [ name isEmpty ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.removePackage needs a name string' ].
	(self applicationPackages ifNotNil: [ :application | self kernelRefusalOfPackage: name change: 'removing the package ', name application: application ])
		ifNotNil: [ :refusal | ^ self replyRefusedKernel: id text: refusal properties: { name } ].
	outcome := [ self applyCodeChange: (PackageRemoval name: name) ]
		on: Error
		do: [ :e | ^ self replyRefused: id error: e selector: nil ].
	outcome isRefusal ifTrue: [ ^ self reply: id refusal: outcome ].
	result := Dictionary new
		at: 'name' put: outcome className asString;
		at: 'epoch' put: outcome epoch;
		yourself.
	self askSourcesWriter: #packageRemoved: with: { outcome className asString } into: result.
	self journalFilesOfResult: result change: outcome.
	self reply: id result: result
]

{ #category : #'operations - changes' }
ToolSession >> subscribeChanges [
	"code.subscribe (ADR-021 C.7; ADR-014 section 5's first planned subscriber): create this session's change queue once and subscribe its reference with SystemChangeNotifier, which offers it every later SystemChange while it has room — the notifier's turns are the queue's one producer, the session its one consumer; run pushes each as a code.changed event between two polls."
	changesSubscribed ifTrue: [ ^ self ].
	changeQueue isNil ifTrue: [ changeQueue := self watched: (SharedQueue new: self class changeQueueCapacity producers: #one consumers: #one) ].
	changesSubscribed := true.
	SystemChangeNotifier subscribe: changeQueue reference
]

{ #category : #'operations - changes' }
ToolSession >> unsubscribeChanges [
	"code.unsubscribe, and the end of the session: withdraw the change subscription (a one-way message, safe while the session ends); what is still queued is dropped at the next pump."
	changesSubscribed ifFalse: [ ^ self ].
	changesSubscribed := false.
	changeQueue isNil ifFalse: [ SystemChangeNotifier unsubscribe: changeQueue reference ]
]

{ #category : #accessing }
ToolSession >> isSubscribedToChanges [
	"Whether code.changed events are on."
	^ changesSubscribed
]

{ #category : #accessing }
ToolSession >> changeQueue [
	"The consumer side of this session's change queue, or nil before the first code.subscribe."
	^ changeQueue
]

{ #category : #'operations - changes' }
ToolSession >> changeOutput: aSystemChange [
	"Push one SystemChange as a code.changed event; answers whether it went out. When the connection is gone, the subscription is withdrawn."
	[ self pushEvent: 'code.changed' data: (self describeChange: aSystemChange) ]
		on: NetError
		do: [ :ex | self unsubscribeChanges. ^ false ].
	^ true
]

{ #category : #'operations - changes' }
ToolSession >> describeChange: aSystemChange [
	"A SystemChange as the code.changed event's data, { kind, class, side, selector, epoch } (ADR-021 C.7): the kind (methodAdded, methodChanged, methodRemoved, classDeclared, globalBound, and the class and package kinds classDefined, classChanged, classVersioned, classRemoved, packageDefined, packageChanged (since slice WS-K42) and packageRemoved that PackageManager and Smalltalk removeKey: publish), the class or global or package name, side and selector for a method change and null otherwise, the code-modification epoch read after the change; with properties, the header properties that changed, for a classChanged whose maker says them (instanceVariables: the objects that exist have other variables now)."
	| data |
	data := Dictionary new
		at: 'kind' put: aSystemChange kind asString;
		at: 'class' put: aSystemChange className asString;
		at: 'side' put: (aSystemChange side ifNil: [ nil ] ifNotNil: [ :each | each asString ]);
		at: 'selector' put: (aSystemChange selector ifNil: [ nil ] ifNotNil: [ :each | each asString ]);
		at: 'epoch' put: aSystemChange epoch;
		yourself.
	aSystemChange properties ifNotNil: [ :names | data at: 'properties' put: (names collect: [ :each | each asString ]) asArray ].
	^ data
]

{ #category : #'operations - changes' }
ToolSession >> subscribeStream: args id: id [
	"changes.subscribe { since?, life? } (ADR-035 K.3; slice WS-MV1): create this session's stream queue (changeQueueCapacity items) once and subscribe it with SystemChangeNotifier, counting what it misses (subscribeCountingGaps:since:life:) — with since, an Integer, the notifier first replays the records after it from its ring onto the queue, in the same turn, a gap mark first for those older than the ring; a since whose life is not the stream's (a run of the image since, whose seq began again from the saved image's: the review's n3) replays the whole ring after a gap mark —; answers { seq, life }, the seq published last and the stream's life, which the page sends back with its since. run pushes each record as a changes.changed event and each gap mark as a changes.gap event (streamOutput:). Until the tab's views register what they show (WS-MV2), a subscribed tab is a dependent of every aspect, as code.subscribe is; a second changes.subscribe subscribes again from its since. badRequest for a since that is not a non-negative Integer."
	| since life answer |
	since := args at: 'since' ifAbsent: [ nil ].
	(since isNil or: [ since isInteger and: [ since >= 0 ] ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'since must be a non-negative Integer: the seq of the last change the page saw' ].
	life := args at: 'life' ifAbsent: [ nil ].
	(life isNil or: [ life isInteger ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'life must be the Integer changes.subscribe answered with the seq' ].
	stream isNil ifTrue: [ stream := self watched: (SharedQueue new: self class changeQueueCapacity producers: #one consumers: #one) ].
	streamSubscribed == true ifTrue: [ SystemChangeNotifier unsubscribe: stream reference ].
	streamSubscribed := true.
	answer := SystemChangeNotifier subscribeCountingGaps: stream reference since: since life: life.
	^ self reply: id result: (Dictionary new at: 'seq' put: (answer at: 1); at: 'life' put: (answer at: 2); yourself)
]

{ #category : #'operations - changes' }
ToolSession >> flushStreamIfDue [
	"While the stream is subscribed, flush SystemChangeNotifier at most every streamFlushMillis (the review of slice WS-MV1, m1): so that a tab without an MCP endpoint beside it gets the backstop's gap for a change no record announced, and a pending gap mark is put, without waiting for another change."
	| now |
	streamSubscribed == true ifFalse: [ ^ self ].
	now := SystemClock monotonicMillis.
	(streamFlushed notNil and: [ now - streamFlushed < self class streamFlushMillis ]) ifTrue: [ ^ self ].
	streamFlushed := now.
	SystemChangeNotifier flush
]

{ #category : #'operations - changes' }
ToolSession >> unsubscribeStream [
	"changes.unsubscribe, and the end of the session: withdraw the stream's subscription; what is still queued is dropped at the next pump."
	streamSubscribed == true ifFalse: [ ^ self ].
	streamSubscribed := false.
	stream isNil ifFalse: [ SystemChangeNotifier unsubscribe: stream reference ]
]

{ #category : #accessing }
ToolSession >> isSubscribedToStream [
	"Whether changes.changed events are on."
	^ streamSubscribed == true
]

{ #category : #accessing }
ToolSession >> stream [
	"The consumer side of this session's stream queue, or nil before the first changes.subscribe."
	^ stream
]

{ #category : #'operations - changes' }
ToolSession >> streamOutput: anItem [
	"Push one item of the stream: a gap mark (an Integer) as changes.gap { lost }, a record as changes.changed (describeStreamChange:); answers whether it went out. When the connection is gone, the subscription is withdrawn."
	[ anItem isInteger
		ifTrue: [ self pushEvent: 'changes.gap' data: (Dictionary new at: 'lost' put: anItem; yourself) ]
		ifFalse: [ self pushEvent: 'changes.changed' data: (self describeStreamChange: anItem) ] ]
		on: NetError
		do: [ :ex | self unsubscribeStream. ^ false ].
	^ true
]

{ #category : #'operations - changes' }
ToolSession >> describeStreamChange: aSystemChange [
	"A record as the changes.changed event's data (ADR-035 K.3; slice WS-MV1): code.changed's { kind, class, side, selector, epoch } with seq, its number in the notifier's stream, package, the package it concerns, origin, who made it in the change journal's words ('workspace w…', 'browser session 3', 'evaluation in browser session 3', 'recovery', null when nobody said), workspace, the MCP workspace's handle it was made for, or null, and time, when it was made (wall-clock milliseconds, SystemChange >> time; the review's m3)."
	| data |
	data := (self describeChange: aSystemChange)
		at: 'seq' put: aSystemChange seq;
		at: 'package' put: (aSystemChange package ifNotNil: [ :each | each asString ]);
		at: 'origin' put: aSystemChange writer;
		at: 'workspace' put: aSystemChange origin;
		at: 'time' put: aSystemChange time;
		yourself.
	"Since slice WS-K45b a record of a file on disk says its mark — returned, unread — when it has one, which the Changes view shows."
	aSystemChange isReturned ifTrue: [ data at: 'returned' put: true ].
	aSystemChange isUnread ifTrue: [ data at: 'unread' put: true ].
	^ data
]

{ #category : #'operations - changes' }
ToolSession >> releaseRegistrations [
	"The end of the session: the dependency registry drops every registration of mine — a tab's with its retirement, a workspace's session's with its close (ADR-035 K.2), and since slice WS-MV2 every view's of my page (views) —; nothing for the MCP endpoint's own session, which registers nothing of its own."
	| owner |
	views isNil ifFalse: [
		views do: [ :each | SystemChangeNotifier releaseDependent: each dependent ].
		views := nil ].
	owner := self writer.
	owner = 'mcp' ifTrue: [ ^ self ].
	SystemChangeNotifier releaseDependent: owner
]

{ #category : #'operations - export' }
ToolSession >> export: args id: id [
	"code.export { name } or { package }, atMost? → { tonel, files } (ADR-021 D.1): the Tonel text of one class in the corpus's file form (tonelOfClass:) as files [{ path, tonel }] of one, or of every class of a package, sorted by name — the classes bound to their names: a retired version has no file of its own, its name being another's or none (slice WS-E8.2) —, and the package's extension methods on other classes as <Class>.extension.st (extensionFilesOfPackage:), tonel being the files' texts joined by a blank line; the user pastes it into corpus/ — the sources stay the truth (D2). notFound for an unknown class or a package without a class bound to its name, badRequest without either, unavailable in an image built without sources (manytalk build --no-sources)."
	| name package var class classes |
	name := self stringArgument: 'name' of: args.
	package := self stringArgument: 'package' of: args.
	(name isNil and: [ package isNil ]) ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'code.export needs a class name or a package string' ].
	(ToolSession >> #export:id:) sourceCode isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this image was built without sources (manytalk build --no-sources): there is nothing to export' ].
	name notNil ifTrue: [
		class := self classNamed: name.
		class == nil ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no class named ', name ].
		^ self replyExport: id classes: { class } package: nil atMost: (args at: 'atMost' ifAbsent: [ nil ]) ].
	classes := (package = self unpackagedName
		ifTrue: [ Smalltalk allClasses select: [ :each | (Behavior packageOf: each) == nil ] ]
		ifFalse: [ ((self classesOfPackageNamed: package) at: 2) collect: [ :each | each at: 1 ] ])
		sorted: [ :a :b | (Behavior nameOf: a) asString <= (Behavior nameOf: b) asString ].
	classes isEmpty ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'no package named ', package, (package = self unpackagedName ifTrue: [ '' ] ifFalse: [ ' with a class bound to its name' ]) ].
	self replyExport: id classes: classes package: package atMost: (args at: 'atMost' ifAbsent: [ nil ])
]

{ #category : #'operations - export' }
ToolSession >> replyExport: id classes: someClasses package: aPackageNameOrNil atMost: anIntegerOrNil [
	"The export of someClasses and of what aPackageNameOrNil adds to others. Where the asker takes anIntegerOrNil characters at most (the mcp endpoint), a longer one ends with the class that passes them, as the error
	tooLong { path }, the path of the first file."
	| files var size add |
	files := OrderedCollection new.
	size := 0.
	add := [ :file |
		files add: file.
		size := size + (file at: 'tonel') size + 1.
		(anIntegerOrNil isInteger and: [ size > anIntegerOrNil ]) ifTrue: [
			^ self replyError: id details: (Dictionary new
				at: 'tag' put: 'tooLong';
				at: 'text' put: 'the export has more than ', anIntegerOrNil printString, ' characters';
				at: 'path' put: (files first at: 'path');
				yourself) ] ].
	someClasses do: [ :each | add value: (self tonelFileOf: each) ].
	aPackageNameOrNil isNil ifFalse: [ (self extensionFilesOfPackage: aPackageNameOrNil) do: add ].
	self replyExport: id files: files asArray
]

{ #category : #'operations - export' }
ToolSession >> replyExport: id files: someFiles [
	"{ tonel, files }: files [{ path, tonel }], tonel their texts joined by a blank line (each file's text ends with a line break)."
	| out |
	out := StringBuilder new.
	someFiles doWithIndex: [ :file :index |
		index > 1 ifTrue: [ out lf ].
		out nextPutAll: (file at: 'tonel') ].
	self reply: id result: (Dictionary new at: 'tonel' put: out contents; at: 'files' put: someFiles asArray; yourself)
]

{ #category : #'operations - export' }
ToolSession >> tonelFileOf: aClass [
	"{ path, tonel }: the class's file under corpus/ (<Package>/<Class>.class.st) and its text, the header with the #type and #exportDescriber of the class's file under --sources-dir (headerExtrasOf:)."
	^ Dictionary new
		at: 'path' put: (self packageNameOf: aClass), '/', (Behavior nameOf: aClass) asString, '.class.st';
		at: 'tonel' put: (self tonelOfClass: aClass extras: (self headerExtrasOf: aClass));
		yourself
]

{ #category : #'operations - export' }
ToolSession >> headerExtrasOf: aClass [
	"The #type and #exportDescriber of aClass's file as definitionOf:extras: takes them — a Dictionary — when the session has a sources writer (manytalk serve --sources-dir), which reads them from the file (SourcesWriter >> headerExtrasOfClassNamed:); nil without one or when they cannot be had."
	| pair extras |
	sourcesWriter isNil ifTrue: [ ^ nil ].
	pair := [ self askSourcesWriter: #headerExtrasOfClassNamed: with: { (Behavior nameOf: aClass) asString } ] on: Error do: [ :error | error return: nil ].
	pair isNil ifTrue: [ ^ nil ].
	extras := Dictionary new.
	(pair at: 1) ifNotNil: [ :type | extras at: 'type' put: type ].
	(pair at: 2) ifNotNil: [ :describer | extras at: 'exportDescriber' put: describer ].
	^ extras
]

{ #category : #'operations - export' }
ToolSession >> tonelOfClassNamed: aString [
	"The Tonel text of the class aString names (crates/manytalk/tests/export.rs reads it back with the Rust Tonel reader)."
	^ self tonelOfClass: (self classNamed: aString)
]

{ #category : #'operations - export' }
ToolSession >> tonelOfClass: aClass [
	"The Tonel text of aClass from the image alone (tonelOfClass:extras:)."
	^ self tonelOfClass: aClass extras: nil
]

{ #category : #'operations - export' }
ToolSession >> tonelOfClass: aClass extras: aDictionaryOrNil [
	"The Tonel text of aClass in the corpus's file form (ADR-004; mt-syntax's reader): the class comment in double quotes (quotes doubled), the header as definitionOf:extras: renders it, then every method that is the class's own — a method filed under a *Package category is an extension of that package and belongs to its <Class>.extension.st, tonelOfExtensionsOf:inPackage: —, the class side first, each side sorted by selector, in tonelOfMethod:of:'s form, the class side's generated initializeDeclaredBindings left out (ownMethodsOf:). The header carries #type from the image's instance shape and, through aDictionaryOrNil — the class's file's, under --sources-dir —, #variable and #exportDescriber, which the image cannot answer (slice WS-E8.4); the class-side declarations carry their forms and rules since slice WS-B6.3."
	| out |
	out := StringBuilder new.
	(Behavior commentOf: aClass) ifNotNil: [ :comment |
		comment isEmpty ifFalse: [ out nextPut: $"; nextPutAll: (self doubledQuotes: comment); nextPut: $"; lf ] ].
	out nextPutAll: (self definitionOf: aClass extras: aDictionaryOrNil); lf.
	(self ownMethodsOf: (Behavior classOf: aClass)) do: [ :method | out lf; nextPutAll: (self tonelOfMethod: method of: (Behavior classOf: aClass)) ].
	(self ownMethodsOf: aClass) do: [ :method | out lf; nextPutAll: (self tonelOfMethod: method of: aClass) ].
	^ out contents
]

{ #category : #'operations - export' }
ToolSession >> methodsOf: aBehavior [
	"aBehavior's own methods sorted by selector, from one snapshot of its method dictionary read without a message to it (Behavior methodDictionaryOf:; slice WS-K44): what the export and the files take, whatever a class-side override of selectors or methodDictionary answers."
	| methods |
	methods := Behavior methodDictionaryOf: aBehavior.
	^ methods keys sorted collect: [ :each | methods at: each ]
]

{ #category : #'operations - export' }
ToolSession >> ownMethodsOf: aBehavior [
	"aBehavior's own methods in categories without a star (isExtensionCategory:), sorted by selector, without the generated initializeDeclaredBindings (isGeneratedMethod:): the class header generates it, and the boot refuses it in a source (WS-B7.1's Duplicate, ADR-021 F.1), so code.export and the sources writer leave it out (slice WS-E8.4)."
	^ (self methodsOf: aBehavior)
		reject: [ :method | (self isExtensionCategory: method category) or: [ self isGeneratedMethod: method ] ]
]

{ #category : #'operations - export' }
ToolSession >> isGeneratedMethod: aMethod [
	"Whether aMethod is a class side's initializeDeclaredBindings generated from the class header (ADR-021 F.1; mt_boot::plan::declared_bindings_source): its source begins with the selector and the comment the boot and classDefine generate."
	| source |
	(aMethod selector == #initializeDeclaredBindings and: [ (Behavior isMeta: aMethod methodClass) ]) ifFalse: [ ^ false ].
	source := aMethod sourceCode.
	^ source notNil and: [ source beginsWith: 'initializeDeclaredBindings', (String with: Character lf), (String with: Character tab), '"Generated from the class header' ]
]

{ #category : #'operations - export' }
ToolSession >> extensionCategoriesOf: aClass [
	"The extension categories (*Package, *Package-protocol) of aClass's methods of both sides, a read-only Array of Strings: what a save's sources writer needs to know the extension files the class had before the change."
	| categories |
	categories := Set new.
	{ aClass. (Behavior classOf: aClass) } do: [ :behavior |
		(Behavior methodDictionaryOf: behavior) do: [ :method | | category |
			category := method category.
			(self isExtensionCategory: category) ifTrue: [ categories add: category asString ] ] ].
	^ categories asArray asReadOnlyCopy
]

{ #category : #'operations - export' }
ToolSession >> isExtensionCategory: aCategoryOrNil [
	"Whether a method category marks an extension method of another package: the Tonel convention *Package."
	^ aCategoryOrNil notNil and: [ aCategoryOrNil asString notEmpty and: [ aCategoryOrNil asString first = $* ] ]
]

{ #category : #'operations - export' }
ToolSession >> isExtensionCategory: aCategoryOrNil ofPackage: aPackageName [
	"Whether a method category marks an extension method of aPackageName: *Package or *Package-protocol, and no package with a longer name that fits (Package class >> nameInCategory:known:): *Shop-Core-accessing is of Shop-Core, and not of Shop. It is asked for only where the category begins so."
	| text named |
	(self isExtensionCategory: aCategoryOrNil) ifFalse: [ ^ false ].
	text := aCategoryOrNil asString.
	text = ('*', aPackageName) ifTrue: [ ^ true ].
	(text beginsWith: '*', aPackageName, '-') ifFalse: [ ^ false ].
	named := PackageManager packageOfCategory: text.
	^ named isNil or: [ named asString size <= aPackageName size ]
]

{ #category : #'operations - export' }
ToolSession >> extensionFilesOfPackage: aPackageName [
	"The <Class>.extension.st files of aPackageName as [{ path, tonel }]: one for every class with methods filed under *aPackageName, sorted by class name: the classes bound to their names, as the index of extension categories has them (PackageManager classesExtendedBy:; by a walk where that can't be asked). A retired version has no file, and had one under the path of the class that has its name. A class of aPackageName itself has such methods where it was moved into the package that had extended it; the sources' writer keeps them in this file too."
	| files names |
	files := OrderedCollection new.
	names := [ PackageManager classesExtendedBy: aPackageName ] on: Error do: [ :error | error return: (self linkedClasses collect: [ :each | Behavior nameOf: each ]) asSet sorted ].
	((names collect: [ :each | self boundClassNamed: each ]) reject: [ :each | each == nil ])
		do: [ :class | | text |
			text := self tonelOfExtensionsOf: class inPackage: aPackageName.
			text isNil ifFalse: [
				files add: (Dictionary new
					at: 'path' put: aPackageName, '/', (Behavior nameOf: class) asString, '.extension.st';
					at: 'tonel' put: text;
					yourself) ] ].
	^ files asArray
]

{ #category : #'operations - export' }
ToolSession >> tonelOfExtensionsOf: aClass inPackage: aPackageName [
	"The Extension file text of aClass's methods of both sides filed under *aPackageName (the class side first, each side sorted by selector), or nil when it has none."
	| methods out |
	methods := (self extensionMethodsOf: (Behavior classOf: aClass) forPackage: aPackageName), (self extensionMethodsOf: aClass forPackage: aPackageName).
	methods isEmpty ifTrue: [ ^ nil ].
	out := StringBuilder new.
	out nextPutAll: 'Extension { #name : #'; nextPutAll: (Behavior nameOf: aClass) asString; nextPutAll: ' }'; lf.
	methods do: [ :method | out lf; nextPutAll: (self tonelOfMethod: method of: method methodClass) ].
	^ out contents
]

{ #category : #'operations - export' }
ToolSession >> extensionMethodsOf: aBehavior forPackage: aPackageName [
	"aBehavior's own methods filed under *aPackageName, sorted by selector."
	^ (self methodsOf: aBehavior)
		select: [ :method | self isExtensionCategory: method category ofPackage: aPackageName ]
]

{ #category : #'operations - export' }
ToolSession >> tonelOfMethod: aMethod of: aBehavior [
	"One method in Tonel form — '{ #category : #protocol }', then 'Class >> pattern [' (or 'Class class >> pattern ['), the body and ']' —, the inverse of what the reader stores as the source (the pattern, the bracket as a space, the body; mt-syntax's tonel reader): the pattern is the source's first tokens (patternAndBodyOf:selector:), the body what follows, kept as it is when it starts on a new line, else put on an indented line of its own; a comment before the pattern or between its parts heads the body (since slice WS-MC5), so the definition line holds the pattern alone."
	| split body out |
	split := self patternAndBodyOf: aMethod sourceCode selector: aMethod selector.
	body := split at: 2.
	out := StringBuilder new.
	out nextPutAll: '{ #category : '; nextPutAll: (self categoryLiteralOf: aMethod); nextPutAll: ' }'; lf.
	out nextPutAll: (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asString.
	(Behavior isMeta: aBehavior) ifTrue: [ out nextPutAll: ' class' ].
	out nextPutAll: ' >> '; nextPutAll: (split at: 1); nextPutAll: ' ['; nextPutAll: body.
	(body notEmpty and: [ body last = Character lf ]) ifFalse: [ out lf ].
	out nextPut: $]; lf.
	^ out contents
]

{ #category : #'operations - export' }
ToolSession >> categoryLiteralOf: aMethod [
	"The Symbol literal of a method's protocol as the Tonel category line prints it: #accessing, #'instance creation', #'as yet unclassified' for a method without one."
	^ (aMethod category ifNil: [ #'as yet unclassified' ]) printString
]

{ #category : #'operations - export' }
ToolSession >> patternAndBodyOf: aString selector: aSelector [
	"{ pattern. body } of a method's source, split by the compiler's Scanner (slice WS-MC5): the pattern is its first tokens — an identifier for a unary selector, an operator and an identifier for a binary one, a keyword and an identifier per argument —, the source's own text from the first to the last when no comment lies between them, else the tokens joined by single spaces; the body is everything after them with the spaces and tabs before its first line break removed, or, when it shares the pattern's line, on a fresh indented line. A comment before the pattern or between its parts goes to the head of the body, each on an indented line of its own and in source order: a Tonel file's definition line holds the pattern alone — mt_syntax's reader takes everything between >> and the first [ as the pattern, and a comment may hold a [ —, so a source that begins with a comment (the browser's save of a comment above the pattern) is written as a file the next build reads, the comment kept. Until 0.7.0 the pattern was the source's first whitespace-separated words, a comment's among them. A source that does not scan as the selector's pattern — never one a compiled method holds — is split where its tokens end."
	| scanner count tokens first last var index rest body pattern |
	scanner := Scanner on: aString.
	count := aSelector numArgs = 0 ifTrue: [ 1 ] ifFalse: [ 2 * aSelector numArgs ].
	tokens := OrderedCollection new.
	[ tokens size < count and: [ (#(#eof #error) includes: scanner next) not ] ]
		whileTrue: [ tokens add: scanner tokenStart -> scanner tokenEnd ].
	tokens isEmpty ifTrue: [ ^ { aString trimmed. String new } ].
	first := tokens first key.
	last := tokens last value.
	index := last.
	[ index < scanner size and: [ #(32 9) includes: (scanner bytes at: index + 1) ] ] whileTrue: [ index := index + 1 ].
	rest := scanner textFrom: index to: scanner size.
	body := StringBuilder new.
	self movedComments: scanner comments of: scanner into: body.
	(rest isEmpty or: [ rest first = Character lf or: [ rest first = Character cr ] ])
		ifFalse: [ body lf; tab ].
	body nextPutAll: rest.
	(scanner comments anySatisfy: [ :each | each key > first ]) ifFalse: [ ^ { scanner textFrom: first to: last. body contents } ].
	pattern := StringBuilder new.
	tokens do: [ :each | pattern nextPutAll: (scanner textFrom: each key to: each value) ] separatedBy: [ pattern space ].
	^ { pattern contents. body contents }
]

{ #category : #'operations - export' }
ToolSession >> movedComments: someSpans of: aScanner into: aStringBuilder [
	"Put the comments someSpans name — the scanner's spans of the comments before a method's pattern and between its parts (patternAndBodyOf:selector:) — on aStringBuilder, each on a fresh indented line; a comment that begins where the one before ends (a doubled quote inside a comment, which the scanner reads as two) continues its line."
	| var previous |
	previous := nil.
	someSpans do: [ :each |
		(previous notNil and: [ previous = each key ]) ifFalse: [ aStringBuilder lf; tab ].
		aStringBuilder nextPutAll: (aScanner textFrom: each key to: each value).
		previous := each value ]
]

{ #category : #'operations - export' }
ToolSession >> doubledQuotes: aString [
	"aString with every double quote doubled, as a Tonel class comment writes it."
	| out |
	out := StringBuilder new.
	aString do: [ :each |
		each = $" ifTrue: [ out nextPut: $" ].
		out nextPut: each ].
	^ out contents
]

{ #category : #'operations - inspector' }
ToolSession >> inspected [
	"The inspected objects (ADR-021 D.3): an OrderedCollection of { handle. object. what was read of a block, or nil (variablesOfBlock:) }, the least recently handed out first; created on its first use."
	inspected isNil ifTrue: [ inspected := OrderedCollection new ].
	^ inspected
]

{ #category : #'operations - inspector' }
ToolSession >> inspectedObjects [
	"The objects the inspector keeps, the least recently handed out first."
	^ (self inspected collect: [ :each | each at: 2 ]) asArray
]

{ #category : #'operations - inspector' }
ToolSession >> inspectedHandles [
	"The handles of the objects the inspector keeps, in the order of inspectedObjects."
	^ (self inspected collect: [ :each | each at: 1 ]) asArray
]

{ #category : #'operations - inspector' }
ToolSession >> hasState: anObject [
	"Whether the inspector keeps anObject under a handle (ADR-021 D.3: a result that is not an immediate): false for the runtime's immediates, a SmallInteger or a Character (ADR-001), and for nil, true and false, which have no state to inspect either; true for every other object, a value or an identity object, readable from this session or not — the test reads its class, never its contents."
	(anObject isNil or: [ anObject == true or: [ anObject == false ] ]) ifTrue: [ ^ false ].
	^ ((anObject isKindOf: SmallInteger) or: [ anObject isKindOf: Character ]) not
]

{ #category : #'operations - inspector' }
ToolSession >> handleFor: anObject [
	"The handle under which the inspector reaches anObject (ADR-021 D.3), or nil for an object without state (hasState:). An object the table holds keeps its handle and becomes the most recently handed out — found by identity, so that no object's equality runs —; any other is kept under a fresh handle — handles count up from 1 and are never handed out again in this session, so a released or dropped handle never names another object —, and beyond inspectedObjectsLimit the least recently handed out is released."
	| table var index var entry |
	(self hasState: anObject) ifFalse: [ ^ nil ].
	table := self inspected.
	index := 0.
	1 to: table size do: [ :i | ((table at: i) at: 2) == anObject ifTrue: [ index := i ] ].
	index = 0
		ifTrue: [
			lastHandle := (lastHandle ifNil: [ 0 ]) + 1.
			entry := { lastHandle. anObject. self variablesOfBlock: anObject } ]
		ifFalse: [ entry := table removeIndex: index ].
	table addLast: entry.
	table size > self class inspectedObjectsLimit ifTrue: [ table removeFirst ].
	^ entry at: 1
]

{ #category : #'operations - inspector' }
ToolSession >> inspectedAt: aHandle ifAbsent: aBlock [
	"The object the inspector keeps under aHandle, or aBlock's value when it keeps none there: released, dropped as the least recently handed out, or never handed out."
	self inspected do: [ :each | (each at: 1) = aHandle ifTrue: [ ^ each at: 2 ] ].
	^ aBlock value
]

{ #category : #'operations - inspector' }
ToolSession >> releaseHandle: aHandle [
	"Release the object kept under aHandle (inspect.release); whether one was kept there. The handle is never handed out again."
	| table |
	table := self inspected.
	1 to: table size do: [ :i |
		((table at: i) at: 1) = aHandle ifTrue: [
			table removeIndex: i.
			^ true ] ].
	^ false
]

{ #category : #'operations - inspector' }
ToolSession >> inspectedFor: args id: id [
	"The object args' ref names among the inspected objects, or nil after the matching error reply: badRequest when ref is missing or not an Integer, notFound when the table keeps nothing under it — released, dropped as the least recently handed out, or never handed out by this session. nil never has a handle (hasState:), so it is free to mean none here."
	| ref |
	ref := args at: 'ref' ifAbsent: [ nil ].
	ref isInteger ifFalse: [
		self replyError: id tag: 'badRequest' text: 'the inspector''s operations need a ref: the Integer handle eval.evaluate or inspect.fields answered'.
		^ nil ].
	^ self inspectedAt: ref ifAbsent: [
		self replyError: id tag: 'notFound' text: 'no inspected object under ref ' , ref printString , ': it was released, or dropped as the least recently handed out of ' , self class inspectedObjectsLimit printString , ', or this session never handed it out'.
		nil ]
]

{ #category : #'operations - inspector' }
ToolSession >> refusalOf: aBlock [
	"nil when aBlock runs to its end, else the OwnershipError it signals (AccessSuspended among them); any other error counts as no refusal: it does not say that this session's task may not read."
	^ [ aBlock value. nil ] on: Error do: [ :e | e return: ((e isKindOf: OwnershipError) ifTrue: [ e ] ifFalse: [ nil ]) ]
]

{ #category : #'operations - inspector' }
ToolSession >> readFailureOf: anObject [
	"nil when this session's task may read anObject's state, else the OwnershipError — AccessSuspended among them, while a live grant suspends the access — that says it may not (section 28.2: reflection never bypasses an authority rule; ADR-021 D.3). The probe reads one slot through the access barrier and never follows the reference it answers: the first named instance variable when the class declares any (instVarAt:), else the first indexed slot (basicAt:). A runtime-protected object — a Future, a Process, a SharedRegion, compiled code — refuses basicAt: to every reader, its slots being its protocol's (section 28.2), and describes itself through that protocol instead, so an indexed object whose basicAt: is refused is unreadable only when its printString is refused too. A value is readable by every execution (section 1), a class tells everybody what it is, whether or not it has variables of its own, and an object without slots has no state to protect."
	(self isStandIn: anObject) ifTrue: [ ^ nil ].
	anObject isValue ifTrue: [ ^ nil ].
	(Behavior isClass: anObject) ifTrue: [ ^ nil ].
	(Behavior allInstanceVariableNamesOf: (Behavior classOf: anObject)) isEmpty ifFalse: [ ^ self refusalOf: [ anObject instVarAt: 1 ] ].
	anObject basicSize = 0 ifTrue: [ ^ nil ].
	(self refusalOf: [ anObject basicAt: 1 ]) isNil ifTrue: [ ^ nil ].
	^ self refusalOf: [ anObject printString ]
]

{ #category : #'operations - inspector' }
ToolSession >> replyNotReadable: id object: anObject failure: anOwnershipError [
	"notReadable { reason, className } (ADR-021 D.3): the object is not readable from this session — reason the refusing exception's class name (OwnershipError, or AccessSuspended while a live grant suspends the access), className the object's class, which is not its contents; the text says so, never what the object holds."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'notReadable';
		at: 'reason' put: (Behavior nameOf: anOwnershipError class) asString;
		at: 'className' put: (Behavior nameOf: anObject class) asString;
		at: 'text' put: 'not readable from this session: ' , (self failureText: anOwnershipError);
		yourself)
]

{ #category : #'operations - inspector' }
ToolSession >> printStringOf: anObject [
	"anObject's printString as this session's task computes it, cut at inspectedTextLimit characters: printOn: runs under the task's authority (section 28.2); when it signals an error — it reads an object the task may not read, or printOn: fails — the text names the error in angle brackets, so that the inspector still shows the object."
	| text limit |
	text := [ SystemChange plainText: (self shownTextOf: anObject) what: 'printString' ] on: Error do: [ :e | e return: (AllocationDomain reporting: [ '<printString failed: ' , (self failureText: e) , '>' ]) ].
	limit := self class inspectedTextLimit.
	^ text size > limit
		ifTrue: [ (text copyFrom: 1 to: limit) , '...' ]
		ifFalse: [ text ]
]

{ #category : #'operations - inspector' }
ToolSession >> isStandIn: anObject [
	"Whether anObject is a stand-in of a remote object (ADR-T01 D.1), asked of its class first, without a message to anObject. The inspector shows what it is here — its class, its OID and its timeline — and asks its home for nothing: the remote object's fields, instVarAt: and basicSize among them, are the home's to answer (D.3)."
	^ (Behavior classOf: anObject) describesRemoteObjects and: [ anObject isRemote ]
]

{ #category : #'operations - inspector' }
ToolSession >> isProtocolObject: anObject [
	"Whether anObject is an object of a protocol class (protocolClassNames; ADR-011 C.5): it crosses every boundary as a reference and grants only through its own protocol."
	(self isStandIn: anObject) ifTrue: [ ^ true ].
	^ self class protocolClassNames anySatisfy: [ :name |
		(Smalltalk at: name ifAbsent: [ nil ])
			ifNil: [ false ]
			ifNotNil: [ :class | anObject isKindOf: class ] ]
]

{ #category : #'operations - inspector' }
ToolSession >> kindOfObject: anObject [
	"inspect.object's kind (ADR-021 D.3): class for a class or a metaclass, protocol for an object of a protocol class (isProtocolObject:), value for a value (section 1), identity otherwise."
	(Behavior isClass: anObject) ifTrue: [ ^ 'class' ].
	(self isProtocolObject: anObject) ifTrue: [ ^ 'protocol' ].
	^ anObject isValue
		ifTrue: [ 'value' ]
		ifFalse: [ 'identity' ]
]

{ #category : #'operations - inspector' }
ToolSession >> isRetiredClass: aClass [
	"Whether aClass is a retired version (ADR-021 C.5; section 28.6.6): its name is no longer bound to it — (Smalltalk at: name ifAbsent: [ nil ]) ~~ aClass, C.5's rule, which a class a new version replaced meets, and so does a class declared at run time and never bound (ValueClass named:…, under (unpackaged) in the browser)."
	^ (Smalltalk at: (Behavior nameOf: aClass) asSymbol ifAbsent: [ nil ]) ~~ aClass
]

{ #category : #'operations - inspector' }
ToolSession >> describeDescriptor: aValueDescriptor [
	"inspect.object's descriptor { version, fields, equalityKey, domain } (ADR-021 D.3; section 1.7.1, 28.6.6): the descriptor's version (its layout version, or the semantic version of a privileged domain), the representation fields in declaration order, the equality-key fields, and the equality domain — a privileged domain's name (numeric, text, symbol, bytes, character), or for a nominal domain the number that identifies it, which tells two versions of a class apart where the version does not."
	| domain |
	domain := aValueDescriptor domain.
	^ Dictionary new
		at: 'version' put: aValueDescriptor version;
		at: 'fields' put: (aValueDescriptor fieldNames collect: [ :each | each asString ]) asArray;
		at: 'equalityKey' put: (aValueDescriptor equalityKeyNames collect: [ :each | each asString ]) asArray;
		at: 'domain' put: (domain isSymbol ifTrue: [ domain asString ] ifFalse: [ domain ]);
		yourself
]

{ #category : #'operations - inspector' }
ToolSession >> describeInspected: anObject [
	"inspect.object's answer for a readable object (ADR-021 D.3), read through the logical reflection of section 28.1: { className, printString, kind, identityHash, hash, isValue, retired } — the class's name, the printString (printStringOf:), the kind (kindOfObject:), the definitive identity hash (section 2.2), the semantic hash (section 1.7.5; nil when computing it signals an error, an element this session's task may not read for instance), whether it is a value, whether its class is a retired version (isRetiredClass: of the instance side, so that a class's own retirement shows on the class) — and, for a value of a class with a descriptor, descriptor (describeDescriptor:). The numeric object ID is never answered here: observing an ID reserves it (section 2.5), so only inspect.id answers it, on request."
	| class result |
	class := anObject class.
	result := Dictionary new
		at: 'className' put: (Behavior nameOf: class) asString;
		at: 'printString' put: (self printStringOf: anObject);
		at: 'kind' put: (self kindOfObject: anObject);
		at: 'identityHash' put: anObject identityHash;
		at: 'hash' put: ([ anObject hash ] on: Error do: [ :e | e return: nil ]);
		at: 'isValue' put: anObject isValue;
		at: 'retired' put: (self isRetiredClass: (Behavior instanceSideOf: class));
		yourself.
	(anObject isValue and: [ Behavior isValueClass: class ]) ifTrue: [
		(Behavior valueDescriptorOf: class) ifNotNil: [ :descriptor | result at: 'descriptor' put: (self describeDescriptor: descriptor) ] ].
	^ result
]

{ #category : #'operations - inspector' }
ToolSession >> describeField: aName value: anObject [
	"One field of inspect.fields (ADR-021 D.3): { name, className, printString, readable } and ref, a handle for a field with state (handleFor:); a field whose value this session's task may not read (readFailureOf:) is readable false with printString nil, its class name and its handle still answered — neither is its contents —, so that the page can open it and show it as not readable."
	| failure result |
	failure := self readFailureOf: anObject.
	result := Dictionary new
		at: 'name' put: aName asString;
		at: 'className' put: (Behavior nameOf: anObject class) asString;
		at: 'readable' put: failure isNil;
		at: 'printString' put: (failure isNil ifTrue: [ self printStringOf: anObject ] ifFalse: [ nil ]);
		yourself.
	(self handleFor: anObject) ifNotNil: [ :handle | result at: 'ref' put: handle ].
	^ result
]

{ #category : #'operations - inspector' }
ToolSession >> inspectObject: args id: id [
	"inspect.object { ref } (ADR-021 D.3; section 28.1, 28.2, 2.2, 28.6.6): { ref, className, printString, kind, identityHash, hash, isValue, retired, descriptor? } (describeInspected:) of the object kept under ref, read under this session's task's authority; notReadable when the task may not read it (readFailureOf:), notFound and badRequest for the ref (inspectedFor:id:)."
	| object failure |
	object := self inspectedFor: args id: id.
	object isNil ifTrue: [ ^ self ].
	failure := self readFailureOf: object.
	failure isNil ifFalse: [ ^ self replyNotReadable: id object: object failure: failure ].
	self reply: id result: ((self describeInspected: object)
		at: 'ref' put: (args at: 'ref');
		yourself)
]

{ #category : #'operations - inspector' }
ToolSession >> inspectFields: args id: id [
	"inspect.fields { ref } (ADR-021 D.3; section 28.1): the named instance variables of the object kept under ref, in slot order (Behavior >> allInstanceVariableNames), all read in one step with their names, for the class may change while the answer is made, each as describeField:value: answers it — a field with state gains a handle of its own, so the page navigates through them; of a block and of a context what their protocol tells, and of a class nothing (fieldsByProtocolOf:); [] for an object without named instance variables (any other runtime-protected object keeps its state in slots its protocol reads; the indexed elements are inspect.elements', a page at a time since slice WS-E9.2). notReadable when this session's task may not read the object, notFound and badRequest for the ref."
	| object failure slots |
	object := self inspectedFor: args id: id.
	object isNil ifTrue: [ ^ self ].
	failure := self readFailureOf: object.
	failure isNil ifFalse: [ ^ self replyNotReadable: id object: object failure: failure ].
	(self isStandIn: object) ifTrue: [
		^ self reply: id result: { self describeField: 'oid' value: object oid. self describeField: 'timeline' value: object timeline } ].
	(self fieldsByProtocolOf: object) ifNotNil: [ :fields | ^ self reply: id result: fields ].
	slots := object basicNamedSlotsAfter: nil names: true.
	self
		reply: id
		result: ((1 to: slots size by: 2) collect: [ :index | self describeField: (slots at: index) value: (slots at: index + 1) ]) asArray
]

{ #category : #'operations - inspector' }
ToolSession >> fieldsByProtocolOf: anObject [
	"What inspect.fields answers of an object whose state nobody reads by slots, or nil for any other object (section 28.1, 28.2). A block: describeBlock:. A context: its method, since its variables are for its own process while it runs, and a later request is never that. A class: nothing; the browser shows its variables."
	| class |
	class := Behavior classOf: anObject.
	class == BlockClosure ifTrue: [ ^ self describeBlock: anObject ].
	class == Context ifTrue: [ ^ { self describeField: 'method' value: anObject homeMethod } ].
	(Behavior isClass: anObject) ifTrue: [ ^ #() ].
	^ nil
]

{ #category : #'operations - inspector' }
ToolSession >> describeBlock: aBlock [
	"The variables that aBlock uses of the scopes around it, its receiver if it uses one, and its method, each as describeField:value: answers it: with what they held when aBlock got its handle (variablesOfBlock:). Where they could not be read then, in a block that lies in another object for instance, the names alone, readable false."
	| kept fields |
	kept := self variablesKeptOf: aBlock.
	fields := kept isNil
		ifTrue: [ aBlock variableNames collect: [ :each | Dictionary new at: 'name' put: each asString; at: 'className' put: ''; at: 'readable' put: false; at: 'printString' put: nil; yourself ] ]
		ifFalse: [ kept collect: [ :each | self describeField: each key value: each value ] ].
	^ fields asArray , { self describeField: 'method' value: aBlock compiledBlock method }
]

{ #category : #'operations - inspector' }
ToolSession >> variablesKeptOf: aBlock [
	"What was read of aBlock when it got its handle, or nil."
	self inspected do: [ :each | (each at: 2) == aBlock ifTrue: [ ^ each at: 3 ] ].
	^ nil
]

{ #category : #'operations - inspector' }
ToolSession >> variablesOfBlock: anObject [
	"What each variable holds now that a block uses of the scopes around it, and its receiver if it uses one, each name -> value; nil where this process didn't make the block, and for any other object. Nobody but the process that made a block may read them (section 6.8.11). In a served session that is the evaluation's: each request is another turn of my actor, so they are read here, where the evaluation answers the block, and kept with its handle."
	(Behavior classOf: anObject) == BlockClosure ifFalse: [ ^ nil ].
	^ [ | fields |
	fields := anObject variableNames collect: [ :each | each -> (anObject variableNamed: each) ].
	anObject captureManifest referencesSelf ifTrue: [ fields , { 'receiver' -> (anObject basicAt: 3) } ] ifFalse: [ fields ] ]
		on: OwnershipError
		do: [ :error | error return: nil ]
]

{ #category : #'operations - inspector' }
ToolSession >> inspectElements: args id: id [
	"inspect.elements { ref, from?, limit? } (ADR-021 D.3; section 28.1; slice WS-E9.2, the paging the owner cut from 0.1, D37 question 6): one page of the indexed elements of the object kept under ref, read under this session's task's authority through Object >> basicSize and basicAt: — { ref, size, from, limit, elements: [{ index, name, className, printString, readable, ref? }] }, size the object's indexed size (0 for an object without indexed slots, and for a protocol object or any other runtime-protected one, whose slots are its protocol's: section 28.2), the elements from from (1 by default) to at most from + limit - 1 (limit 1 to elementsPageMaximum, elementsPageDefault by default), each as describeField:value: answers a field — an element with state gains a handle of its own, an element this session may not read is readable false —, none past the end. notReadable when the task may not read the object; badRequest for a from that is not a positive Integer or a limit out of range; notFound and badRequest for the ref."
	| object failure from limit size elements |
	object := self inspectedFor: args id: id.
	object isNil ifTrue: [ ^ self ].
	failure := self readFailureOf: object.
	failure isNil ifFalse: [ ^ self replyNotReadable: id object: object failure: failure ].
	from := args at: 'from' ifAbsent: [ 1 ].
	(from isInteger and: [ from >= 1 ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'from must be a positive Integer, the first element''s index' ].
	limit := args at: 'limit' ifAbsent: [ self class elementsPageDefault ].
	(limit isInteger and: [ limit between: 1 and: self class elementsPageMaximum ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', self class elementsPageMaximum printString ].
	size := ((self isProtocolObject: object) or: [ object basicIsProtected ]) ifTrue: [ 0 ] ifFalse: [ object basicSize ].
	elements := OrderedCollection new.
	from to: (from + limit - 1 min: size) do: [ :index |
		elements add: ((self describeField: index printString value: (object basicAt: index))
			at: 'index' put: index;
			yourself) ].
	self reply: id result: (Dictionary new
		at: 'ref' put: (args at: 'ref');
		at: 'size' put: size;
		at: 'from' put: from;
		at: 'limit' put: limit;
		at: 'elements' put: elements asArray;
		yourself)
]

{ #category : #'operations - inspector' }
ToolSession >> inspectId: args id: id [
	"inspect.id { ref } (ADR-021 D.3; section 2.1, 2.5): { id }, the numeric object ID of the object kept under ref (IdentityObject >> objectId; ADR-001's lazy side table) — answered on request only, since observing an ID reserves it for good (section 2.5); refused { reason: MessageNotUnderstood, properties: [objectId] } for a value, which has no allocation identity and so no ID (section 2.1: a value does not understand objectId, and the primitive refuses one before any reservation); notReadable when this session's task may not read the object — the inspector reserves nothing for another principal's object —, notFound and badRequest for the ref."
	| object failure objectId |
	object := self inspectedFor: args id: id.
	object isNil ifTrue: [ ^ self ].
	failure := self readFailureOf: object.
	failure isNil ifFalse: [ ^ self replyNotReadable: id object: object failure: failure ].
	(self isStandIn: object) ifTrue: [
		^ self replyError: id details: (Dictionary new
			at: 'tag' put: 'refused';
			at: 'reason' put: 'MessageNotUnderstood';
			at: 'properties' put: #('objectId');
			at: 'text' put: 'a stand-in has no numeric object ID: the remote object it names has an OID, which inspect.fields answers';
			yourself) ].
	objectId := [ object objectId ] on: MessageNotUnderstood do: [ :e | e return: nil ].
	objectId isNil ifTrue: [
		^ self replyError: id details: (Dictionary new
			at: 'tag' put: 'refused';
			at: 'reason' put: 'MessageNotUnderstood';
			at: 'properties' put: #('objectId');
			at: 'text' put: 'a value has no numeric object ID: only an identity object has one (section 2.1), and a ' , (Behavior nameOf: object class) asString , ' is a value';
			yourself) ].
	self reply: id result: (Dictionary new
		at: 'id' put: objectId;
		yourself)
]

{ #category : #'operations - inspector' }
ToolSession >> inspectRelease: args id: id [
	"inspect.release { ref } (ADR-021 D.3): true once the object kept under ref is released — the table no longer keeps it alive, and the handle is never handed out again —; notFound and badRequest for the ref."
	(self inspectedFor: args id: id) isNil ifTrue: [ ^ self ].
	self releaseHandle: (args at: 'ref').
	self reply: id result: true
]

{ #category : #'operations - inspector' }
ToolSession >> owner: args id: id [
	"diag.owner { ref } (ADR-021 D.3; section 31): { domain, pid, actor, referenceFree } of the object kept under ref — RuntimeDiagnostics ownerOf:'s record read generically (describeRecord:named:, ownerFieldNames; an element a later runtime appends as field5): the owning domain (process, actor, shared, image, value, runtime, readOnly, escrow, discarded, retired), the owning process's pid, the owning actor's reference hash (diag.actors' referenceHash), the reference-free mark; never a worker, a tag, an address or a record index. A diagnostic, outside the lifecycle answers of inspect.*: it reads none of the object's contents, so it answers for an object this session's task may not read as well. notFound and badRequest for the ref."
	| object |
	object := self inspectedFor: args id: id.
	object isNil ifTrue: [ ^ self ].
	self reply: id result: (self describeRecord: (RuntimeDiagnostics ownerOf: object) named: self class ownerFieldNames)
]

{ #category : #'operations - conflicts' }
ToolSession >> absentArgumentOf: args id: id [
	"A save's absent argument (ADR-035 K.3; slice WS-MV2): true for a New pane's save, whose base is the target's absence; false when not given; nil after a badRequest reply."
	| absent |
	absent := args at: 'absent' ifAbsent: [ false ].
	(absent == true or: [ absent == false ]) ifTrue: [ ^ absent ].
	self replyError: id tag: 'badRequest' text: 'absent must be true or false: true for a new method or class, whose base is that it does not exist'.
	^ nil
]

{ #category : #'operations - conflicts' }
ToolSession >> applyExpectingAbsent: aBoolean change: aCodeChange [
	"applyCodeChange: of aCodeChange — with aBoolean expecting its target absent (ADR-035 K.3; slice WS-MV2): PackageManager's turn compares the target's state with the absence before it applies anything (expecting:during:, the replay's check of WS-RJ1, PackageManager >> priorStateOf:) and refuses the change as stale when another writer made the target meanwhile, so that a New pane never overwrites a method or a class created since it opened."
	aBoolean ifFalse: [ ^ self applyCodeChange: aCodeChange ].
	^ self expecting: (ChangeJournal textOfState: #absent) during: [ self applyCodeChange: aCodeChange ]
]

{ #category : #'operations - conflicts' }
ToolSession >> selectorOfSource: aString [
	"The selector a method's source declares, as text, or '(a method)' when it does not parse."
	^ [ (Parser parseMethod: aString) selector asString ] on: Error do: [ :error | error return: '(a method)' ]
]

{ #category : #'operations - conflicts' }
ToolSession >> replyExists: id text: aString [
	"stale { exists: true } (ADR-035 K.3; slice WS-MV2): a save whose base was the target's absence — a New method or New class pane's — found the target made by another writer since; nothing changed. The page shows the two side by side, the base absent."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'stale';
		at: 'text' put: aString;
		at: 'exists' put: true;
		yourself)
]

{ #category : #'operations - conflicts' }
ToolSession >> replyClassExists: id name: aClassName [
	"replyExists:text: for a New class pane whose class name another writer bound meanwhile."
	self replyExists: id text: 'a class ', aClassName asString, ' exists in the image, and a new class''s save expects none: nothing changed — compare the two'
]

{ #category : #'operations - conflicts' }
ToolSession >> class: aClass isAtBase: aBase [
	"Whether aClass's header and comment are those of aBase, { definition, comment } as code.class answered them when the class pane loaded (slice WS-MV2; a missing comment is the empty one)."
	^ (self definitionOf: aClass) = (aBase at: 'definition')
		and: [ ((Behavior commentOf: aClass) ifNil: [ '' ]) = ((aBase at: 'comment' ifAbsent: [ nil ]) ifNil: [ '' ]) ]
]

{ #category : #'operations - conflicts' }
ToolSession >> replyClassStale: id class: aClassOrNil [
	"stale { definition, comment, state } (ADR-035 K.3; slice WS-MV2): the class pane's save named the header and the comment it loaded, and another writer changed either since — the header as I render it compared before, the deciding parts and the comment in PackageManager's turn (classBaseOf:class:) —; nothing changed. The error carries theirs, the class's header, comment and state now, which the page shows beside the base and the pane's text; a class removed since is stale { removed: true }, its header and comment null."
	aClassOrNil == nil ifTrue: [
		^ self replyError: id details: (Dictionary new
			at: 'tag' put: 'stale';
			at: 'text' put: 'the class was removed from the image since the class pane loaded it: compare — Keep mine defines it again —; nothing changed';
			at: 'removed' put: true;
			at: 'definition' put: nil;
			at: 'comment' put: nil;
			yourself) ].
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'stale';
		at: 'text' put: (Behavior nameOf: aClassOrNil) asString, ' changed in the image since the class pane loaded it: compare the two versions — keep yours, take theirs or merge them —; nothing changed';
		at: 'definition' put: (self definitionOf: aClassOrNil);
		at: 'comment' put: ((Behavior commentOf: aClassOrNil) ifNil: [ '' ]);
		at: 'state' put: (self classStateOf: aClassOrNil);
		yourself)
]

{ #category : #'operations - conflicts' }
ToolSession >> classStateOf: aClass [
	"The class's deciding parts as PackageManager's turn compares them (PackageManager classStateOf:), or nil when the manager cannot be asked (inside a transaction)."
	^ [ PackageManager classStateOf: (Behavior nameOf: aClass) ] on: Error do: [ :error | error return: nil ]
]

{ #category : #'operations - conflicts' }
ToolSession >> classBaseOf: aBase class: aClass [
	"What PackageManager's turn expects of the class a pane's save changes (PackageManager >> apply:…expecting:): the expectation list's entry { 'class <name>'. state. comment } — the state the pane loaded (base's state, which code.class answered) or, from an older page, the class's now, and the comment the pane loaded —, so that a change between the session's comparison and the turn is refused stale too."
	| var state |
	state := aBase at: 'state' ifAbsent: [ nil ].
	(state isKindOf: String) ifFalse: [ state := self classStateOf: aClass ].
	"Since the merge with slice WS-MV3 the expectation list's entry for the class, the one form the manager's turn compares for the page and the MCP endpoint alike (PackageManager class >> isExpectationList:): a method change in the same request finds no entry of its own and expects nothing."
	^ { { 'class ', (Behavior nameOf: aClass) asString. state. (aBase at: 'comment' ifAbsent: [ nil ]) ifNil: [ '' ] } asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #'operations - views' }
ToolSession class >> viewNameLimit [
	"The longest view name changes.watch takes."
	^ 40
]

{ #category : #'operations - views' }
ToolSession class >> changesListDefault [
	"How many records changes.list answers when the page names no limit."
	^ 200
]

{ #category : #'operations - views' }
ToolSession >> views [
	"The views of my page that registered what they show (changes.watch), by name: ToolViews; nil before the first."
	^ views
]

{ #category : #'operations - views' }
ToolSession >> dependentOfView: aViewName queue: aSharedQueue [
	"The CodeDependent of my view aViewName (ADR-035 K.2: a tab's view is a dependent of its own, by its session's number and the view — CodeDependent tab:view:notifying:, WS-MV1's review, m4): my writer the owner — 'browser session 3' — and the view, told through aSharedQueue's reference, my views' registrations together at most CodeDependent tabLimit. A change my tab made itself — through the browser, or one of its evaluations — is not delivered to the view (SystemChange >> isMadeBy:): the page applies those from the stream."
	^ CodeDependent owner: self writer view: aViewName notifying: aSharedQueue reference limit: CodeDependent tabLimit
]

{ #category : #'operations - views' }
ToolSession >> viewNamed: aViewName [
	"My ToolView named aViewName, made the first time with its queue — changeQueueCapacity notices — and its dependent."
	views isNil ifTrue: [ views := Dictionary new ].
	^ views at: aViewName ifAbsentPut: [ | queue |
		queue := self watched: (SharedQueue new: self class changeQueueCapacity producers: #one consumers: #one).
		ToolView named: aViewName dependent: (self dependentOfView: aViewName queue: queue) queue: queue ]
]

{ #category : #'operations - views' }
ToolSession >> isViewName: anObject [
	"Whether anObject names a view: a String of 1 to viewNameLimit of A to Z in either case, digits, - and _."
	(anObject isKindOf: String) ifFalse: [ ^ false ].
	(anObject size between: 1 and: self class viewNameLimit) ifFalse: [ ^ false ].
	^ anObject allSatisfy: [ :each | (each codePoint < 128 and: [ each isAlphaNumeric ]) or: [ each = $- or: [ each = $_ ] ] ]
]

{ #category : #'operations - views' }
ToolSession >> aspectPartsOf: aKind [
	"The names an aspect of aKind names (CodeAspect's class comment): #class, #side, #selector, #package."
	aKind == #method ifTrue: [ ^ #(#class #side #selector) ].
	aKind == #protocols ifTrue: [ ^ #(#class #side) ].
	(#(#definition #comment #references #class) includes: aKind) ifTrue: [ ^ #(#class) ].
	(#(#implementors #senders) includes: aKind) ifTrue: [ ^ #(#selector) ].
	(#(#classes #packageRecord #package) includes: aKind) ifTrue: [ ^ #(#package) ].
	^ #()
]

{ #category : #'operations - views' }
ToolSession >> aspectOf: anItem [
	"The CodeAspect a changes.watch item { kind, class?, side?, selector?, package? } names, or nil when it names none: kind one of CodeAspect kinds and, as strings, the names that kind needs (aspectPartsOf:) — side instance or class —; the others are ignored."
	| word kind parts part var className var side var selector var package |
	(anItem isKindOf: Dictionary) ifFalse: [ ^ nil ].
	word := anItem at: 'kind' ifAbsent: [ nil ].
	(word isKindOf: String) ifFalse: [ ^ nil ].
	kind := CodeAspect kinds detect: [ :each | each asString = word ] ifNone: [ nil ].
	kind isNil ifTrue: [ ^ nil ].
	parts := self aspectPartsOf: kind.
	part := [ :key | | value |
		value := anItem at: key ifAbsent: [ nil ].
		((value isKindOf: String) and: [ value notEmpty ]) ifFalse: [ ^ nil ].
		value ].
	(parts includes: #class) ifTrue: [ className := part value: 'class' ].
	(parts includes: #side) ifTrue: [
		side := part value: 'side'.
		(side = 'instance' or: [ side = 'class' ]) ifFalse: [ ^ nil ].
		side := side asSymbol ].
	(parts includes: #selector) ifTrue: [ selector := part value: 'selector' ].
	(parts includes: #package) ifTrue: [ package := part value: 'package' ].
	^ [ CodeAspect kind: kind className: className side: side selector: selector package: package ]
		on: InvalidArgument
		do: [ :error | error return: nil ]
]

{ #category : #'operations - views' }
ToolSession >> describeAspect: aCodeAspect [
	"A CodeAspect as the page names it: { kind, class, side, selector, package }, the names it does not have null."
	| text |
	text := [ :each | each ifNil: [ nil ] ifNotNil: [ :name | name asString ] ].
	^ Dictionary new
		at: 'kind' put: aCodeAspect kind asString;
		at: 'class' put: (text value: aCodeAspect className);
		at: 'side' put: (text value: aCodeAspect side);
		at: 'selector' put: (text value: aCodeAspect selector);
		at: 'package' put: (text value: aCodeAspect package);
		yourself
]

{ #category : #'operations - views' }
ToolSession >> watchView: args id: id [
	"changes.watch { view, items } → { view, seq, count } (ADR-035 K.2, K.3; the administrator's decision D140; slice WS-MV2): the view of my page named view — the browser's lists and panes are 'browser' — registers what it shows, items the aspects { kind, class?, side?, selector?, package? } (aspectOf:), replacing what it registered before: an aspect no longer named is dropped (SystemChangeNotifier unregister:for:), a new one registered (CodeAspect >> addDependent:base:implicit:, implicit: a view's reads) from the base seq, the seq published last — taken before the page reads what it registered, since the page sends changes.watch before its reads, so that a change after the base reaches the view whatever the read saw (more notices, never fewer) —; the same items again change nothing, no items drop them all. The view is a dependent of its own (dependentOfView:queue:), told through its queue, which run drains: a change of a registered aspect, by any writer but this tab — whose own changes, its evaluations' included, re-base the view's registrations instead (CodeRegistry; the page applies them from the stream) —, as changes.changed with the stream's fields and view and aspect, the registered aspect it touched; a gap mark as changes.gap { view, lost }; the registry's drop of registrations as changes.gap { view, lost: 0, dropped }, after which the view registers again (viewOutput:of:). Answers how many aspects the view registered and the base. badRequest for a view that is no name (isViewName:), items that are no array of aspects."
	| name items aspects view base old |
	name := args at: 'view' ifAbsent: [ nil ].
	(self isViewName: name) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'changes.watch needs a view: a name of 1 to ', self class viewNameLimit printString, ' letters, digits, - or _' ].
	items := args at: 'items' ifAbsent: [ nil ].
	items isArray ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'changes.watch needs items: an array of aspects { kind, class?, side?, selector?, package? }' ].
	aspects := OrderedCollection new.
	items do: [ :each | | aspect |
		aspect := self aspectOf: each.
		aspect isNil ifTrue: [
			^ self replyError: id tag: 'badRequest' text: 'an aspect is { kind, class?, side?, selector?, package? }: kind one of ', (CodeAspect kinds collect: [ :kind | kind asString ]) asArray printString, ' with the names it needs, side instance or class' ].
		(aspects includes: aspect) ifFalse: [ aspects add: aspect ] ].
	view := self viewNamed: name.
	base := SystemChangeNotifier latestSeq.
	old := view aspects.
	old do: [ :each | (aspects includes: each) ifFalse: [ SystemChangeNotifier unregister: each for: view dependent ] ].
	aspects do: [ :each | (old includes: each) ifFalse: [ each addDependent: view dependent base: base implicit: true ] ].
	view aspects: aspects asArray.
	self reply: id result: (Dictionary new
		at: 'view' put: name;
		at: 'seq' put: base;
		at: 'count' put: aspects size;
		yourself)
]

{ #category : #'operations - views' }
ToolSession >> viewOutput: anItem of: aToolView [
	"Push one notice from aToolView's queue (CodeDependent's class comment): the triple { kind. change. aspect } as changes.changed — describeStreamChange:'s fields with view and aspect (describeAspect:) —, an Integer gap mark as changes.gap { view, lost }, { #dropped. n. nil } as changes.gap { view, lost: 0, dropped: n } — the bounded registry dropped or coarsened registrations: the view's are released here, and the page registers what it shows again and reloads it. Answers whether it went out."
	[ anItem isInteger
		ifTrue: [ self pushEvent: 'changes.gap' data: (Dictionary new at: 'view' put: aToolView name; at: 'lost' put: anItem; yourself) ]
		ifFalse: [
			(anItem at: 1) == #dropped
				ifTrue: [
					SystemChangeNotifier releaseDependent: aToolView dependent.
					aToolView aspects: #().
					self pushEvent: 'changes.gap' data: (Dictionary new at: 'view' put: aToolView name; at: 'lost' put: 0; at: 'dropped' put: (anItem at: 2); yourself) ]
				ifFalse: [ | data |
					data := self describeStreamChange: (anItem at: 2).
					data at: 'view' put: aToolView name.
					data at: 'aspect' put: (self describeAspect: (anItem at: 3)).
					self pushEvent: 'changes.changed' data: data ] ] ]
		on: NetError
		do: [ :ex | ^ false ].
	^ true
]

{ #category : #'operations - views' }
ToolSession >> listChanges: args id: id [
	"changes.list { limit? } → { seq, changes } (ADR-035 K.3; slice WS-MV2): the records the notifier's ring keeps, the latest limit of them (changesListDefault when absent, at most the ring's capacity), newest first, each described as changes.changed describes one (describeStreamChange:), and seq, the seq published last — what the Changes view lists when it opens and after a gap of the stream. badRequest for a limit that is not a positive Integer up to the ring's capacity."
	| limit var answer since records |
	limit := args at: 'limit' ifAbsent: [ self class changesListDefault ].
	(limit isInteger and: [ limit between: 1 and: SystemChangeNotifier ringCapacity ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'limit must be an Integer from 1 to ', SystemChangeNotifier ringCapacity printString ].
	since := SystemChangeNotifier latestSeq - limit max: 0.
	answer := SystemChangeNotifier changesSince: since.
	(answer at: 2) isNil ifTrue: [ answer := SystemChangeNotifier changesSince: since + (answer at: 3) ].
	records := (answer at: 2) ifNil: [ #() ].
	self reply: id result: (Dictionary new
		at: 'seq' put: (answer at: 1);
		at: 'changes' put: (records reversed collect: [ :each | self describeStreamChange: each ]) asArray;
		yourself)
]

{ #category : #'operations - views' }
ToolSession >> changeVersions: args id: id [
	"changes.versions { seq } → describeStreamChange:'s fields with source and previous (ADR-035 K.3; slice WS-MV2): the sources of the method a record of the ring installed and of the method it replaced or removed — null where there is none or the image keeps no source —, which the Changes view shows with the difference between them. notFound for a seq the ring no longer (or not yet) holds, badRequest for one that is not a positive Integer."
	| seq answer record result |
	seq := args at: 'seq' ifAbsent: [ nil ].
	(seq isInteger and: [ seq >= 1 ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'changes.versions needs a seq: a positive Integer, a change''s number in the stream' ].
	answer := SystemChangeNotifier changesSince: seq - 1.
	record := (answer at: 2) ifNotNil: [ :records | records detect: [ :each | each seq = seq ] ifNone: [ nil ] ].
	record isNil ifTrue: [
		^ self replyError: id tag: 'notFound' text: 'no change ', seq printString, ' in the stream''s ring: it keeps the latest ', SystemChangeNotifier ringCapacity printString, ' changes' ].
	result := self describeStreamChange: record.
	"The ring's records are light (WS-MV1's batch fix): their texts, never a method."
	result at: 'source' put: record sourceText.
	result at: 'previous' put: record previousSourceText.
	self reply: id result: result
]

{ #category : #'operations - views' }
ToolSession >> marks: args id: id [
	"changes.marks {} → { workspaces, packages, classes, methods, wholeClasses, wholePackages } (ADR-035 K.3, the marks on what Claude depends on; slice WS-MV2): what the MCP workspaces' registrations name, read from the registry (SystemChangeNotifier aspectsWithOwnersBeginning: 'workspace ') — workspaces the owners, packages and classes objects from a name to the owners whose registrations name it (a class's package counting for the package; the references to a class are not the class), methods an object from 'Class side selector' to the owners of a method's registration, and since slice WS-MV3b (WS-MV2's review) wholeClasses and wholePackages objects from the name a coarse registration covers whole to that registration's owners alone, so that a method's mark under a whole class names who registered the whole class, not every owner of something in it. What the browser marks in its lists, so that the user knows which edit reaches Claude."
	| pairs owners packages classes methods wholeClasses wholePackages add |
	pairs := SystemChangeNotifier aspectsWithOwnersBeginning: 'workspace '.
	owners := Set new.
	packages := Dictionary new.
	classes := Dictionary new.
	methods := Dictionary new.
	wholeClasses := Dictionary new.
	wholePackages := Dictionary new.
	add := [ :table :key :who | (table at: key ifAbsentPut: [ Set new ]) addAll: who ].
	pairs do: [ :pair | | aspect who |
		aspect := pair at: 1.
		who := (pair at: 2) collect: [ :each | each asString ].
		owners addAll: who.
		aspect package isNil ifFalse: [ add value: packages value: aspect package asString value: who ].
		(aspect className notNil and: [ aspect kind ~~ #references ]) ifTrue: [ | name |
			name := aspect className asString.
			add value: classes value: name value: who.
			(self boundClassNamed: name) == nil ifFalse: [ add value: packages value: (self packageNameOf: (self boundClassNamed: name)) value: who ] ].
		aspect kind == #method ifTrue: [
			add value: methods value: aspect className asString, ' ', aspect side asString, ' ', aspect selector asString value: who ].
		aspect kind == #class ifTrue: [ add value: wholeClasses value: aspect className asString value: who ].
		aspect kind == #package ifTrue: [ add value: wholePackages value: aspect package asString value: who ] ].
	self reply: id result: (Dictionary new
		at: 'workspaces' put: owners asArray sorted;
		at: 'packages' put: (self sortedValuesOf: packages);
		at: 'classes' put: (self sortedValuesOf: classes);
		at: 'methods' put: (self sortedValuesOf: methods);
		at: 'wholeClasses' put: (self sortedValuesOf: wholeClasses);
		at: 'wholePackages' put: (self sortedValuesOf: wholePackages);
		yourself)
]

{ #category : #'operations - views' }
ToolSession >> sortedValuesOf: aDictionary [
	"aDictionary of Sets as a Dictionary of sorted Arrays, for the JSON answer."
	| out |
	out := Dictionary new.
	aDictionary keysAndValuesDo: [ :key :value | out at: key put: value asArray sorted ].
	^ out
]

{ #category : #'operations - activity' }
ToolSession class >> activityQueueCapacity [
	"How many activity records this session's queue holds before the listener counts what it misses (a gap)."
	^ 64
]

{ #category : #'operations - activity' }
ToolSession >> subscribeActivity: id [
	"activity.subscribe → true (ADR-035 K.3; slice WS-MV2): this session's activity queue (activityQueueCapacity records) handed to the listener actor in a one-way message (HttpServer >> subscribeActivity:) and true answered at once — the listener subscribes it in its next turn, so what happens before that turn is not heard (the wording since slice WS-MV3b, WS-MV2's review) —; from then on the listener puts on it what happens to the server's sessions — a tab's session or an MCP workspace opened or closed, an evaluation or a test run started, ended or cancelled — and counts what it has no room for, and run pushes each as an activity event (activityOutput:). What the Processes view hears between its samples. unavailable without a listener."
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor: no activity to hear' ].
	activityQueue isNil ifTrue: [ activityQueue := self watched: (SharedQueue new: self class activityQueueCapacity producers: #one consumers: #one) ].
	[ listener send: #subscribeActivity: with: activityQueue reference ]
		on: Error
		do: [ :error | ^ self replyError: id tag: 'unavailable' text: 'the listener actor takes no subscription: ', (self failureText: error) ].
	self reply: id result: true
]

{ #category : #'operations - activity' }
ToolSession >> unsubscribeActivity [
	"activity.unsubscribe, and the end of the session: the listener drops my activity queue (a one-way message)."
	(activityQueue isNil or: [ listener isNil ]) ifTrue: [ ^ self ].
	[ listener send: #unsubscribeActivity: with: activityQueue reference ] on: Error do: [ :error | error return: nil ]
]

{ #category : #'operations - activity' }
ToolSession >> noteActivity: aKind [
	"Tell the listener what happened to my session — #evaluationStarted, #evaluationEnded, #evaluationCancelled (ADR-035 K.3; slice WS-MV2) —, a one-way message, which it puts on every subscribed activity queue (HttpServer >> noteActivity:); nothing without a listener."
	listener isNil ifTrue: [ ^ self ].
	[ listener send: #noteActivity: with: { aKind. self sessionNumber. self role. self workspaceName } asReadOnlyCopy ]
		on: Error
		do: [ :error | error return: nil ]
]

{ #category : #'operations - activity' }
ToolSession >> activityOutput: anItem [
	"Push one item of my activity queue as an activity event: a record { kind. session. role. name. millis } (HttpServer >> noteActivity:) as { kind, session, role, name, time } — time the wall clock's milliseconds when the listener took it —, a gap mark as { kind: gap, lost }. Answers whether it went out."
	[ anItem isInteger
		ifTrue: [ self pushEvent: 'activity' data: (Dictionary new at: 'kind' put: 'gap'; at: 'lost' put: anItem; yourself) ]
		ifFalse: [
			self pushEvent: 'activity' data: (Dictionary new
				at: 'kind' put: (anItem at: 1) asString;
				at: 'session' put: (anItem at: 2);
				at: 'role' put: ((anItem at: 3) ifNotNil: [ :each | each asString ]);
				at: 'name' put: ((anItem at: 4) ifNotNil: [ :each | each asString ]);
				at: 'time' put: (anItem at: 5);
				yourself) ] ]
		on: NetError
		do: [ :ex | ^ false ].
	^ true
]

{ #category : #'operations - approvals' }
ToolSession class >> approvalQueueCapacity [
	"How many changes of the approvals this session's queue holds before the listener counts what it misses (a gap)."
	^ 64
]

{ #category : #'operations - approvals' }
ToolSession >> subscribeApprovals: id [
	"approvals.subscribe → { approvals } (ADR-035 K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b): this session's approvals queue (approvalQueueCapacity changes) handed to the listener actor (HttpServer >> subscribeApprovals:, a one-way message), then the approvals pending now (pendingApprovals, a request the listener answers after the subscription, the same sender's messages in order): every change after them comes as an approval event — { kind: asked, approval }, { kind: answered, approval, decision, session }, { kind: settled, approval, how }, { kind: gap, lost } and, since slice WS-MV7 (the administrator's decision D145), { kind: granted, grant }, { kind: grantEnded, grant, how } (approvalOutput:) —, so that the page lists what the MCP endpoint asks the user and the grants in force (the answer's grants, as approvals.list's). unavailable without a listener."
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor: no approvals to show' ].
	approvalQueue isNil ifTrue: [ approvalQueue := self watched: (SharedQueue new: self class approvalQueueCapacity producers: #one consumers: #one) ].
	[ listener send: #subscribeApprovals: with: approvalQueue reference ]
		on: Error
		do: [ :error | ^ self replyError: id tag: 'unavailable' text: 'the listener actor takes no subscription: ', (self failureText: error) ].
	^ self listApprovals: id
]

{ #category : #'operations - approvals' }
ToolSession >> unsubscribeApprovals [
	"approvals.unsubscribe, and the end of the session: the listener drops my approvals queue (a one-way message)."
	(approvalQueue isNil or: [ listener isNil ]) ifTrue: [ ^ self ].
	[ listener send: #unsubscribeApprovals: with: approvalQueue reference ] on: Error do: [ :error | error return: nil ]
]

{ #category : #'operations - approvals' }
ToolSession >> pendingApprovals [
	"The listener's pending approvals, read-only records (ApprovalBoard), or nil when it answers none."
	listener isNil ifTrue: [ ^ nil ].
	^ [ (listener request: #pendingApprovals) value ] on: Error do: [ :error | error return: nil ]
]

{ #category : #'operations - approvals' }
ToolSession >> standingGrants [
	"The listener's grants in force, read-only records (ApprovalBoard >> grants; slice WS-MV7), or none."
	listener isNil ifTrue: [ ^ #() ].
	^ [ (listener request: #standingGrants) value ] on: Error do: [ :error | error return: #() ]
]

{ #category : #'operations - approvals' }
ToolSession >> describeGrant: aRecord [
	"A grant's record (McpEndpoint >> boardRecordOfGrant:) as the page reads it: { grant, client, session, by, at, approval } — the Claude Code session's id, the granting workspace's session number, who gave it ('the dialog', 'browser session 3'), when (wall-clock milliseconds) and the approval it came with (D145; slice WS-MV7) —, since slice WS-MV8 with writer, the writer the grant is ('Claude Code session' and the id, or 'Claude Code' and the one writer name of all of one's sessions, D146), where the record names it."
	| grant |
	grant := Dictionary new
		at: 'grant' put: (aRecord at: 1);
		at: 'client' put: (aRecord at: 2);
		at: 'session' put: (aRecord at: 3);
		at: 'by' put: (aRecord at: 4);
		at: 'at' put: (aRecord at: 5);
		at: 'approval' put: (aRecord at: 6);
		yourself.
	(aRecord size >= 7 and: [ (aRecord at: 7) isKindOf: String ]) ifTrue: [ grant at: 'writer' put: (aRecord at: 7) ].
	^ grant
]

{ #category : #'operations - approvals' }
ToolSession >> revokeGrant: args id: id [
	"approvals.revoke { grant } → { grant } (the administrator's decision D145; slice WS-MV7): the user's Revoke of grant grant in the Approvals view, handed to the listener with my session's id (HttpServer >> revokeGrant:presenting:), which takes it only from a live tab and puts it on the MCP endpoint's queue; the endpoint ends the grant, which a grantEnded event tells. unavailable without a listener, badRequest without a number, notFound for no such grant, refused for a session that is no live tab."
	| number taken |
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor: no grants to revoke' ].
	number := args at: 'grant' ifAbsent: [ nil ].
	number isInteger ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'approvals.revoke takes { grant: its number }' ].
	sessionToken isNil ifTrue: [ ^ self replyError: id tag: 'refused' text: 'only a browser tab''s session revokes a grant' ].
	taken := [ (listener request: #revokeGrant:presenting: withArguments: { number. sessionToken text }) value ]
		on: Error
		do: [ :error | ^ self replyError: id tag: 'unavailable' text: 'the listener actor takes no revocation: ', (self failureText: error) ].
	taken == #taken ifTrue: [ ^ self reply: id result: (Dictionary new at: 'grant' put: number; yourself) ].
	taken == #refused ifTrue: [ ^ self replyError: id tag: 'refused' text: 'only a live browser tab''s session revokes a grant' ].
	taken == #notFound ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'grant ', number printString, ' is not in force: it was revoked or has ended' ].
	^ self replyError: id tag: 'unavailable' text: 'no MCP endpoint takes the revocation now (', taken asString, '): try again'
]

{ #category : #'operations - approvals' }
ToolSession >> listApprovals: id [
	"approvals.list → { approvals, grants }: the approvals the MCP endpoint asked on this image and has not settled, oldest first (describeApproval:), and since slice WS-MV7 the grants in force (describeGrant:; D145); unavailable without a listener."
	| records |
	records := self pendingApprovals.
	records isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor: no approvals to show' ].
	self reply: id result: (Dictionary new
		at: 'approvals' put: (records collect: [ :each | self describeApproval: each ]) asArray;
		at: 'grants' put: (self standingGrants collect: [ :each | self describeGrant: each ]) asArray;
		yourself)
]

{ #category : #'operations - approvals' }
ToolSession >> answerApproval: args id: id [
	"approvals.answer { approval, decision } → { approval, decision } (slice WS-MV3b; D142): the user's answer to the approval numbered approval, decision one of its choices — replace or keep for a write (and since slice WS-MV7 the grant's, replace, and don't ask again for this session, where the approval offers it: D145), accept or keep for checkpoint's files —, handed to the listener with my session's id (HttpServer >> answerApproval:decision:presenting:), which takes it only from a live tab and puts it on the MCP endpoint's queue; the endpoint settles the approval as the dialog's answer would. notFound for an approval no longer pending, answered when a tab answered it already, refused when the listener does not take this session's id — an MCP workspace's session, a session with none —, badRequest for another decision, unavailable without a listener."
	| number decision record yes taken |
	listener isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'this session is not served by a listener actor: no approvals to answer' ].
	number := args at: 'approval' ifAbsent: [ nil ].
	decision := args at: 'decision' ifAbsent: [ nil ].
	(number isInteger and: [ decision isKindOf: String ]) ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'approvals.answer takes { approval: its number, decision: one of its choices }' ].
	record := (self pendingApprovals ifNil: [ #() ]) detect: [ :each | (each at: 1) = number ] ifNone: [ nil ].
	record isNil ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'approval ', number printString, ' is not pending: it was answered, settled or has expired' ].
	yes := decision = ((record at: 7) at: 1)
		ifTrue: [ #yes ]
		ifFalse: [ decision = ((record at: 7) at: 2)
			ifTrue: [ #no ]
			ifFalse: [ ((record at: 7) size >= 6 and: [ decision = ((record at: 7) at: 5) ]) ifTrue: [ #grant ] ifFalse: [ nil ] ] ].
	yes isNil ifTrue: [ ^ self replyError: id tag: 'badRequest' text: 'approval ', number printString, ' takes ', ((record at: 7) at: 1), ' or ', ((record at: 7) at: 2), ((record at: 7) size >= 6 ifTrue: [ ' or ', ((record at: 7) at: 5) ] ifFalse: [ '' ]) ].
	sessionToken isNil ifTrue: [ ^ self replyError: id tag: 'refused' text: 'only a browser tab''s session answers an approval' ].
	taken := [ (listener request: #answerApproval:decision:presenting: withArguments: { number. yes. sessionToken text }) value ]
		on: Error
		do: [ :error | ^ self replyError: id tag: 'unavailable' text: 'the listener actor takes no answer: ', (self failureText: error) ].
	taken == #taken ifTrue: [
		^ self reply: id result: (Dictionary new at: 'approval' put: number; at: 'decision' put: decision; yourself) ].
	taken == #refused ifTrue: [ ^ self replyError: id tag: 'refused' text: 'only a live browser tab''s session answers an approval' ].
	taken == #answered ifTrue: [ ^ self replyError: id tag: 'answered' text: 'approval ', number printString, ' was answered already' ].
	taken == #notFound ifTrue: [ ^ self replyError: id tag: 'notFound' text: 'approval ', number printString, ' is not pending: it was answered, settled or has expired' ].
	^ self replyError: id tag: 'unavailable' text: 'no MCP endpoint takes the answer now (', taken asString, '): try again'
]

{ #category : #'operations - approvals' }
ToolSession >> describeApproval: aRecord [
	"An approval's record (ApprovalBoard) as the page reads it: { approval, kind, workspace, session, tool, message, choices: { yes, no, yesMeans, noMeans, grant?, grantMeans? }, askedAt, expiresAt, state, decision?, answeredBy? } — the times the wall clock's milliseconds, state pending or answered, grant the third choice of an overwrite asked for a Claude Code session (D145; slice WS-MV7)."
	| out choices |
	choices := aRecord at: 7.
	out := Dictionary new
		at: 'approval' put: (aRecord at: 1);
		at: 'kind' put: (aRecord at: 2) asString;
		at: 'workspace' put: (aRecord at: 3);
		at: 'session' put: (aRecord at: 4);
		at: 'tool' put: (aRecord at: 5);
		at: 'message' put: (aRecord at: 6);
		at: 'choices' put: (Dictionary new
			at: 'yes' put: (choices at: 1);
			at: 'no' put: (choices at: 2);
			at: 'yesMeans' put: (choices at: 3);
			at: 'noMeans' put: (choices at: 4);
			yourself);
		yourself.
	choices size >= 6 ifTrue: [
		(out at: 'choices')
			at: 'grant' put: (choices at: 5);
			at: 'grantMeans' put: (choices at: 6) ].
	out
		at: 'askedAt' put: (aRecord at: 8);
		at: 'expiresAt' put: (aRecord at: 9);
		at: 'state' put: (aRecord at: 10) asString;
		yourself.
	(aRecord at: 11) ifNotNil: [ :answer |
		out at: 'decision' put: ((answer at: 1) == #yes
			ifTrue: [ choices at: 1 ]
			ifFalse: [ ((answer at: 1) == #grant and: [ choices size >= 6 ]) ifTrue: [ choices at: 5 ] ifFalse: [ choices at: 2 ] ]).
		out at: 'answeredBy' put: (answer at: 2) ].
	^ out
]

{ #category : #'operations - approvals' }
ToolSession >> approvalOutput: anItem [
	"Push one item of my approvals queue as an approval event: { #asked. record } as { kind: asked, approval: its description }, { #answered. number. decision. session } as { kind: answered, approval, decision: yes, no or — since slice WS-MV7 — grant, session }, { #settled. number. how } as { kind: settled, approval, how }, { #granted. record } as { kind: granted, grant: its description } and { #grantEnded. number. how } as { kind: grantEnded, grant, how } (D145), a gap mark as { kind: gap, lost }. Answers whether it went out."
	| data |
	data := Dictionary new.
	anItem isInteger
		ifTrue: [ data at: 'kind' put: 'gap'; at: 'lost' put: anItem ]
		ifFalse: [
			data at: 'kind' put: (anItem at: 1) asString.
			(anItem at: 1) == #asked ifTrue: [ data at: 'approval' put: (self describeApproval: (anItem at: 2)) ].
			(anItem at: 1) == #answered ifTrue: [
				data at: 'approval' put: (anItem at: 2); at: 'decision' put: ((anItem at: 3) == #yes ifTrue: [ 'yes' ] ifFalse: [ (anItem at: 3) == #grant ifTrue: [ 'grant' ] ifFalse: [ 'no' ] ]); at: 'session' put: (anItem at: 4) ].
			(anItem at: 1) == #settled ifTrue: [
				data at: 'approval' put: (anItem at: 2); at: 'how' put: (anItem at: 3) asString ].
			(anItem at: 1) == #granted ifTrue: [ data at: 'grant' put: (self describeGrant: (anItem at: 2)) ].
			(anItem at: 1) == #grantEnded ifTrue: [
				data at: 'grant' put: (anItem at: 2); at: 'how' put: (anItem at: 3) asString ] ].
	[ self pushEvent: 'approval' data: data ] on: NetError do: [ :ex | ^ false ].
	^ true
]

{ #category : #'operations - disk' }
ToolSession class >> codeChangingOperations [
	"The operations that change code, which a sources writer checks first (refusesChange:args:id:; ADR-035 K.7, K.8; slice WS-MV5)."
	^ #('code.save' 'code.removeMethod' 'code.removeProtocol' 'code.defineClass' 'code.removeClass' 'code.definePackage' 'code.removePackage')
]

{ #category : #'operations - disk' }
ToolSession >> refusesChange: op args: args id: id [
	"Before a code change, with a sources writer (ADR-035 K.7, K.8; slice WS-MV5): in a process that serves the project read-only every change is refused readOnly, naming the process that writes it; a change of a target whose file changed on disk since the image read or wrote it is refused conflict { files } until the file is taken in (code.loadFromDisk) or is the image's again — both before any effect (SourcesWriter >> refusalForTargets:). Answers whether it replied."
	| refusal |
	sourcesWriter isNil ifTrue: [ ^ false ].
	refusal := [ self askSourcesWriter: #refusalForTargets: with: { ((self targetsOfOperation: op args: args) collect: [ :each | each asReadOnlyCopy ]) asReadOnlyCopy } ]
		on: Error
		do: [ :error | error return: nil ].
	refusal isNil ifTrue: [ ^ false ].
	(refusal at: 1) == #readOnly ifTrue: [
		self replyError: id tag: 'readOnly' text: (refusal at: 2).
		^ true ].
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'conflict';
		at: 'text' put: (refusal at: 3);
		at: 'files' put: (refusal at: 2) asArray;
		yourself).
	^ true
]

{ #category : #'operations - disk' }
ToolSession >> targetsOfOperation: op args: args [
	"What a code change writes, as the sources writer checks it: { #class. name } — its class file and its extension files — or { #package. name }; none where the arguments do not say (the operation then answers badRequest itself)."
	| var name |
	(#('code.save' 'code.removeMethod' 'code.removeProtocol') includes: op) ifTrue: [
		name := self stringArgument: 'class' of: args.
		^ name isNil ifTrue: [ #() ] ifFalse: [ { { #class. (self classNameOfAddress: name) } } ] ].
	op = 'code.defineClass' ifTrue: [
		name := [ (ClassDefinitionReader read: (self stringArgument: 'definition' of: args)) name ] on: Error do: [ :error | error return: nil ].
		^ name isNil ifTrue: [ #() ] ifFalse: [ { { #class. name asString } }, ((self classesBelow: name asString writtenBy: args) collect: [ :each | { #class. each } ]) ] ].
	op = 'code.removeClass' ifTrue: [
		name := self stringArgument: 'name' of: args.
		^ name isNil ifTrue: [ #() ] ifFalse: [ { { #class. name } } ] ].
	name := self stringArgument: 'name' of: args.
	^ name isNil ifTrue: [ #() ] ifFalse: [ { { #package. name } } ]
]

{ #category : #'operations - disk' }
ToolSession >> classesBelow: aClassName writtenBy: args [
	"The names of the classes below the one that code.defineClass changes whose files it writes too: those whose methods it brings, and those whose methods use a variable that gets another name."
	| names methods renamed class |
	names := Set new.
	methods := args at: 'methods' ifAbsent: [ nil ].
	methods isArray ifTrue: [
		methods do: [ :each |
			((each isKindOf: Dictionary) and: [ (each at: 'class' ifAbsent: [ nil ]) isKindOf: String ]) ifTrue: [ names add: (each at: 'class') ] ] ].
	renamed := args at: 'renamed' ifAbsent: [ nil ].
	class := self boundClassNamed: aClassName.
	((renamed isKindOf: Dictionary) and: [ class ~~ nil ]) ifTrue: [
		| found |
		found := Behavior methodsUsingInstanceVariables: (renamed keys collect: [ :each | each asSymbol ]) asArray of: class.
		1 to: found size by: 3 do: [ :index | names add: (Behavior nameOf: (Behavior instanceSideOf: (found at: index))) asString ] ].
	^ (names reject: [ :each | each = aClassName ]) asArray sorted
]

{ #category : #'operations - disk' }
ToolSession >> classNameOfAddress: aString [
	"The class name a code operation's class argument names: 'Shape', or 'Shape class' for its class side."
	^ (aString endsWith: ' class') ifTrue: [ aString copyFrom: 1 to: aString size - 6 ] ifFalse: [ aString ]
]

{ #category : #'operations - disk' }
ToolSession >> readOnlyWord [
	"The process that writes the project when this one serves it read-only (ADR-035 K6 (b); slice WS-MV5), as the sources writer has it from the host; nil when this process may write, or without a writer."
	sourcesWriter isNil ifTrue: [ ^ nil ].
	^ [ self askSourcesWriter: #readOnly with: #() ] on: Error do: [ :error | error return: nil ]
]

{ #category : #'operations - disk' }
ToolSession >> pollDiskIfDue [
	"While a tab is connected (ADR-035 K.8: every two seconds; slice WS-MV5): have the sources writer poll the files — a one-way message, which it skips when it polled within its interval —, so that a file changed on disk reaches the views that registered what it holds, as a change of the writer disk. An MCP workspace's session and a writer object of the tests are not asked: the endpoint polls before each call."
	| now |
	(sourcesWriter isKindOf: ActorReference) ifFalse: [ ^ self ].
	self role == #tab ifFalse: [ ^ self ].
	now := SystemClock monotonicMillis.
	(diskPolled notNil and: [ now - diskPolled < SourcesWriter pollIntervalMillis ]) ifTrue: [ ^ self ].
	diskPolled := now.
	[ sourcesWriter send: #pollIfDue ] on: Error do: [ :error | error return: nil ].
	self pushFloorIfChanged
]

{ #category : #'disk changes' }
ToolSession >> pushFloorIfChanged [
	"K.7's take-over as a tab learns it (ADR-035 K.7; slice WS-MV10), after each of its pump's polls: the sources writer's floor — read after the poll it was just sent, so as the poll left it —, and when its writer differs from what this tab was told last (session.attached, or the last push), the push session.floor { readOnly, before, setAside }: readOnly null when this process writes now — the writer before ended and this process took writing over, so the page's banner of read-only goes and its saves are written —, else the process that writes now; before what the tab was told; since the slice's review setAside, where the take-over set aside a session the writer before left without its stop, and no push for a writer that only describes itself anew (SourcesWriter class >> holderOf:). Answers whether it pushed."
	| word aside floorNow |
	(sourcesWriter isNil or: [ connection isNil ]) ifTrue: [ ^ false ].
	word := self readOnlyWord.
	(word isNil or: [ word isKindOf: String ]) ifFalse: [ ^ false ].
	word = floorWord ifTrue: [ ^ false ].
	(word notNil and: [ floorWord notNil and: [ (SourcesWriter holderOf: word) = (SourcesWriter holderOf: floorWord) ] ]) ifTrue: [
		floorWord := word.
		^ false ].
	floorNow := word isNil
		ifTrue: [ [ self askSourcesWriter: #hostFloor with: #() ] on: Error do: [ :error | error return: nil ] ]
		ifFalse: [ nil ].
	aside := (floorNow isArray and: [ floorNow size >= 3 ]) ifTrue: [ floorNow at: 3 ] ifFalse: [ nil ].
	self pushEvent: 'session.floor' data: (Dictionary new
		at: 'readOnly' put: word;
		at: 'before' put: floorWord;
		at: 'setAside' put: aside;
		yourself).
	floorWord := word.
	^ true
]

{ #category : #'operations - disk' }
ToolSession class >> filesSettledAtOnce [
	"How many of the files of a load the sources writer settles in one turn (SourcesWriter >> adoptedFiles:); in between it serves others, and I note how far the load is."
	^ 100
]

{ #category : #'operations - disk' }
ToolSession >> comparedDiskChanges: somePathsOrNil [
	"The files that differ on disk (SourcesWriter >> diskChangesOf:), every one of them compared with the image: a poll compares the first few alone, and the user would be asked about files whose changes nobody knows yet."
	| paths total var left var now |
	paths := somePathsOrNil ifNotNil: [ :each | each asArray asReadOnlyCopy ].
	total := (self askSourcesWriter: #diskChangesOf: with: { paths }) size.
	left := total + 1.
	"Until none is left, or the writer can't get on with them."
	[ now := self askSourcesWriter: #compareNext: with: { paths }.
	now > 0 and: [ now < left ] ] whileTrue: [
		left := now.
		self noteStep: total - left + 1 of: total what: 'files compared' ].
	^ self askSourcesWriter: #divergedAmong: with: { paths }
]

{ #category : #'operations - disk' }
ToolSession >> homesIn: somePairs [
	"The path of each class that { path. target } somePairs define or change, by the class's name."
	| homes |
	homes := Dictionary new.
	somePairs do: [ :pair | | target |
		target := pair at: 2.
		((target at: 2) == #class and: [ (target at: 7) notNil and: [ (homes includesKey: (target at: 3) asString) not ] ]) ifTrue: [ homes at: (target at: 3) asString put: (pair at: 1) ] ].
	^ homes
]

{ #category : #'operations - disk' }
ToolSession >> replyUnanswered: anError id: id [
	"The sources writer failed where it was asked what is on disk. That is no answer: nothing was taken in on the strength of it."
	^ self replyError: id tag: 'unavailable' text: 'the writer of the source files did not say what is on disk, and nothing was taken in: ', (self failureText: anError)
]

{ #category : #'operations - disk' }
ToolSession >> diskChanges: args id: id [
	"code.diskChanges { paths? } (ADR-035 K.8; slice WS-MV5): the files of the sources root that differ from what the image last read or wrote there — those paths names, relative to the root, or every one —, polled now, each { path, hash, targets } with its targets { key, kind, class, side, selector, state, disk, category, image, base } (SourcesWriter >> targetsOfFile:base:disk:), and readOnly. unavailable without a sources writer."
	| paths entries |
	sourcesWriter isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'code.diskChanges reads a sources root (manytalk serve --project or --sources-dir, manytalk mcp --project)' ].
	paths := args at: 'paths' ifAbsent: [ nil ].
	(paths isNil or: [ paths isArray and: [ paths allSatisfy: [ :each | each isKindOf: String ] ] ])
		ifFalse: [ ^ self replyError: id tag: 'badRequest' text: 'paths must be an array of paths relative to the sources root (Shapes/Shape.class.st)' ].
	entries := [ self comparedDiskChanges: paths ] on: Error do: [ :error | ^ self replyUnanswered: error id: id ].
	self reply: id result: (Dictionary new
		at: 'files' put: (entries collect: [ :entry | self describeDiskEntry: entry ]) asArray;
		at: 'readOnly' put: self readOnlyWord;
		yourself)
]

{ #category : #'operations - disk' }
ToolSession >> describeDiskEntry: anEntry [
	"A file that differs on disk as code.diskChanges answers it."
	^ Dictionary new
		at: 'path' put: (anEntry at: 1);
		at: 'hash' put: (anEntry at: 2);
		at: 'targets' put: ((anEntry at: 3) collect: [ :target | self describeDiskTarget: target ]) asArray;
		yourself
]

{ #category : #'operations - disk' }
ToolSession >> describeDiskTarget: aTarget [
	"One target of a file that differs on disk (SourcesWriter >> targetsOfFile:base:disk:) as JSON's object: key, kind (method, class, package, file), class, side, selector, state (disk, both), and the three versions disk, image and base with the disk's category."
	^ Dictionary new
		at: 'key' put: (aTarget at: 1);
		at: 'kind' put: (aTarget at: 2) asString;
		at: 'class' put: (aTarget at: 3);
		at: 'side' put: ((aTarget at: 4) ifNotNil: [ :each | each asString ]);
		at: 'selector' put: ((aTarget at: 5) ifNotNil: [ :each | each asString ]);
		at: 'state' put: (aTarget at: 6) asString;
		at: 'disk' put: (aTarget at: 7);
		at: 'category' put: ((aTarget at: 8) ifNotNil: [ :each | each asString ]);
		at: 'image' put: ((aTarget at: 2) == #file ifTrue: [ nil ] ifFalse: [ aTarget at: 9 ]);
		at: 'base' put: ((aTarget at: 2) == #file ifTrue: [ nil ] ifFalse: [ aTarget at: 10 ]);
		at: 'problem' put: ((aTarget at: 2) == #file ifTrue: [ aTarget at: 9 ] ifFalse: [ nil ]);
		yourself
]

{ #category : #'operations - disk' }
ToolSession >> loadRequestsOf: args id: id [
	"code.loadFromDisk's files as { path. hash or nil. keep } triples, or nil after replying badRequest."
	| files |
	files := args at: 'files' ifAbsent: [ nil ].
	(files isArray and: [ files notEmpty and: [ files allSatisfy: [ :each |
		(each isKindOf: Dictionary)
			and: [ ((each at: 'path' ifAbsent: [ nil ]) isKindOf: String)
			and: [ ((each at: 'hash' ifAbsent: [ nil ]) isNil or: [ (each at: 'hash') isKindOf: String ])
			and: [ | keep | keep := each at: 'keep' ifAbsent: [ #() ]. keep isArray and: [ keep allSatisfy: [ :key | key isKindOf: String ] ] ] ] ] ] ] ])
		ifFalse: [
			self replyError: id tag: 'badRequest' text: 'code.loadFromDisk needs files: [{ path, hash, keep? }], each a file code.diskChanges answered — hash as it answered it (null for a file gone), keep the keys of targets changed in both whose image version stays'.
			^ nil ].
	^ files collect: [ :each | { each at: 'path'. each at: 'hash' ifAbsent: [ nil ]. (each at: 'keep' ifAbsent: [ #() ]) asArray } ]
]

{ #category : #'operations - disk' }
ToolSession >> loadFromDisk: args id: id [
	"code.loadFromDisk { files: [{ path, hash, keep? }] } (ADR-035 K.8; slice WS-MV5): take into the image what changed on disk in those files, as the caller saw them — the page's Load from disk…, the MCP endpoint's adopt_changes once the user approved —: each file polled again, one whose hash is no longer the one named answered changedAgain with nothing taken, one that differs no more inSync; every other target's disk version applied through PackageManager under the writer disk and my rules (B.5's refusals) — since slice WS-K45 a package's record first (adoptPackage:path:application:: its package.st's requirements and comment, a redefinition), then classes defined or changed, then the methods saved, then those removed (not one this load saves in another file), then the classes removed — a class file moved to another package directory one change, its class and the methods its file holds where it went kept (movesIn:) —, but those keep names, changed in both, whose image versions stay and are written over the file; nothing is written for what is taken in, since the files hold it. Then the writer takes each file as its base again (SourcesWriter >> adopted:hash:keep:). Answers { files: [{ path, state }], refused: [{ path, target, text }], remaining: [{ path, targets }], written, warnings }; state adopted, inSync, changedAgain or remaining — since slice WS-K45b returned for a file back at its base on its own since it differed (SourcesWriter >> returnedOf:), inSync then one that differs no more otherwise. In a process that serves the project read-only nothing can be written, so keep is refused there."
	| requested headers check readOnly entries states insync var toApply homes questions ordered take refused saved moved taken written warnings remaining settled var step gone twice files |
	sourcesWriter isNil ifTrue: [ ^ self replyError: id tag: 'unavailable' text: 'code.loadFromDisk takes files in from a sources root (manytalk serve --project or --sources-dir, manytalk mcp --project)' ].
	requested := self loadRequestsOf: args id: id.
	requested isNil ifTrue: [ ^ self ].
	headers := DiskHeaders saidBy: args.
	check := args at: 'check' ifAbsent: [ false ].
	(headers notNil and: [ check == true or: [ check == false ] ]) ifFalse: [
		^ self replyError: id tag: 'badRequest' text: 'code.loadFromDisk takes renamed, { class: { old: new } }, removed, { class: { name: count } }, and check, true or false' ].
	readOnly := self readOnlyWord.
	(readOnly notNil and: [ requested anySatisfy: [ :each | (each at: 3) notEmpty ] ]) ifTrue: [
		^ self replyError: id tag: 'readOnly' text: 'this process serves the project read-only (', readOnly, ' writes it): it writes no file, so no target can keep the image''s version over the file — take the changes in without keep' ].
	entries := Dictionary new.
	([ self comparedDiskChanges: (requested collect: [ :each | each at: 1 ]) ] on: Error do: [ :error | ^ self replyUnanswered: error id: id ])
		do: [ :each | entries at: (each at: 1) put: each ].
	states := Dictionary new.
	toApply := OrderedCollection new.
	requested do: [ :each | | entry |
		entry := entries at: (each at: 1) ifAbsent: [ nil ].
		entry isNil
			ifTrue: [ states at: (each at: 1) put: 'inSync' ]
			ifFalse: [
				(entry at: 2) = (each at: 2)
					ifFalse: [ states at: (each at: 1) put: 'changedAgain' ]
					ifTrue: [
						(entry at: 3) do: [ :target |
							((each at: 3) includes: (target at: 1)) ifFalse: [ toApply add: { each at: 1. target } ] ] ] ] ].
	"The review of slice WS-K45b (2): a file back at its base on its own since the caller saw it differ is returned, apart from one that never differed or whose differences the image caught up with (inSync)."
	insync := (states keys select: [ :path | (states at: path) = 'inSync' ]) asArray.
	insync isEmpty ifFalse: [
		([ self askSourcesWriter: #returnedOf: with: { insync asReadOnlyCopy } ] on: Error do: [ :error | error return: #() ])
			do: [ :path | states at: path put: 'returned' ] ].
	refused := OrderedCollection new.
	saved := Set new.
	moved := [ self movesIn: toApply ] on: Error do: [ :error | ^ self replyUnanswered: error id: id ].
	twice := OrderedCollection new.
	files := [ self classFilesAmong: toApply ] on: Error do: [ :error | ^ self replyUnanswered: error id: id ].
	toApply := toApply reject: [ :pair | | text |
		text := self textOfTwoFilesOf: (pair at: 2) in: files.
		text isNil ifFalse: [ twice add: (Dictionary new at: 'path' put: (pair at: 1); at: 'target' put: ((pair at: 2) at: 1); at: 'text' put: text; yourself) ].
		text notNil ].
	taken := Dictionary new.
	homes := self homesIn: toApply.
	headers judging: [ :pair | self problemOfMethod: (pair at: 2) path: (pair at: 1) among: homes ].
	headers targets: (toApply reject: [ :pair | self isRemovalKeptBy: moved of: (pair at: 2) in: (pair at: 1) ]).
	(states isEmpty and: [ headers strangers notEmpty ]) ifTrue: [
		^ self replyError: id tag: 'badRequest' text: 'renamed and removed name classes whose headers are taken in here, and no file has the one of ', (headers strangers inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, ', ', each ] ]) ].
	questions := headers questions.
	questions isEmpty ifFalse: [ ^ self replyQuestions: questions id: id ].
	(self refusesNewNames: headers newNames taking: (requested collect: [ :each | each at: 1 ]) except: states id: id) ifTrue: [ ^ self ].
	check ifTrue: [
		| judged |
		judged := self problemsAmong: (toApply reject: [ :pair | self isRemovalKeptBy: moved of: (pair at: 2) in: (pair at: 1) ]) headers: headers.
		^ self reply: id result: (Dictionary new at: 'plans' put: (headers plans collect: [ :each |
			Dictionary new at: 'path' put: (each at: 1); at: 'class' put: (each at: 2); at: 'text' put: (each at: 3); at: 'taken' put: (each at: 4);
				at: 'removed' put: ((each at: 5) collect: [ :pair | Dictionary new at: 'name' put: (pair at: 1) asString; at: 'objects' put: (pair at: 2); yourself ]) asArray;
				yourself ]) asArray;
			at: 'refused' put: twice asArray, ((judged at: 1) collect: [ :each | Dictionary new at: 'path' put: (each at: 1); at: 'target' put: (each at: 2); at: 'text' put: (each at: 3); yourself ]) asArray;
			at: 'left' put: (self extensionsLeftBy: (self classesGoneIn: toApply moves: moved) in: files);
			at: 'open' put: ((judged at: 2) collect: [ :each | Dictionary new at: 'path' put: (each at: 1); at: 'target' put: (each at: 2); yourself ]) asArray;
			at: 'moved' put: (self removalsKeptOf: toApply moves: moved judged: judged);
			yourself) ].
	gone := self classesGoneIn: toApply moves: moved.
	step := 0.
	take := [ :pair | | target var text |
		target := pair at: 2.
		step := step + 1.
		self noteStep: step of: toApply size what: 'changes'.
		(self isRemovalKeptBy: moved of: target in: (pair at: 1)) ifTrue: [
			(taken at: (pair at: 1) ifAbsentPut: [ OrderedCollection new ]) add: (target at: 1) ].
		((self isRemovalKeptBy: moved of: target in: (pair at: 1))
			or: [ (target at: 2) == #method and: [ ((target at: 7) isNil and: [ saved includes: (self methodKeyOf: target) ]) or: [ (headers hasTaken: target) or: [ (target at: 7) isNil and: [ gone includes: (target at: 3) ] ] ] ] ]) ifFalse: [
			text := self writing: 'disk' during: [ self adoptTarget: target path: (pair at: 1) headers: headers ].
			text isNil
				ifTrue: [
					"The image has it from this version of the file, whatever form it is written in."
					(taken at: (pair at: 1) ifAbsentPut: [ OrderedCollection new ]) add: (target at: 1).
					((target at: 2) == #method and: [ (target at: 7) notNil ]) ifTrue: [ saved add: (self methodKeyOf: target) ] ]
				ifFalse: [ refused add: (Dictionary new at: 'path' put: (pair at: 1); at: 'target' put: (target at: 1); at: 'text' put: text; yourself) ] ] ].
	"The packages and the headers, those of them that were refused again once others are in, then the rest."
	ordered := self orderedForLoad: toApply.
	ordered do: [ :pair | (self isPackageOrHeader: (pair at: 2)) ifTrue: [ take value: pair ] ].
	self retry: #package in: ordered refused: refused headers: headers.
	self retry: #class in: ordered refused: refused headers: headers.
	[ :out | ordered do: [ :pair |
		((self isPackageOrHeader: (pair at: 2)) and: [ (out includes: { pair at: 1. (pair at: 2) at: 1 }) not ]) ifTrue: [
			(taken at: (pair at: 1) ifAbsentPut: [ OrderedCollection new ]) add: ((pair at: 2) at: 1) ] ] ]
		value: (refused collect: [ :each | { each at: 'path'. each at: 'target' } ]) asSet.
	ordered do: [ :pair | (self isPackageOrHeader: (pair at: 2)) ifFalse: [ take value: pair ] ].
	written := OrderedCollection new.
	warnings := OrderedCollection new.
	warnings addAll: (self wrongPackagesIn: toApply taken: taken).
	warnings addAll: (self extensionsLeftBy: (gone select: [ :name | (self boundClassNamed: name) == nil ]) in: files).
	remaining := OrderedCollection new.
	settled := (requested reject: [ :each | states includesKey: (each at: 1) ]) asArray.
	1 to: settled size by: self class filesSettledAtOnce do: [ :start | | portion |
		self noteStep: start of: settled size what: 'files'.
		portion := settled copyFrom: start to: (start + self class filesSettledAtOnce - 1 min: settled size).
		([ self askSourcesWriter: #adoptedFiles: with: { (portion collect: [ :each |
			{ each at: 1. each at: 2. (each at: 3) asArray asReadOnlyCopy. (taken at: (each at: 1) ifAbsent: [ #() ]) asArray asReadOnlyCopy } asReadOnlyCopy ]) asArray asReadOnlyCopy } ]
			on: Error
			do: [ :error |
				warnings add: 'the image has the changes, and files still count as different, for the writer of the source files did not answer: ', (self failureText: error).
				error return: (portion collect: [ :each | { #remaining. #(). #(). #() } ]) ])
				with: portion
				do: [ :report :each |
					states at: (each at: 1) put: (report at: 1) asString.
					written addAll: (report at: 2).
					warnings addAll: (report at: 3).
					(report at: 4) isEmpty ifFalse: [
						remaining add: (Dictionary new at: 'path' put: (each at: 1); at: 'targets' put: (report at: 4) asArray; yourself) ] ] ].
	headers results do: [ :result | | report |
		report := self writeNewNamesOf: result.
		(report at: 'written' ifAbsent: [ #() ]) do: [ :path | (written includes: path) ifFalse: [ written add: path ] ].
		warnings addAll: (report at: 'warnings' ifAbsent: [ #() ]) ].
	self reply: id result: (Dictionary new
		at: 'reports' put: (headers results collect: [ :result | Dictionary new at: 'class' put: result className asString; at: 'text' put: result report; yourself ]) asArray;
		at: 'files' put: (requested collect: [ :each | Dictionary new at: 'path' put: (each at: 1); at: 'state' put: (states at: (each at: 1)); yourself ]) asArray;
		at: 'refused' put: twice asArray, refused asArray;
		at: 'remaining' put: remaining asArray;
		at: 'written' put: written asArray;
		at: 'warnings' put: warnings asArray;
		yourself)
]

{ #category : #'operations - disk' }
ToolSession >> isPackageOrHeader: aTarget [
	"Whether aTarget is a package's record or a class's header that a file has."
	^ (aTarget at: 2) == #package or: [ (aTarget at: 2) == #class and: [ (aTarget at: 7) notNil ] ]
]

{ #category : #'operations - disk' }
ToolSession >> replyQuestions: someQuestions id: id [
	"refused { questions }: a header among the files takes values from objects that exist, or has a new instance variable where another one is missing, and the request doesn't say what somebody wants (DiskHeaders >> questions). Nothing of any file was taken in. Each question { path, class, text, changes }, changes as describeChanges: has it, or null where the request itself is at fault."
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'refused';
		at: 'text' put: (someQuestions inject: '' into: [ :all :each | all isEmpty ifTrue: [ each at: 3 ] ifFalse: [ all, '. ', (each at: 3) ] ]), '. Nothing was taken in';
		at: 'reason' put: nil;
		at: 'properties' put: #();
		at: 'questions' put: (someQuestions collect: [ :each |
			Dictionary new
				at: 'path' put: (each at: 1);
				at: 'class' put: (each at: 2);
				at: 'text' put: (each at: 3);
				at: 'changes' put: ((each at: 4) ifNotNil: [ :changes | self describeChanges: changes ]);
				yourself ]) asArray;
		yourself)
]

{ #category : #'operations - disk' }
ToolSession >> writeNewNamesOf: aCodeChangeResult [
	"The files of the methods into which a variable's new name came by itself when its class's header was taken in: they have the old one still, and no image could be built from them. Once the files themselves are taken in (SourcesWriter >> adopted:hash:keep:taken:), so that this writes over the version that was read. The report { written, warnings }."
	| report |
	report := Dictionary new.
	aCodeChangeResult changes methods isEmpty ifFalse: [
		self askSourcesWriter: #writeNewNames: with: { (aCodeChangeResult changes methods collect: [ :each | each asArray asReadOnlyCopy ]) asArray asReadOnlyCopy } into: report ].
	self journalFilesOfResult: report change: aCodeChangeResult.
	^ report
]

{ #category : #'operations - disk' }
ToolSession >> refusesNewNames: someMethods taking: somePaths except: states id: id [
	"Whether the files at somePaths, but those that states has an answer for already, can't be taken in as they are, and say so: a method among someMethods would get a variable's new name by itself, and a file of its class differs on disk and isn't taken in with them. The new name couldn't be written there, the method would keep the old one in the file without differing from what the image read, and no image could be built from the files. A save is refused conflict for the same reason (refusesChange:args:id:)."
	| files taken |
	someMethods isEmpty ifTrue: [ ^ false ].
	taken := somePaths reject: [ :path | states includesKey: path ].
	files := ((someMethods collect: [ :each | (each at: 1) asString ]) asSet asArray sorted collect: [ :name | | refusal |
		refusal := self askSourcesWriter: #refusalForTargets: with: { { { #class. name } asReadOnlyCopy } asReadOnlyCopy }.
		(refusal isNil or: [ (refusal at: 1) ~~ #conflict ]) ifTrue: [ #() ] ifFalse: [ (refusal at: 2) reject: [ :path | taken includes: path ] ] ]) inject: #() into: [ :all :each | all, each asArray ].
	files isEmpty ifTrue: [ ^ false ].
	self replyError: id details: (Dictionary new
		at: 'tag' put: 'conflict';
		at: 'text' put: 'a variable''s new name has to come into ', (VariableChanges textOfMethods: someMethods), ' as well, and ', (VariableChanges textOf: files), (files size = 1 ifTrue: [ ' has' ] ifFalse: [ ' have' ]), ' other changes on disk that are not taken in. Take ', (files size = 1 ifTrue: [ 'that file' ] ifFalse: [ 'those files' ]), ' in together with this. Nothing was taken in';
		at: 'files' put: files;
		yourself).
	^ true
]

{ #category : #'operations - disk' }
ToolSession >> retry: aKind in: somePairs refused: someRefusals headers: headers [
	"The review of slice WS-K45 (1): the package.st files of one load are taken in one by one, each redefinition checked against the registry of its moment, so that two files whose requirements turn round — A no longer requiring B, B now requiring A — find a cycle the files do not have when A's comes first. A refused package's record (aKind #package) is therefore tried again once the others were taken in, round after round while a round takes one in; what is still refused stays in someRefusals with its last sentence. A record the manager refused for another reason — an unknown requirement — is refused again, nothing changed. So is a class's header (#class): a variable that moves to a class above or below clashes as long as the other header has it, and a method that comes along may use a class of a later file."
	| refused var pending var progress |
	refused := (someRefusals collect: [ :each | { each at: 'path'. each at: 'target' } ]) asSet.
	pending := somePairs select: [ :pair | ((pair at: 2) at: 2) == aKind and: [ refused includes: { pair at: 1. (pair at: 2) at: 1 } ] ].
	progress := true.
	[ progress and: [ pending notEmpty ] ] whileTrue: [ | var still |
		progress := false.
		still := OrderedCollection new.
		pending do: [ :pair | | text entry |
			text := self writing: 'disk' during: [ self adoptTarget: (pair at: 2) path: (pair at: 1) headers: headers ].
			entry := someRefusals detect: [ :each | (each at: 'path') = (pair at: 1) and: [ (each at: 'target') = ((pair at: 2) at: 1) ] ].
			text isNil
				ifTrue: [
					someRefusals remove: entry.
					progress := true ]
				ifFalse: [
					entry at: 'text' put: text.
					still add: pair ] ].
		pending := still ]
]

{ #category : #'operations - disk' }
ToolSession >> orderedForLoad: somePairs [
	"{ path. target } pairs in the order code.loadFromDisk applies them: since slice WS-K45 the packages' records first, then classes defined or changed, methods saved, methods removed, classes removed, then the rest (refused)."
	| rank |
	rank := [ :target | | kind |
		kind := target at: 2.
		kind == #package ifTrue: [ 0 ] ifFalse: [
			(kind == #class and: [ (target at: 7) notNil ]) ifTrue: [ 1 ] ifFalse: [
				(kind == #method and: [ (target at: 7) notNil ]) ifTrue: [ 2 ] ifFalse: [
					kind == #method ifTrue: [ 3 ] ifFalse: [
						kind == #class ifTrue: [ 4 ] ifFalse: [ 5 ] ] ] ] ] ].
	^ (0 to: 5) inject: OrderedCollection new into: [ :all :each | | var those |
		those := somePairs select: [ :pair | (rank value: (pair at: 2)) = each ].
		"A class that has subclasses can't be removed, so those that go too go first."
		each = 4 ifTrue: [ | depths |
			depths := Dictionary new.
			those do: [ :pair | depths at: ((pair at: 2) at: 3) put: (self depthOfClassNamed: ((pair at: 2) at: 3)) ].
			those := those asArray sorted: [ :a :b | (depths at: ((a at: 2) at: 3)) >= (depths at: ((b at: 2) at: 3)) ] ].
		all addAll: those; yourself ]
]

{ #category : #'operations - disk' }
ToolSession >> depthOfClassNamed: aName [
	"How many classes the class that has the name aName inherits from, 0 for none of that name."
	| var class var depth |
	class := self boundClassNamed: aName.
	depth := 0.
	[ class == nil ] whileFalse: [
		depth := depth + 1.
		class := Behavior superclassOf: class ].
	^ depth
]

{ #category : #'operations - disk' }
ToolSession >> classFilesAmong: somePairs [
	"The name of each class that the targets among somePairs, { path. target } each, belong to -> the paths of its files on disk, of itself and of its extensions, in the folders of whatever package (SourcesWriter >> filesOfClasses:)."
	| names files |
	names := Set new.
	somePairs do: [ :pair | | target |
		target := pair at: 2.
		((target at: 2) == #class or: [ (target at: 2) == #method ]) ifTrue: [ names add: (target at: 3) asString ] ].
	files := Dictionary new.
	names isEmpty ifTrue: [ ^ files ].
	(self askSourcesWriter: #filesOfClasses: with: { names asArray asReadOnlyCopy }) do: [ :each | files at: (each at: 1) put: (each at: 2) ].
	^ files
]

{ #category : #'operations - disk' }
ToolSession >> textOfTwoFilesOf: aTarget in: someFiles [
	"Why nothing of aTarget's class comes in, where it has more than one file by someFiles (classFilesAmong:), or nil. No build takes the project then, and nobody can tell which of them counts: with the methods of one and the class of the other the image would be as no file has it."
	| paths |
	((aTarget at: 2) == #class or: [ (aTarget at: 2) == #method ]) ifFalse: [ ^ nil ].
	paths := (someFiles at: (aTarget at: 3) asString ifAbsent: [ #() ]) select: [ :path | path endsWith: '.class.st' ].
	paths size < 2 ifTrue: [ ^ nil ].
	^ (paths inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all, ' and ', each ] ]), ' have the class ', (aTarget at: 3) asString, ', and no build takes it from two files: nothing of it comes in until one of them is deleted'
]

{ #category : #'operations - disk' }
ToolSession >> extensionsLeftBy: someNames in: someFiles [
	"A sentence for each file that extends a class of someNames, which go with their files gone, and is on disk still."
	| found |
	found := OrderedCollection new.
	(someNames collect: [ :each | each asString ]) asArray sorted do: [ :name |
		(someFiles at: name ifAbsent: [ #() ]) do: [ :path |
			(path endsWith: '.extension.st') ifTrue: [ found add: path, ' extends ', name, ', whose file is gone: no build takes the project until it is deleted too' ] ] ].
	^ found asArray
]

{ #category : #'operations - disk' }
ToolSession >> classesGoneIn: somePairs moves: someMoves [
	"The names of the classes that somePairs remove, with their files gone and not moved: their methods go with them, in one change each, and stay with a class that can't go."
	^ ((somePairs select: [ :pair |
		((pair at: 2) at: 2) == #class and: [ ((pair at: 2) at: 7) isNil and: [ (self isRemovalKeptBy: someMoves of: (pair at: 2) in: (pair at: 1)) not ] ] ])
			collect: [ :pair | (pair at: 2) at: 3 ]) asSet
]

{ #category : #'operations - disk' }
ToolSession >> methodKeyOf: aTarget [
	"A method target's class, side and selector as one String, a Set's element: 'Shape instance area'."
	^ (aTarget at: 3) asString, ' ', (aTarget at: 4) asString, ' ', (aTarget at: 5) asString
]

{ #category : #'operations - disk' }
ToolSession >> movesIn: somePairs [
	"The classes whose file went from one path and is on disk at another — a class file moved to another package directory (git mv; the review of slice WS-MV5, m2) —, a Dictionary from the class's name to { the path it left. the keys of the methods its file holds now }: a move is one change, the class and those methods kept rather than removed with the file it left."
	| moves gone |
	moves := Dictionary new.
	gone := (somePairs select: [ :pair | ((pair at: 2) at: 2) == #class and: [ ((pair at: 2) at: 7) isNil ] ]) collect: [ :pair | { (pair at: 2) at: 3. pair at: 1 } asReadOnlyCopy ].
	gone isEmpty ifTrue: [ ^ moves ].
	(self askSourcesWriter: #classFilesOf: with: { gone asArray asReadOnlyCopy }) do: [ :each |
		moves at: (each at: 1) put: { each at: 2. (each at: 3) asSet } ].
	^ moves
]

{ #category : #'operations - disk' }
ToolSession >> definition: aString of: aClassOrNil in: aPackageName [
	"The header aString of the class's file in the folder of aPackageName, as PackageManager takes it: the builder goes by the folder, so #package names it where the header names another one, or where aClassOrNil is in another package. A class whose file went to another folder would stay in its package otherwise, and its next save would write a second file into the folder that it left."
	| named old |
	named := (ClassDefinitionReader read: aString) extraAt: #package.
	old := aClassOrNil == nil ifTrue: [ nil ] ifFalse: [ Behavior packageOf: aClassOrNil ].
	((named isNil or: [ named asString = aPackageName ]) and: [ old isNil or: [ old asString = aPackageName ] ]) ifTrue: [ ^ aString ].
	^ ClassDefinitionReader header: aString inPackage: aPackageName
]

{ #category : #'operations - disk' }
ToolSession >> wrongPackagesIn: somePairs taken: someTaken [
	"A sentence for each class header among somePairs that was taken in and names another package than its folder's."
	| found |
	found := OrderedCollection new.
	somePairs do: [ :pair | | target |
		target := pair at: 2.
		((target at: 2) == #class and: [ (target at: 7) notNil and: [ (someTaken at: (pair at: 1) ifAbsent: [ #() ]) includes: (target at: 1) ] ]) ifTrue: [ | named |
			named := [ (ClassDefinitionReader read: (target at: 7)) extraAt: #package ] on: Error do: [ :error | error return: nil ].
			(named isNil or: [ named asString = (self packageOfFile: (pair at: 1)) ]) ifFalse: [
				found add: (pair at: 1), ' says #package : ', named printString, ', and the class is in ', (self packageOfFile: (pair at: 1)), ' all the same, for the folder counts, in a build too. The next save of the class puts #package right' ] ] ].
	^ found asArray
]

{ #category : #'operations - disk' }
ToolSession >> removalsKeptOf: somePairs moves: someMoves judged: aJudgement [
	"Which of somePairs, { path. target } each, are gone from their file and stay in the image, since another file has them now: { path, target } each. A method that came into another file counts only where aJudgement (problemsAmong:headers:) neither refuses it nor leaves it open, since it goes if that one doesn't come in."
	| doubtful arriving |
	doubtful := (((aJudgement at: 1), (aJudgement at: 2)) collect: [ :each | { each at: 1. each at: 2 } ]) asSet.
	arriving := Set new.
	somePairs do: [ :pair | | target |
		target := pair at: 2.
		((target at: 2) == #method and: [ (target at: 7) notNil and: [ (doubtful includes: { pair at: 1. target at: 1 }) not ] ]) ifTrue: [ arriving add: (self methodKeyOf: target) ] ].
	^ ((somePairs select: [ :pair | | target |
		target := pair at: 2.
		(self isRemovalKeptBy: someMoves of: target in: (pair at: 1))
			or: [ (target at: 2) == #method and: [ (target at: 7) isNil and: [ arriving includes: (self methodKeyOf: target) ] ] ] ])
		collect: [ :pair | Dictionary new at: 'path' put: (pair at: 1); at: 'target' put: ((pair at: 2) at: 1); yourself ]) asArray
]

{ #category : #'operations - disk' }
ToolSession >> isRemovalKeptBy: someMoves of: aTarget in: aPath [
	"Whether a removal on disk of aTarget, found in aPath, is no removal but a move (movesIn:): the class's removal, and the removal of a method its file holds where it went."
	| move |
	(aTarget at: 7) isNil ifFalse: [ ^ false ].
	move := someMoves at: (aTarget at: 3) ifAbsent: [ ^ false ].
	(move at: 1) = aPath ifFalse: [ ^ false ].
	(aTarget at: 2) == #class ifTrue: [ ^ true ].
	^ (aTarget at: 2) == #method and: [ (move at: 2) includes: (aTarget at: 4) asString, ' ', (aTarget at: 5) asString ]
]

{ #category : #'operations - disk' }
ToolSession >> adoptTarget: aTarget path: aPath headers: headers [
	"Apply one target's disk version (code.loadFromDisk): nil when it was taken in, else the sentence why not. A file the poll could not read is not taken in; since slice WS-K45 a package's record is, as a redefinition (adoptPackage:path:application:)."
	| kind application outcome |
	kind := aTarget at: 2.
	(kind == #file and: [ (aTarget at: 9) notNil ]) ifTrue: [ ^ 'no build takes this file: ', (aTarget at: 9), '. Mend that, and load it again: until then the rest of the file waits too, and nothing of it is taken in' ].
	kind == #file ifTrue: [ ^ 'the file is past a poll''s limit or does not read as Tonel text: restart from the files (Reconnect, or start the server again) to take it in' ].
	application := self applicationPackages.
	outcome := kind == #class
		ifTrue: [ self adoptClass: aTarget path: aPath headers: headers ]
		ifFalse: [
			kind == #package
				ifTrue: [ self adoptPackage: aTarget path: aPath application: application ]
				ifFalse: [ self adoptMethod: aTarget path: aPath ] ].
	outcome isNil ifTrue: [ ^ nil ].
	outcome isString ifTrue: [ ^ outcome ].
	outcome isRefusal ifTrue: [ ^ outcome tag asString, ': ', (outcome text ifNil: [ 'refused' ]) asString ].
	kind == #class ifTrue: [ headers took: (aTarget at: 3) result: outcome ].
	"Of a header that gives objects other variables the files follow (writeNewNamesOf:)."
	(outcome kind == #noChange or: [ kind == #class and: [ outcome changes notNil ] ]) ifFalse: [ self journalFilesOf: #() change: outcome ].
	^ nil
]

{ #category : #'operations - disk' }
ToolSession >> adoptMethod: aTarget path: aPath [
	"A method's disk version applied: saved with its source and category on disk, or removed when the disk has none; nil when there is nothing to do, a sentence when it is refused before the manager (problemOfMethod:path:among:), else the manager's outcome."
	| class behavior selector source |
	(self problemOfMethod: aTarget path: aPath among: Dictionary new) ifNotNil: [ :text | ^ text ].
	class := self boundClassNamed: (aTarget at: 3).
	class == nil ifTrue: [ ^ nil ].
	source := aTarget at: 7.
	behavior := (aTarget at: 4) == #class ifTrue: [ (Behavior classOf: class) ] ifFalse: [ class ].
	selector := (aTarget at: 5) asSymbol.
	source isNil ifTrue: [
		(Behavior methodOf: behavior at: selector) isNil ifTrue: [ ^ nil ].
		^ [ self applyCodeChange: (MethodRemoval behavior: behavior selector: selector) ] on: Error do: [ :e | e return: (self failureText: e) ] ].
	^ [ self applyCodeChange: (MethodSave behavior: behavior source: source category: (aTarget at: 8) epoch: nil) ] on: Error do: [ :e | e return: (self failureText: e) ]
]

{ #category : #'operations - disk' }
ToolSession >> problemOfMethod: aTarget path: aPath among: someHomes [
	"Why the disk's version of the method aTarget, in the file aPath, is not taken in, a sentence, or nil: its class is not in the image, nor among those that are taken in with it, someHomes (homesIn:); its category does not name the package in whose directory the file is, as the builder has it; or it is the kernel's (B.5). Changes nothing: code.loadFromDisk asks before it takes anything in, and for its check, so that nobody is asked about what stays out."
	| class behavior selector var home |
	class := self boundClassNamed: (aTarget at: 3).
	selector := (aTarget at: 5) asSymbol.
	class == nil ifTrue: [
		(aTarget at: 7) isNil ifTrue: [ ^ nil ].
		home := someHomes at: (aTarget at: 3) asString ifAbsent: [ nil ].
		home isNil ifTrue: [ ^ 'no class named ', (aTarget at: 3), ' in the image: take its class file in first' ].
		^ self categoryProblemOf: aTarget path: aPath owner: (self packageOfFile: home) ].
	behavior := (aTarget at: 4) == #class ifTrue: [ (Behavior classOf: class) ] ifFalse: [ class ].
	(aTarget at: 7) isNil ifTrue: [
		^ self applicationPackages ifNotNil: [ :application | self kernelRefusalOfRemoving: { selector asString } from: behavior application: application ] ].
	"A class of no package is in no file."
	(Behavior packageOf: behavior) isNil ifFalse: [
		(self categoryProblemOf: aTarget path: aPath owner: (Behavior packageOf: behavior)) ifNotNil: [ :text | ^ text ] ].
	^ self applicationPackages ifNotNil: [ :application | self kernelRefusalOfMethod: selector in: behavior category: (aTarget at: 8) application: application ]
]

{ #category : #'operations - disk' }
ToolSession >> problemsAmong: somePairs headers: headers [
	"What shows already of the targets among somePairs, { path. target } each, before code.loadFromDisk takes anything in: { those that it would not take in. those of which nobody can tell }, { path. key. sentence or nil } each. Not taken in are a method for its problem (problemOfMethod:path:among:), a class that is the kernel's or whose superclass is nowhere, a header that is refused by itself, and a method that does not compile, where no class and no package comes in too on which it could hang. Where one does, whether a method compiles shows only then, and so it is with a class that is new, or one of several. What a header does to objects is headers plans'."
	| ordered open found homes |
	homes := self homesIn: somePairs.
	ordered := somePairs select: [ :pair | self isPackageOrHeader: (pair at: 2) ].
	found := OrderedCollection new.
	open := OrderedCollection new.
	somePairs do: [ :pair |
		| target text |
		target := pair at: 2.
		text := (target at: 2) == #method
			ifTrue: [ (self problemOfMethod: target path: (pair at: 1) among: homes) ifNil: [ ordered isEmpty ifTrue: [ self compileProblemOf: target ] ifFalse: [ nil ] ] ]
			ifFalse: [ (target at: 2) == #class
				ifTrue: [ (self problemOfClass: target path: (pair at: 1) among: homes) ifNil: [ ordered size = 1 ifTrue: [ headers refusalOfItself: (target at: 3) ] ifFalse: [ nil ] ] ]
				ifFalse: [ nil ] ].
		text isNil
			ifTrue: [
				((target at: 7) notNil and: [
					(target at: 2) == #method
						ifTrue: [ ordered notEmpty ]
						ifFalse: [ (target at: 2) == #class and: [ headers isOpen: (target at: 3) among: ordered size ] ] ]) ifTrue: [ open add: { pair at: 1. target at: 1. nil } ] ]
			ifFalse: [ found add: { pair at: 1. target at: 1. text } ] ].
	^ { found asArray. open asArray }
]

{ #category : #'operations - disk' }
ToolSession >> problemOfClass: aTarget path: aPath among: someHomes [
	"Why the class header aTarget of the file aPath is not taken in, or nil: it is the kernel's (kernelRefusalOfClassTarget:path:), or a new class whose superclass is neither in the image nor in one of the files."
	| definition superclass |
	(self kernelRefusalOfClassTarget: aTarget path: aPath) ifNotNil: [ :text | ^ text ].
	((aTarget at: 7) isNil or: [ (self boundClassNamed: (aTarget at: 3)) ~~ nil ]) ifTrue: [ ^ nil ].
	definition := [ ClassDefinitionReader read: ((SourcesWriter commentAndDefinitionOf: (aTarget at: 7)) at: 2) ] on: Error do: [ :error | ^ self failureText: error ].
	superclass := definition superclassName.
	(superclass isNil or: [ (self boundClassNamed: superclass asString) ~~ nil or: [ someHomes includesKey: superclass asString ] ]) ifTrue: [ ^ nil ].
	^ 'no class named ', superclass asString, ' to define ', (aTarget at: 3), ' under'
]

{ #category : #'operations - disk' }
ToolSession >> compileProblemOf: aTarget [
	"Why the disk's version of the method aTarget does not compile in the class as it is, or nil; nothing is installed."
	| class |
	class := self boundClassNamed: (aTarget at: 3).
	(class == nil or: [ (aTarget at: 7) isNil ]) ifTrue: [ ^ nil ].
	^ [ Compiler compile: (aTarget at: 7) in: ((aTarget at: 4) == #class ifTrue: [ Behavior classOf: class ] ifFalse: [ class ]) classified: nil. nil ]
		on: Error
		do: [ :error | error return: (self failureText: error) ]
]

{ #category : #'operations - disk' }
ToolSession >> kernelRefusalOfClassTarget: aTarget path: aPath [
	"Under a project (B.5): why the class header aTarget of the file aPath is not taken in, a class of the kernel's packages removed, defined or changed; or nil."
	| bound application |
	application := self applicationPackages.
	application isNil ifTrue: [ ^ nil ].
	bound := self boundClassNamed: (aTarget at: 3).
	bound == nil ifTrue: [
		^ (aTarget at: 7) isNil ifTrue: [ nil ] ifFalse: [ self kernelRefusalOfPackage: (aPath copyFrom: 1 to: (aPath indexOf: $/) - 1) change: 'defining ', (aTarget at: 3) application: application ] ].
	^ self kernelRefusalOfPackage: (Behavior packageOf: bound) change: ((aTarget at: 7) isNil ifTrue: [ 'removing ' ] ifFalse: [ 'changing the header of ' ]), (aTarget at: 3) application: application
]

{ #category : #'operations - disk' }
ToolSession >> categoryProblemOf: aTarget path: aPath owner: aPackageName [
	"Why the category of the method aTarget in the file aPath, <Package>/<Class>.class.st or .extension.st, does not name that package, or nil (Package class >> problemOfCategory:ofMethod:in:onClassOf:known:), aPackageName being the class's. A class file says itself that the class is of its package, also where it has been moved there (git mv) and the image has the class under the old one."
	| names package |
	names := PackageManager packageNames.
	package := self packageOfFile: aPath.
	^ Package
		problemOfCategory: (aTarget at: 8)
		ofMethod: (aTarget at: 3) , ((aTarget at: 4) == #class ifTrue: [ ' class >> ' ] ifFalse: [ ' >> ' ]) , (aTarget at: 5) asString
		in: package
		onClassOf: ((aPath endsWith: '.class.st') ifTrue: [ package ] ifFalse: [ aPackageName ])
		known: [ :name | names anySatisfy: [ :each | each asString = name ] ]
]

{ #category : #'operations - disk' }
ToolSession >> packageOfFile: aPath [
	"The package of the file aPath: its folder's name, and where that is no package of the image, the name that the folder's package.st has, as the builder goes by it."
	| folder |
	folder := aPath copyFrom: 1 to: (aPath indexOf: $/) - 1.
	(PackageManager includesPackage: folder asSymbol) ifTrue: [ ^ folder ].
	^ ([ self askSourcesWriter: #packageInFolder: with: { folder } ] on: Error do: [ :error | error return: nil ]) ifNil: [ folder ]
]

{ #category : #'operations - disk' }
ToolSession >> adoptClass: aTarget path: aPath headers: headers [
	"A class header's disk version applied: a class removed on disk removed, a new one defined into the file's package with no method (its methods are targets of their own), an existing one's header changed in place (a ClassUpdate, refused when it needs a new version), which brings the files' versions of the methods that use an instance variable it leaves out or calls something else (headers, a DiskHeaders; those that the files no longer have are removed before); nil when there is nothing to do, a sentence when it is refused before the manager, else the manager's outcome."
	| name header bound package parts definition comment outcome |
	name := aTarget at: 3.
	header := aTarget at: 7.
	bound := self boundClassNamed: name.
	package := self packageOfFile: aPath.
	(self kernelRefusalOfClassTarget: aTarget path: aPath) ifNotNil: [ :text | ^ text ].
	header isNil ifTrue: [
		bound == nil ifTrue: [ ^ nil ].
		^ [ self applyCodeChange: (ClassRemoval className: name) ] on: Error do: [ :e | e return: (self failureText: e) ] ].
	parts := SourcesWriter commentAndDefinitionOf: header.
	definition := [ self definition: (parts at: 2) of: bound in: package ] on: Error do: [ :e | ^ self failureText: e ].
	"A file without a comment has the class have none."
	comment := (parts at: 1) ifNil: [ (ClassDefinitionReader read: definition) comment isNil ifTrue: [ '' ] ifFalse: [ nil ] ].
	bound == nil ifTrue: [
		^ [ self applyCodeChange: (ClassSave package: package definition: definition comment: (parts at: 1)) ] on: Error do: [ :e | e return: (self failureText: e) ] ].
	(headers headerOf: name) ifNotNil: [ :entry |
		(headers refusalOf: name) ifNotNil: [ :text | ^ text ].
		(entry at: 6) do: [ :pair | (self adoptTarget: (pair at: 2) path: (pair at: 1) headers: headers) ifNotNil: [ :text | ^ text ] ] ].
	outcome := [ self applyCodeChange: (headers changeOf: name comment: comment definition: definition) ] on: Error do: [ :e | e return: (self failureText: e) ].
	"More values by now than somebody was told: the question again, with the number of now."
	(outcome isString not and: [ outcome isRefusal and: [ outcome classification notNil and: [ outcome classification changes notNil ] ] ]) ifTrue: [
		headers classify: aTarget path: aPath.
		(headers refusalOf: name) ifNotNil: [ :text | ^ text ] ].
	^ outcome
]

{ #category : #'operations - disk' }
ToolSession >> adoptPackage: aTarget path: aPath application: someApplicationPackagesOrNil [
	"A package.st's disk version taken in (slice WS-K45; ADR-035 K.8): the requirements and the comment it declares (ClassDefinitionReader readPackage:) as a redefinition of the package the registry holds — one PackageManager apply: of PackageDefinition redefining:requires:comment:, under code.loadFromDisk's writer disk and the manager's checks, which refuse an unknown requirement and a cycle before effect with their own texts, so that a record is never half taken in. nil when there is nothing to do, a sentence when it is refused before the manager, else the manager's outcome (#noChange when the record is the disk's already). Not taken in, each with its sentence, the file left differing, as before the slice: a package.st removed on disk — the package stays in the image —; one of a package the registry does not hold, added on disk — the image does not define it; a restart from the files does —; one that does not read, with the reader's message; one naming another package than its directory's; one whose policies differ from the record's or whose #globals and other keys differ from its base's — the build reads those, a running image keeps them —; and under a project one of a package of the kernel (B.5). ADR-012, ADR-014."
	| name disk record read base |
	name := aTarget at: 3.
	disk := aTarget at: 7.
	record := [ PackageManager packageNamed: name asSymbol ] on: Error do: [ :e | e return: nil ].
	disk isNil ifTrue: [
		record isNil ifTrue: [ ^ nil ].
		^ aPath, ' was removed on disk, and a package is not removed from disk: ', name, ' stays in the image, its record''s writes refused while the file is gone — put the file back, or restart from the files (Reconnect, or start the server again) to build the image without it' ].
	record isNil ifTrue: [
		^ 'no package named ', name, ' in the image: a package added on disk is not defined from disk, and its definition through the tools is refused while its package.st differs — restart from the files (Reconnect, or start the server again), which builds it, or remove the file' ].
	read := [ ClassDefinitionReader readPackage: disk ] on: Error do: [ :e | e return: (e messageText ifNil: [ (Behavior nameOf: (Behavior classOf: e)) ]) asString ].
	read isString ifTrue: [ ^ aPath, ' does not read as a package.st (', read, '): nothing was taken in' ].
	(read at: 1) asString = name ifFalse: [
		^ aPath, ' names the package ', (read at: 1) asString, ', not ', name, ', whose directory it is in: nothing was taken in (a package is renamed by defining the new one and removing the old)' ].
	((read at: 4) == record temporaries and: [ (read at: 5) == record classVariables ]) ifFalse: [
		^ aPath, ' declares the policies #temporaries ', (read at: 4) printString, ' and #classVariables ', (read at: 5) printString, ' where the image''s ', name, ' has ', record temporaries printString, ' and ', record classVariables printString, ': a package''s policies are the build''s, so nothing was taken in — restart from the files to take them in' ].
	base := SourcesWriter partsOfPackageText: (aTarget at: 10).
	((read at: 6) asArray printString = (base isArray ifTrue: [ base at: 6 ] ifFalse: [ #() printString ])) ifFalse: [
		^ aPath, ' changes its #globals or a key a package record does not hold, which the build reads and a running image keeps: nothing was taken in — restart from the files to take it in' ].
	someApplicationPackagesOrNil ifNotNil: [ :application |
		(self kernelRefusalOfPackage: name change: 'redefining the package ', name application: application) ifNotNil: [ :text | ^ text ] ].
	^ [ self applyCodeChange: (PackageDefinition redefining: name requires: (read at: 2) comment: (read at: 3)) ] on: Error do: [ :e | e return: (self failureText: e) ]
]
