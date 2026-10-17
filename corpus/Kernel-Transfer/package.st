"Transfer units and transfer-result endpoints (spec §4.17–4.20, §33.5; ADR-011 C.2–C.6): the
TransferUnit descriptor of a sealed owned region, the TransferResult a transfer-mode child
answers, the single-recipient TransferReceiver through which the unit moves from escrow to its
recipient by a one-shot claim or goes to managed discard on abandonment, and TransferAbandoned.
Endpoint records live in the admission ledger until the endpoint is terminal and the producer
has settled (§4.20.4). This is the M2 slice-0 skeleton that gives the image its well-known
classes; the protocol arrives with the M2 corpus stream (ADR-011 H.3)."
Package { #name : #'Kernel-Transfer', #requires : [ #'Kernel-Ownership', #'Kernel-Concurrency' ] }
