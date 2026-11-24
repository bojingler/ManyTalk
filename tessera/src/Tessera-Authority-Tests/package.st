"The tests of Tessera-Authority against TESSERA §1.1.1 and §6.4.1: home IDs never reused; reservations of OIDs and effect IDs recorded, monotone and never given out twice, per home and incarnation; an OID naming its home only inside a reserved range; an abandoned incarnation reserving no more; sessions issued and closed by statements that verify under the trust seam, a close refused to another caller."
Package {
	#name : #'Tessera-Authority-Tests',
	#requires : [ #'Tessera-Authority', #SUnit ]
}
