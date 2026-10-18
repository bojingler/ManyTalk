"Fixture of ExportProjectionTest (ADR-016 §3): a subclass of ProjectionReportFixture that declares
no projection of its own and adds a secret field. Its instances are described through the
superclass's projection, marked #inherited and named by their own class; the secret is never
read (schemas are not inherited, §19.11.2, but a projection only describes)."
Class {
	#name : #ProjectionSpecialReportFixture,
	#superclass : #ProjectionReportFixture,
	#instVars : [ 'secret' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
ProjectionSpecialReportFixture >> secret: anObject [
	secret := anObject
]
