"Transfer units and transfer-result endpoints (spec §4.17–4.20, §33.5; ADR-011 C.2–C.6): the
TransferUnit descriptor of a sealed owned region, the TransferResult a transfer-mode child
answers (root:unit:), the single-recipient TransferReceiver through which the unit moves from
escrow to its recipient by a one-shot claim or goes to managed discard on abandonment, and
TransferAbandoned, and the EndpointOutcome by which a receiver tells its state to the process that
supervises the producer (§19.12.12). A child enters transfer-result mode through BlockClosure >> futureTransferTo:
or Task class >> execute:transferTo: (Kernel-Concurrency); its settlement publishes the unit
into escrow, claim moves it, abandon or the recipient's termination discards it, or asks a producer
that has not published to cancel. Endpoint records
live in the admission ledger until the endpoint is terminal and the producer has settled
(§4.20.4). TransferResult class >> build: (§33.5) arrives with the M2 corpus stream (ADR-011
H.3)."
Package { #name : #'Kernel-Transfer', #requires : [ #'Kernel-Ownership', #'Kernel-Concurrency' ] }
