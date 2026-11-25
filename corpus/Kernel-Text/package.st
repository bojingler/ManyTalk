"Text and bytes (spec §33.1: immutable strings and byte sequences are distinguished from
mutable builders): the values String, Symbol and ByteArray, the owned builders StringBuilder and
ByteBuffer, and the streams: Stream, the abstract root under Iterable (ADR-010) whose do:
consumes, the positionable ReadStream, WriteStream and ReadWriteStream over sequences, and the
lazy CollectStream and SelectStream that collect: and select: on a stream answer; and Sha384,
the SHA-384 digest of a ByteArray as a primitive (ADR-T01 F row H6). Text is Unicode; the
exchange encoding with bytes is UTF-8."
Package { #name : #'Kernel-Text', #requires : [ #'Kernel-Collections' ] }
