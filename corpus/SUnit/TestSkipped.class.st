"I am signalled by TestCase >> skip: when a test cannot run in this image — the binary lacks the
cargo feature it needs (fault-injection), or the facility it exercises arrives with a later
milestone — and must not pass vacuously. Like TestFailure I am an Exception rather than an Error,
so a test's own handlers for Error do not intercept me, and TestResult records me as a skip
(skipped, skippedCount): neither a pass nor a failure. My typed escape schema carries the reason
(messageText) across a boundary, so TestRunner isolated reads it from the task's Outcome, and
manytalk test maps an unhandled TestSkipped to the results status skipped with the reason as the
message (docs/maintain/conformance.md 'Results schema'); tools/conformance_results.py never counts a
skipped test as passing — a row whose only tests are skipped keeps its status — which is how the
fault-injection rows become passing only from the results of the fault-injection build. I am not
resumable; unhandled, I behave like an Error."
Class {
	#name : #TestSkipped,
	#superclass : #Exception,
	#escapeSchema : { #tag : #TestSkipped, #delivery : #typed, #fields : { #messageText : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'SUnit'
}

{ #category : #testing }
TestSkipped >> isResumable [
	^ false
]

{ #category : #'handler control' }
TestSkipped >> defaultAction [
	<primitive: #unhandledException>
	self primitiveFailed
]
