"The in-image HTTP/1.1 and WebSocket server of ADR-008 (work stream E): sockets and listeners
over the mt-net primitives (documented in this directory's PRIMITIVES.md), request and response
objects, RFC 6455 framing, Base64, Hex, SHA-1, JSON, session tokens, the clock, entropy and
file sources, and the unit tests of each. The server binds to 127.0.0.1, opens the tool page
and every WebSocket only with the session token, and in M1 runs as one cooperative logical
process that serves its connections in turn (HttpServer)."
Package {
	#name : #'Web-Server',
	#requires : [ #'Kernel-Objects', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Numbers', #'Kernel-Exceptions', #'Kernel-Processes', #'System', #'SUnit', #'Web-Assets' ]
}
