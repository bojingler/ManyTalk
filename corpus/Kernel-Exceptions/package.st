"Exceptions, handler control and restarts (spec §5.1, §5.4, §5.5, §18, §19.11, §33.3): Exception
and its control protocol (signal, return:, retry, resume:, pass, outer, restarts, invokeRestart:with:),
RestartDescription and RestartSelectionError, OfferDescription, AnswerPlan and AnswerPlanEntry for
restarts that are offered beyond a process or transaction (§19.12), with InvalidAnswer and OfferStateError, Error, Notification and Warning, the
kernel error classes including the §4.11.4 ownership-protocol categories, ExceptionSet, the
ExceptionEscapeSchema description, the ExportProjection descriptor (ADR-016 §3), and the
BlockClosure methods on:do:, ensure:, ifCurtailed: and withRestart:do:. Escape schemas are declared in
class headers (#escapeSchema); built-in exceptions declare trusted schemas with typed delivery.
Any class may declare an export projection (#exportProjection), which a schema field of kind
#projection uses; the kernel collections and streams have built-in ones. AccessSuspended (stage
5, ADR-019 I.1; slice M5.0, signalled since WS-A9.1) is the OwnershipError of authority suspended
by a live ordinary grant. UnboundBinding and RecursiveInitialization (§4.9.4, §6.4) are the reads of
a binding that has no value and whose rule cannot give one. CapabilityUnavailable is the refusal of
an optional capability that ManyTalk does not provide, such as condition waits (§16.9.1) and
finalizers (§28.4). RemoteRouteMissing (ADR-T01 D.2) is signalled when a
stand-in's forwarded message finds no route for its class, DeepCopyRefused (ADR-T01 D.11, the
decisions T56 and T57) when a deep copy reaching a remote object cannot be made as deepCopy
promises, CleanBlockError (ADR-T01 F row H10) when a block that is not clean is taken apart or a
clean block cannot be rebuilt."
Package { #name : #'Kernel-Exceptions', #requires : [ #'Kernel-Closures' ] }
