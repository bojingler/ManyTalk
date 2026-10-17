"Collections. Two roots, one per branch (spec §33.1: immutable collections are distinguished
from owned mutable collections; §1: every object belongs to exactly one branch): Iterable is the
abstract identity-branch root of the ADR-010 contract (do: supplies elements to a block, the
derived enumeration protocol is defined in terms of it), Collection under it is the root of the
owned identity collections (Array, OrderedCollection, Set, Dictionary and their identity
variants), while ValueSequence is the abstract root of the immutable indexable values (Interval
here; String, Symbol and ByteArray in Kernel-Text) and repeats the contract method by method.
Streams, the other Iterable subtree, live in Kernel-Text."
Package { #name : #'Kernel-Collections', #requires : [ #'Kernel-Numbers' ] }
