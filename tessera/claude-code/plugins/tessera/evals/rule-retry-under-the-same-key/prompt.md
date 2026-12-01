Our shop's checkout sends `Tessera atomicOn: stock requestId: (session requestId: orderId) send:
#sellOneFor: withArguments: { orderId }` to a TESSERA home. Sometimes it signals
TesseraUnavailable when the network blips, and the customer is left without an answer. Write the
checkout method so that it retries until it gets an answer, without ever selling twice.
