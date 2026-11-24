"The tests of TESSERA on ManyTalk (ADR-T01): each package of the extension tested against TESSERA's text, its reproducibility part's vectors (edition 16) and the vectors of the port's own edition, run in the live image and from the files with manytalk test --project tessera under both executors."
Package {
	#name : #'Tessera-Tests',
	#requires : [ #'Tessera-Encoding', #SUnit ]
}
