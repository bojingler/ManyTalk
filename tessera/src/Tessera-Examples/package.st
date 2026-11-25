"TESSERA's example of §1.2 on ManyTalk: a stock whose last item two buyers race for, each sale enqueueing a shipment instruction in the same transition (TesseraStock, TesseraShipOrder, TesseraSoldOut), and TesseraExampleDeployment, which deploys it in one image — an identity authority, a one-replica log, one home whose root is the stock, its route, sessions for callers — so that it can be walked in the image's tools and run by §7.2's one-home cases (Tessera-Examples-Tests). The request is there in §1.2's own text, its block shipped to the home (TesseraExampleDeployment class >> reserveFrom:requestId:orderId:, reserve:for:), and in the send form (sell:for:, sellOneFor:)."
Package {
	#name : #'Tessera-Examples',
	#requires : [ #'Kernel-Objects', #'Kernel-Values', #'Kernel-Exceptions', #'Kernel-Collections', #'Kernel-Text', #'Kernel-Actors', #'Tessera-Encoding', #'Tessera-Trust', #'Tessera-Objects', #'Tessera-Authority', #'Tessera-Log', #'Tessera-Homes', #'Tessera-Requests' ]
}
