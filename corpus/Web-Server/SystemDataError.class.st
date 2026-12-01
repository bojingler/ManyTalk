"Signalled by SystemData (ADR-T01 F row H5; slice tessera-hood-data, on the branch TESSERA) when an operation on the data directory is refused or fails: a path, an offset, a count, a size or bytes refused before the host is asked, no data directory granted, a missing file where one must be, a symbolic link or an entry of the wrong kind on the path, a truncate beyond a file's end, an I/O failure. Its text names the operation and the path; the host's own reason does not reach the image (PRIMITIVES.md, Failure)."
Class {
	#name : #SystemDataError,
	#superclass : #Error,
	#category : 'Web-Server'
}
