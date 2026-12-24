"The tests of Tessera-Node: the peer wire (every message back as it went, a damaged entry or an unknown shape refused, §7.3), the frame reader over a loopback connection (a frame taken only whole, a damaged one refused), and three node loops in one process of one image over real loopback connections and file stores on memory disks: they elect a leader, the leader's home opens and commits a request, and every replica applies it (§2.2) — the step before three processes (slice 3d). TM7's slice 7d runs them over channels: TesseraTestDeployment is a deployment's authority and the trust of each of its machines, made anew in the Task that uses it."
Package {
	#name : #'Tessera-Node-Tests',
	#requires : [ #'Tessera-Node', #'Tessera-Store-Tests', #'Tessera-Trust', #'Tessera-Trust-Tests', #'Tessera-Examples', #'Tessera-Requests', #'Tessera-Authority', #'Tessera-Objects', #'Tessera-Homes', #'Kernel-Concurrency', #'Kernel-Shared', #'Web-Server', #SUnit ]
}
