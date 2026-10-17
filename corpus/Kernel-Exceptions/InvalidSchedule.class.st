"I am signalled by ScheduleScript >> install when the script cannot run (ADR-011 A.1): an
unknown, duplicate or self-ordered checkpoint name, or a cycle among the orders — a script that
could never complete would hang the test instead of failing it. The validation is
mt_conformance::ScheduleScript::validate; nothing is installed. An Error with a typed escape
schema."
Class {
	#name : #InvalidSchedule,
	#superclass : #Error,
	#escapeSchema : { #tag : #InvalidSchedule, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Exceptions'
}
