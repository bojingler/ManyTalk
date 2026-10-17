"Signalled when a network primitive fails or a connection does not behave: the peer closed, a timeout passed where no timed-out answer exists, a handle is no longer open. The server treats it as the end of the connection it concerns and never as a reason to stop serving."
Class {
	#name : #NetError,
	#superclass : #Error,
	#category : 'Web-Server'
}
