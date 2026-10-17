"Collections. Two roots, one per branch (spec §33.1: immutable collections are distinguished
from owned mutable collections): Collection is the abstract root of the owned identity
collections (Array, OrderedCollection, Set, Dictionary and their identity variants), while
ValueSequence is the abstract root of the immutable indexable values (Interval here; String,
Symbol and ByteArray in Kernel-Text). Both offer the same enumeration protocol."
Package { #name : #'Kernel-Collections', #requires : [ #'Kernel-Numbers' ] }
