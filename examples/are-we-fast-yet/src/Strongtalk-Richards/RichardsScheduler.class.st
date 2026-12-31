"The scheduler: makes the six tasks and runs, again and again, the most important one that can go on.
Ported from RichardsBenchmarks.dlt of Sun's Strongtalk release: (c) 1995-1997 Sun Microsystems, Inc. (BSD;
LICENSES.md)."
Class {
	#name : #RichardsScheduler,
	#superclass : #RichardsObject,
	#instVars : [ #taskList, #currentTask, #currentTaskIdentity, #taskTable, #tracing, #layout, #queuePacketCount, #holdCount ],
	#category : 'Strongtalk-Richards'
}

{ #category : #running }
RichardsScheduler >> run [
	"Make the tasks and run them until none can go on."
	| var workQ |
	RichardsObject bench: self.
	self initTrace; initScheduler.
	self createIdler: Idler priority: 0 work: NoWork state: RichardsTaskState running.
	workQ := self createPacket: NoWork identity: Worker kind: WorkPacketKind.
	workQ := self createPacket: workQ identity: Worker kind: WorkPacketKind.
	self createWorker: Worker priority: 1000 work: workQ state: RichardsTaskState waitingWithPacket.
	workQ := self createPacket: NoWork identity: DeviceA kind: DevicePacketKind.
	workQ := self createPacket: workQ identity: DeviceA kind: DevicePacketKind.
	workQ := self createPacket: workQ identity: DeviceA kind: DevicePacketKind.
	self createHandler: HandlerA priority: 2000 work: workQ state: RichardsTaskState waitingWithPacket.
	workQ := self createPacket: NoWork identity: DeviceB kind: DevicePacketKind.
	workQ := self createPacket: workQ identity: DeviceB kind: DevicePacketKind.
	workQ := self createPacket: workQ identity: DeviceB kind: DevicePacketKind.
	self createHandler: HandlerB priority: 3000 work: workQ state: RichardsTaskState waitingWithPacket.
	self createDevice: DeviceA priority: 4000 work: NoWork state: RichardsTaskState waiting.
	self createDevice: DeviceB priority: 5000 work: NoWork state: RichardsTaskState waiting.
	self schedule
]

{ #category : #accessing }
RichardsScheduler >> queuePacketCount [
	^ queuePacketCount
]

{ #category : #accessing }
RichardsScheduler >> holdCount [
	^ holdCount
]

{ #category : #creation }
RichardsScheduler >> createDevice: identity priority: priority work: work state: state [
	self
		addTask: RichardsDeviceTask new
		identity: identity
		priority: priority
		work: work
		state: state
		data: RichardsDeviceTaskDataRecord new
]

{ #category : #creation }
RichardsScheduler >> createHandler: identity priority: priority work: work state: state [
	self
		addTask: RichardsHandlerTask new
		identity: identity
		priority: priority
		work: work
		state: state
		data: RichardsHandlerTaskDataRecord new
]

{ #category : #creation }
RichardsScheduler >> createIdler: identity priority: priority work: work state: state [
	self
		addTask: RichardsIdleTask new
		identity: identity
		priority: priority
		work: work
		state: state
		data: RichardsIdleTaskDataRecord new
]

{ #category : #creation }
RichardsScheduler >> createWorker: identity priority: priority work: work state: state [
	self
		addTask: RichardsWorkerTask new
		identity: identity
		priority: priority
		work: work
		state: state
		data: RichardsWorkerTaskDataRecord new
]

{ #category : #creation }
RichardsScheduler >> createPacket: link identity: identity kind: kind [
	^ RichardsPacket new link: link identity: identity kind: kind
]

{ #category : #creation }
RichardsScheduler >> addTask: aTask identity: identity priority: priority work: work state: state data: data [
	aTask
		link: taskList
		identity: identity
		priority: priority
		initialWorkQueue: work
		initialState: state
		privateData: data.
	taskList := aTask.
	taskTable at: identity put: aTask
]

{ #category : #scheduling }
RichardsScheduler >> schedule [
	currentTask := taskList.
	[ NoTask == currentTask ] whileFalse: [
		currentTask isTaskHoldingOrWaiting
			ifTrue: [ currentTask := currentTask link ]
			ifFalse: [
				currentTaskIdentity := currentTask identity.
				tracing ifTrue: [ self trace: currentTaskIdentity ].
				currentTask := currentTask runTask ] ]
]

{ #category : #scheduling }
RichardsScheduler >> findTask: identity [
	| task |
	task := taskTable at: identity.
	NoTask == task ifTrue: [ self error: 'findTask failed' ].
	^ task
]

{ #category : #scheduling }
RichardsScheduler >> holdSelf [
	holdCount := holdCount + 1.
	currentTask taskHolding: true.
	^ currentTask link
]

{ #category : #scheduling }
RichardsScheduler >> queuePacket: packet [
	| task |
	task := self findTask: packet identity.
	NoTask == task ifTrue: [ ^ NoTask ].
	queuePacketCount := queuePacketCount + 1.
	packet link: NoWork.
	packet identity: currentTaskIdentity.
	^ task addInput: packet checkPriority: currentTask
]

{ #category : #scheduling }
RichardsScheduler >> release: identity [
	| task |
	task := self findTask: identity.
	NoTask == task ifTrue: [ ^ NoTask ].
	task taskHolding: false.
	^ task priority > currentTask priority ifTrue: [ task ] ifFalse: [ currentTask ]
]

{ #category : #scheduling }
RichardsScheduler >> wait [
	currentTask taskWaiting: true.
	^ currentTask
]

{ #category : #initialization }
RichardsScheduler >> initScheduler [
	queuePacketCount := holdCount := 0.
	taskTable := Array new: 6 withAll: NoTask.
	taskList := NoTask
]

{ #category : #tracing }
RichardsScheduler >> initTrace [
	tracing := false.
	layout := 0
]

{ #category : #tracing }
RichardsScheduler >> trace: id [
	layout := layout - 1.
	0 >= layout ifTrue: [
		Transcript cr.
		layout := 50 ].
	Transcript show: id printString
]

{ #category : #tracing }
RichardsScheduler >> tracing [
	^ tracing
]
