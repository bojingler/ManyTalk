"The in-image HTTP/1.1 and WebSocket server of ADR-008 (work stream E): sockets and listeners
over the mt-net primitives (documented in this directory's PRIMITIVES.md), request and response
objects, RFC 6455 framing, Base64, Hex, SHA-1, JSON, session tokens, the clocks (on the branch
TESSERA also one that counts through sleep; ADR-T01 F row H13), entropy, file
reads and, under manytalk serve --sources-dir, whole-file writes (SystemFile; slice WS-E8.4),
manytalk mcp's stdio channel (SystemStdio; ADR-035 C.3, slice WS-MC1b), on the branch TESSERA
the data directory of manytalk run --data-dir and of manytalk test's scratch directory
(SystemData; ADR-T01 F row H5, slice tessera-hood-data) and the trust suite's signatures, keys and
secrets by name (SystemTrust; ADR-T01 F row H8, slice tessera-hood-trust),
and the unit tests of each. The server binds to 127.0.0.1, opens the tool page
and every WebSocket only with the session token, and is accept-and-spawn (ADR-011 H.5): it
accepts and spawns one Task per connection (ConnectionTask over an HttpRequestHandler) and
forgets finished tasks (ServerConnection records). Since M3 HttpServer is the behaviour of the
listener actor (ADR-017 J): every turn is one serving slice ending with a later message to
itself, so #stop — from manytalk serve or the server.stop operation — is served between two
slices (HttpListenerSpec carries what the actor is built from); since M7 (slice WS-E8.4,
ADR-021 D.5) its #cancelConnection: cancels one connection task through the capability its table
holds, the server.cancelConnection control. The sessions receive the Transcript from the
Transcript service, with which each subscribes its own SharedQueue. Since slice WS-E9.0 (the
owner's decision D42) the connection table is also the table of durable tool sessions: an upgraded
connection presenting a live session's id is handed to that session (SessionRequest, a value on the
session's queue), any other becomes a new session; a session retires through the listener, and
#cancelEvaluation: hands a session the cancel of its evaluation."
Package {
	#name : #'Web-Server',
	#requires : [ #'Kernel-Objects', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Numbers', #'Kernel-Exceptions', #'Kernel-Processes', #'Kernel-Concurrency', #'Kernel-Shared', #'System', #'SUnit', #'Web-Assets' ]
}
