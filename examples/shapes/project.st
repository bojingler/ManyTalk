"Shapes, the example application project of ADR-035 B (slice WS-AP1): squares and rectangles as
value classes, a catalog of their kinds initialised by its class side, an extension of the
kernel's Integer, and their tests. Build it with manytalk build --project examples/shapes, and
run what #run says with manytalk run --project examples/shapes."
Project {
	#name : 'Shapes',
	#sources : 'src',
	#run : 'ShapeCatalog kinds'
}
