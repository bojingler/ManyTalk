"I am a frame or a wire form that cannot be read: a checksum that does not match its payload (§7.3: checksums are verified on read), a length beyond the frame bound or not the frame's own, a payload that is no delivery or answer of the wire. The connection that carried it is closed; nothing it carried is acted on."
Class {
	#name : #TesseraFrameError,
	#superclass : #Error,
	#category : 'Tessera-Net'
}
