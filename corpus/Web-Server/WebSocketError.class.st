"A violation of RFC 6455 by the peer: reserved bits or opcodes, an unmasked client frame, a fragmented control frame, a continuation without a message, or a frame longer than the server accepts. WebSocketConnection answers it with a close frame carrying status 1002 (protocol error) and ends the connection."
Class {
	#name : #WebSocketError,
	#superclass : #Error,
	#category : 'Web-Server'
}
