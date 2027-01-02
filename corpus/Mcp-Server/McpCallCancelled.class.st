"Signalled where the MCP endpoint waits for a work whose call the client has cancelled (McpEndpoint >> await:ending:steps:mayEnd:), so that the call's handler ends there. No Error: a handler that makes the best of a failure doesn't go on with it."
Class {
	#name : #McpCallCancelled,
	#superclass : #Exception,
	#category : 'Mcp-Server'
}
