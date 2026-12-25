"The root of the class hierarchy (spec §1): Object and its two branches ValueObject and
IdentityObject, the well-known values nil, true and false, the Message object, and the
reflective class protocol (Behavior, ClassDescription, Class, Metaclass; spec §28.1–28.3). On the
branch TESSERA also the third root RemoteObject and the stand-ins' protocol RemoteStandIn
(ADR-T01 B.1, D; the decision T10): a remote object outside its home is a stand-in, marked by the
header bit H0.6, whose copies go to its class's route (ADR-T01 D.11, the decisions T53 to T57;
Object >> deepCopyIfRefused:), asked by a deep copy once its walk is complete (D180): the walk's
maps RemoteDeepCopies and RemoteLevel1Copies, with RemoteCopyPlaceholder, defer the stand-ins it
meets, found by Behavior >> describesRemoteObjects; a deep copy begins with LocalDeepCopies, which
asks nothing of the kind and gives way to them where it meets one. Everything here is loaded before any other
package."
Package { #name : #'Kernel-Objects', #requires : [ ] }
