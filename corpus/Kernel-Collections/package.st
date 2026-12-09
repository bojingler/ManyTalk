"Collections. Two roots, one per branch (spec §33.1: immutable collections are distinguished
from owned mutable collections; §1: every object belongs to exactly one branch): Iterable is the
abstract identity-branch root of the ADR-010 contract (do: supplies elements to a block, the
derived enumeration protocol is defined in terms of it), Collection under it is the root of the
owned identity collections (Array, OrderedCollection, Set, Dictionary and their identity
variants; since slice WS-L1c, D168, Bag, SortedCollection and Stack), while ValueSequence is the abstract root of the immutable indexable values (Interval
here; String, Symbol and ByteArray in Kernel-Text) and repeats the contract method by method.
Streams, the other Iterable subtree, live in Kernel-Text. Generator (with GeneratorChannel and
GeneratorYielder) is the consuming Iterable fed by a producer running in its own Task through a
SharedQueue (ADR-011 H.7): it uses Kernel-Concurrency, Kernel-Shared and the lazy streams of
Kernel-Text at run time, through late-bound globals, not at load time.

The weak collections (ADR-023; spec §28.4; slice WS-W1.1 in M8) hold identity objects without
keeping them alive: WeakArray, whose slots hold their referents weakly; WeakIdentitySet, a strong
shell over a WeakArray; Ephemeron, a key and a value part, the value held while the key is reached
from elsewhere; and WeakIdentityKeyDictionary, a strong shell over an Array of Ephemerons. They
compare by identity, refuse values at the store (a value has no lifetime to end; the owner's
decision D47), finalize nothing, and answer strong snapshots for their derived collections; their
class comments state the contract, final from this first step on. Since slice WS-W2.1 WeakArray is
of #type #weak and the collector's weak policy clears it, and the WeakIdentitySet over it, where a
private region holds them, M8's runtime holding them strongly in region 0, shared regions, lent
storage and while their owner is inside a transaction (ADR-023 B.2); since slice WS-W2.2
Ephemeron is of #type #ephemeron, the heap's format kind 5, and the collector clears it — key and
value part together, once nothing but ephemerons' value parts reaches its key — and with it the
entries of WeakIdentityKeyDictionary, under the same strong holds (D.1). WeakArray and Ephemeron
take no subclass in M8.

DeepCopies (slice WS-K75, the administrator's decision D180; SnapshotCopies, slice WS-K72, before
it) is the IdentityDictionary of one deep copy and its walk: outside any transaction while the walk
reads only what no other execution writes, else again from the start inside one Transaction
atomic:, so that the copy is one moment's state; walk:, afterWalk and defersCopyOf: are the parts a
class extension may redefine, defersCopyOf: asked for each slot, member and entry a copy holds —
the hashed collections and Bag ask DeepCopies for each member's copy."
Package { #name : #'Kernel-Collections', #requires : [ #'Kernel-Numbers' ] }
