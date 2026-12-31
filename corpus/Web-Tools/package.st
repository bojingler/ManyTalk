"The browser tools (work stream E): WebTools serves the system browser, the workspace, the
transcript, the processes tool and the region and lease inspector over an HttpServer — the
listener actor of ADR-017 J — whose authenticated WebSocket connections each run a ToolSession in
their own Task (ADR-011 H.5): the request dispatcher for evaluation, transcript subscription (with
the Transcript service), the read-only browsing operations, the diagnostics of the processes tool
and its actor inspector (diag.processes, diag.actors, diag.waitChains), the region and lease
inspector of ADR-018 K (lifecycle.regions over the OwnedRegions and, since M5, the SharedRegions
the session keeps — ADR-019 J.9 —, diag.grants over the lease and scope diagnostics), the
provisional attempts of ADR-019 N (diag.attempts; since M6 the closed-child families as a tree
under their parents' attempts, ADR-020 N), server.stop, and since M7 the editing half of the
browser for methods (ADR-021 D.1; slice WS-E8.1): code.save through Compiler
compile:in:classified: and Behavior >> addSelector:withMethod: (the section 28.3 path),
code.removeMethod, code.export (Tonel text in the corpus's form), and code.subscribe with the
code.changed events of SystemChangeNotifier's changes, the inspector (ADR-021 D.3; slice
WS-E8.3): eval.evaluate's object handle, the session's bounded table of inspected objects,
inspect.object, inspect.fields, inspect.id (the numeric ID on request only), inspect.release and
the diagnostic diag.owner, every read under the session task's own authority, and since slice
WS-E8.4 (ADR-021 D.5-D.7) the collector's counters (diag.collections), the lease records'
regions, the failing evaluation's logical stack, server.cancelConnection (the listener cancels
another tab's connection task through its table's capability) and, under manytalk serve
--sources-dir, the SourcesWriter actor, which rewrites the Tonel files of the image's packages
after every method save and removal through SystemFile's fileWrite, and since slice WS-E8.2
(ADR-021 D.1, C.3-C.7) the class and package editing: code.classify (a header edit's dry run),
code.defineClass (a class defined with its methods, a header changed in place, a new version),
code.removeClass, code.definePackage and code.removePackage, each one PackageManager apply:,
their files written under --sources-dir, and since slice WS-E9.0 (the owner's decision D42) durable
sessions: a tab's session has an id that reattaches a reload to it, a front process (ToolSession)
serving the socket and every tool, and an evaluator actor (ToolEvaluator) whose turns run the
evaluations and hold the inspector's objects and the kept regions, the front process forwarding
those requests (EvaluatorRequest) and cancelling an evaluation from a Processes view
(server.cancelEvaluation), and since slice WS-E9.2 (ADR-022 J row 9, the owner's decision D43) the
cuts to 0.1.x — diag.workers (the executor's workers, counts only), lifecycle.actors with
lifecycle.closeActor (the session's actors, one row each with its current turn's pid, closed
through a control the session's process is the principal of) and inspect.elements' pages — and
the processes tool's Workers column (the workers running a process, its speculative attempts and
its structured operations' members); RecordingConnection is its
test double, RecordingFiles the writer's, ToolView a view of the page that registered what it shows (since slice WS-MV2; ADR-035 K.2, K.3: changes.watch, the bases of the editors, changes.list, changes.versions, changes.marks and the listener's activity), ToolSessionActorFixture an actor its tests use,
ToolSessionEditFixture and ToolSessionValueFixture the classes its editing tests change, and
ToolSessionInspectFixture the holder and the keeper actor of the inspector's checks;
EvaluationQuestion and EvaluationWait let an evaluation wait at its error until somebody chooses how it
goes on (D243; ADR-035's notes on it);
LastingCleanupFixture is a cleanup that goes on until a test releases it (slice WS-LIM),
CancelledRequestFixture a request whose cancel waits until the evaluator is past its turn,
ChosenWaitFixture a wait in which a choice lies already, and
ToolSessionRegionFixture prints inside a region that admits no allocation (slice WS-RG). Since slice
WS-MC2 (ADR-035 E.3) test.run runs SUnit tests in the live image, in a turn of the session's
evaluator, with TestRunner's selection, limit and hygiene; WebTools' serving entries mark the
image served (TestCase class >> beServed), where runSchedule:during: skips."
Package {
	#name : #'Web-Tools',
	#globals : { #EvaluationWaitSeconds : nil },
	#requires : [ #'Kernel-Objects', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Exceptions', #'Kernel-Processes', #'Kernel-Shared', #'Kernel-Ownership', #'Kernel-Structured', #'Kernel-Transfer', #'Kernel-Actors', #'System', #'SUnit', #'Web-Server' ]
}
