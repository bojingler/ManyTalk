"Six tasks hand packets to each other until all have come to rest. The result is how many packets went into a queue
and how often a task was held. Shows: sends to objects of several classes, and state that changes in small steps.
The checks are those of RichardsBenchmarks.dlt in Sun's Strongtalk release (BSD; LICENSES.md)."
Class {
	#name : #RichardsBenchmark,
	#superclass : #AwfyBenchmark,
	#category : 'Strongtalk-Richards'
}

{ #category : #describing }
RichardsBenchmark class >> benchmarkName [
	^ 'Richards'
]

{ #category : #describing }
RichardsBenchmark class >> measuredSize [
	^ 100
]

{ #category : #running }
RichardsBenchmark >> benchmark [
	^ RichardsScheduler new run
]

{ #category : #running }
RichardsBenchmark >> verifyResult: aScheduler [
	^ aScheduler queuePacketCount = 23246 and: [ aScheduler holdCount = 9297 ]
]
