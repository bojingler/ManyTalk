"Squares and rectangles as value classes (Shape and its subclasses), the catalog of their kinds
(ShapeCatalog, initialised by its class side in the build's load step, after the kernel's boot:
ADR-035 B.7), and Integer >> isSquare, an extension of a kernel class filed under *Shapes, which
lands in this package's Integer.extension.st."
Package {
	#name : #Shapes,
	#requires : [ #'Kernel-Objects', #'Kernel-Numbers', #'Kernel-Processes' ]
}
