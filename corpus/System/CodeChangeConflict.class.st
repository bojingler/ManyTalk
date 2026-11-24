"I am signalled, before any effect, by a workspace's evaluation or test run that would install or remove a method whose latest change another writer made (ADR-035 K.4 item 6; the review of slice WS-MV3, M1; Behavior >> primAddSelector:withMethod: and primRemoveSelector:): an evaluation never replaces another writer's version unasked. My messageText names the target and its writer and the way on — save_method on the base method_source answers, which asks the user. Recovery's reinstalls and the build's load step are not evaluations and never meet me. An Error with a typed escape schema."
Class {
	#name : #CodeChangeConflict,
	#superclass : #Error,
	#escapeSchema : { #tag : #CodeChangeConflict, #delivery : #typed, #fields : { #messageText : #immutableText } },
	#category : 'System'
}
