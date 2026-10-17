"The browser tools (work stream E): WebTools serves the transcript and the workspace over an
HttpServer whose authenticated WebSocket connections each run a ToolSession, the request
dispatcher for evaluation and transcript subscription; RecordingConnection is its test double."
Package {
	#name : #'Web-Tools',
	#requires : [ #'Kernel-Objects', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Exceptions', #'Kernel-Processes', #'System', #'SUnit', #'Web-Server' ]
}
