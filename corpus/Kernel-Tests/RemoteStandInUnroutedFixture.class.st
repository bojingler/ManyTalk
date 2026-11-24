"Fixture of RemoteStandInTest (ADR-T01 D.2; slice tessera-hood-standin): a class under
RemoteObject that defines no route, so that a message its stand-in forwards reaches RemoteObject
class >> remoteForward:arguments:to: and signals RemoteRouteMissing."
Class {
	#name : #RemoteStandInUnroutedFixture,
	#superclass : #RemoteObject,
	#category : 'Kernel-Tests'
}
