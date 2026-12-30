"Conformance tests for sequential execution (spec §5.1, §5.4) and the enforced immutable-binding
form of §6.8.4 (ADR-004, ADR-012): ordinary mutation surviving an exception (row F-34.3-001)
together with the order of handler and ensure: blocks, CannotReturn for a non-local return into a
home activation that has returned, the rejection of a store into a binding-block parameter at
compile time and of a reflective store into an argument at run time, and the assign-once rule of
plain temporaries with its reflective counterpart; and the roots of Object (spec §1, ADR-021
F.7, row R-1-01): ObjectBranchesTest asserts that Object subclasses is exactly ValueObject,
IdentityObject and RemoteObject (ADR-T01's decision T10), and that a
run-time class definition under Object (Behavior primDefine:, slice WS-A11.1's classDefine) is
refused before effect; and weak references (spec §28.4, ADR-023 F.1,
slices WS-W2.1 and WS-W2.2, rows R-28.4-01 to R-28.4-04): WeakReferencesTest asserts that a weak
slot never exposes an aborted or retried attempt's allocation, that an attempt's and a borrower's
reads of a weak slot around a collection agree, and that a slot is cleared only when nothing else
reaches its referent, refuses a value at the store and stays nil until a store; and that an
ephemeron keeps its value part exactly while its key is reached from elsewhere, refuses a value
as its key, and exposes no aborted or retried attempt's allocation. Of the Foundation's 0.10.0
(F-34.3-289, F-34.3-331, F-34.3-335; stage 1): a referent read into a temporary since rebound, a
published field agreeing with the weak slot it was read from, and a referent that a transaction
read and did not deliver. 0.10.0 adds restarts (§5.5, ADR-040): ConformanceRestartTest establishes,
sees and chooses them in one process (F-34.3-628 to F-34.3-640, F-34.3-642), with
ConformanceChosenException, whose resumability and default action a test gives; ConformanceResumabilityTest
when isResumable is asked and how long the answer holds (§5.5.5), with ConformanceAskedException and
ConformanceChangedException; ConformanceHandlerSearchTest whom a signal of a handler block asks, one of a
default action and one of an exception selector (§5.5.5; F-34.3-843, F-34.3-886, F-34.3-887, F-34.3-907), with
ConformanceSignallingException;
and ConformanceRestartDeclarationTest what one declares that may be offered outside (§19.12.2, F-34.3-697);
Conformance-Transactions has those that meet another process, a cancellation or a transaction."
Package { #name : #'Conformance-Execution', #requires : [ #SUnit ] }
