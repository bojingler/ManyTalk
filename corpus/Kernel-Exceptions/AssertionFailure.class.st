"I am signalled by a failed assertion outside SUnit: Object >> assert:, assert:description: and
BlockClosure >> assert (Pharo's AssertionFailure; slice WS-L1a). My messageText is the
assertion's description, 'Assertion failed' by default. An Error, not resumable, with a typed
escape schema carrying the text; SUnit's TestCase signals its own TestFailure instead."
Class {
	#name : #AssertionFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #AssertionFailure, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'Kernel-Exceptions'
}
