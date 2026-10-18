"The browser tools (work stream E): WebTools serves the system browser, the workspace, the
transcript and the processes tool over an HttpServer — the listener actor of ADR-017 J — whose
authenticated WebSocket connections each run a ToolSession in their own Task (ADR-011 H.5): the
request dispatcher for evaluation, transcript subscription (with the Transcript service), the
read-only browsing operations, the diagnostics of the processes tool and its actor inspector
(diag.processes, diag.actors, diag.waitChains), and server.stop; RecordingConnection is its test
double, ToolSessionActorFixture an actor its tests use."
Package {
	#name : #'Web-Tools',
	#requires : [ #'Kernel-Objects', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Exceptions', #'Kernel-Processes', #'Kernel-Shared', #'System', #'SUnit', #'Web-Server' ]
}
