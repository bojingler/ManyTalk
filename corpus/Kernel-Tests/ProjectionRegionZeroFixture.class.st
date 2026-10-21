"Fixture of ExportProjectionTest's transaction cases (spec §19.2, §19.11.5, §3.4.1; ADR-019 L.3,
D.3, D.7; slice WS-X1.2): Report, a constant, holds a ProjectionReportFixture the boot process
allocated — a region-0 object, whose slots are shared locations under their stripes —, so that a
projection of it reads shared storage: inside a transaction in the attempt's view, its own
tentative writes first and every other read joining its read set; outside one through the
ordinary versioned protocol, the committed value. reset writes the committed source back and
clears the other two fields, by ordinary writes; the tests call it before and after they write."
Class {
	#name : #ProjectionRegionZeroFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'Report' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
ProjectionRegionZeroFixture class >> initialize [
	"Boot phase: the report allocated by the boot process, in region 0."
	Report := ProjectionReportFixture source: 'committed' errors: nil tree: nil
]

{ #category : #'instance creation' }
ProjectionRegionZeroFixture class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
ProjectionRegionZeroFixture class >> report [
	"The region-0 ProjectionReportFixture."
	^ Report
]

{ #category : #accessing }
ProjectionRegionZeroFixture class >> reset [
	"The report back to its committed source, by ordinary writes of its three fields."
	Report setSource: 'committed' errors: nil tree: nil
]
