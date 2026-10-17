"The browser tools (work stream E): WebTools serves the system browser, the workspace, the
transcript and the processes tool over an HttpServer whose authenticated WebSocket connections
each run a ToolSession in their own Task (ADR-011 H.5) — the request dispatcher for evaluation,
transcript subscription, the read-only browsing operations and the diagnostics of the processes
tool; RecordingConnection is its test double."
Package {
	#name : #'Web-Tools',
	#requires : [ #'Kernel-Objects', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Exceptions', #'Kernel-Processes', #'Kernel-Shared', #'System', #'SUnit', #'Web-Server' ]
}
