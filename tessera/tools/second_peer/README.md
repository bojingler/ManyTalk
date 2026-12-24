# The second peer

A second implementation of TESSERA's machine trust (TESSERA §6.5), in Python over OpenSSL. The gate
of TESSERA §7.10 runs it against the product: two peers that share no code above the primitives. It
is written from the specification and its edition 16 alone, by an author who read neither the
product's code nor its documents, and it must stay so: a change that copies from the product, or
that is made only to agree with it, takes the worth from the gate. It is a test peer. No deployment
uses it.

It needs a Python that is linked to OpenSSL 3.5 or later, and nothing else. It was run with Python
3.14 and 3.15, over OpenSSL 3.5 and 4.1. `python3 -m second_peer probe` says what is lacking, and
the tests that need it skip and say so.

## Running it

`two_peer_run.py`, beside this directory, runs it against ManyTalk's port, all cases. By hand, from
`tessera/tools`, one process for one side, on 127.0.0.1 alone:

```text
python3 -m second_peer root      --out root.json
python3 -m second_peer found     --dir issuer --root root.json --deployment HEX --lineage 1
                                 --administrator HEX
python3 -m second_peer provision --dir issuer --root root.json --side one.json --machine HEX
                                 --role replica:3 --authority HEX
python3 -m second_peer issue     --dir issuer --side authority.json
python3 -m second_peer listen    --side authority.json --issuer issuer --connections 1
python3 -m second_peer enroll    --side one.json --port PORT
python3 -m second_peer connect   --side one.json --port PORT --peer HEX --peer-credential HEX
                                 --role replica:3 --peer-role replica:3 --key-update
python3 -m second_peer order     --dir issuer --caller HEX --key HEX --machine HEX
python3 -m second_peer rotate    --side one.json --port PORT --order HEX
```

`withdraw`, `revoke`, `advance`, `raise-floor` and `state` are the issuer's other acts, `sign` and
`verify` make and check a signed statement, `relay` is a machine in the middle, and `variants`
lists the hostile variants. `--help` after any of them gives its arguments.

Each process prints one JSON object a line. `listening` has the port. `opened` has the peer, its
role and the binding. The last line of a connection is `done`, with its `outcome`, or `refused`,
with the `check` that refused and `why`. The exit status is 0, or 3 after a refusal, or 2 when
nothing could start.

After an opening the initiator sends frames, and the responder sends each back as it is. A frame is
a length of four bytes, big-endian, and that many bytes, at most 1 MiB. The specification fixes no
message inside a channel, so this is the gate's own convention.

Its tests are `tessera/tools/tests/test_second_peer.py`, which `python3 -B -m unittest discover -s
tessera/tools/tests` runs. With `TESSERA_OFFICIAL_VECTORS` naming a directory that has the whole
files of the primitives' standards (`acvp/` and `composite/`, as the sources in
`tests/data/second_peer_primitives.json` name them), they run all of their cases for the suite.

`--transcript DIR` writes one file for each connection: every byte string that passed above TLS in
either direction, the signed objects in it with their signature values, and the exporter's label,
context and value. It holds no private key and no secret.

## The files

A side is one JSON file that only its owner can read (mode 600, or it is refused). Byte strings are
hexadecimal, numbers are numbers. A harness can write it for either implementation.

| Field | What |
|---|---|
| `profile`, `deployment`, `lineage`, `machine` | the names that every context carries |
| `trust_root` | the public key of the trust root, 48 bytes |
| `authority` | the machine identity of the issuer's machine, for an enrollment and a rotation |
| `provisioning`, `enrollment_secret` | what the machine was provisioned with |
| `private_key` | 64 bytes as RFC 10073 serializes them: the ML-DSA-65 seed, the Ed25519 key |
| `credential`, `issuer`, `floor` | the signed objects that it holds, each as `[tbs, signature]` |
| `peers` | for each machine, the identity of the credential under which it was last met |
| `rotation` | the `order` and the new `private_key` of a rotation that has no answer yet |
| `pools` | `callers` and `others`: smaller pools of channels than the profile's, for a test |

The process replaces the file whole at each change. An issuer is a directory of two files:
`keys.json` has its private key and the enrollment master secret, and `state.json` has the rest and
no secret.

## Hostile variants

`--hostile NAME`, which may be repeated, makes `listen`, `connect`, `enroll` or `rotate` do one
thing otherwise. The last line lists under `played` the variants that had an occasion: one that is
missing there has shown nothing. `variants` prints for each who can play it and the check at which
this implementation refuses it. The other implementation may name the check otherwise. It must
refuse.

| Case of TESSERA §7.10 | Variants |
|---|---|
| Suite conformance: classical key agreement, or an algorithm outside the suite | `group-classical`, `group-beside`, `suite-other`, `scheme-other` |
| Suite conformance: a component signature missing. Both components are used | `credential-`, `floor-`, `proof-`, `issued-` and `request-`, each with a half and a change, as listed below |
| Suite conformance: the suite, the profile, the lineage or an identity altered | `context-suite`, `context-profile`, `context-lineage`, `context-deployment`, `context-initiator`, `context-responder`, and in the binding alone `bound-suite`, `bound-profile`, `bound-lineage`, `bound-deployment`, `bound-initiator`, `bound-responder` |
| Two independent peers: a role not held | `role-not-held`, `role-not-held-responder` |
| Two independent peers: the three uses of a hash | `composite-sha384`, `digest-sha512` |
| Two independent peers: a wrong secret | `secret-other` with `--secret-of FILE` |
| The carrier grants nothing: no valid proof | `silent`, `proof-side`, `proof-binding`, `proof-own`, `proof-peer` |
| The carrier grants nothing: other certificates, with which the channel opens | not hostile: `listen --certificate other-name`, `expired` or `issued` |
| The carrier grants nothing: another signature scheme of the responder | `scheme-other-responder` |
| The carrier grants nothing: a machine in the middle | the command `relay` |
| R9.4: no ticket, no resumption, no early data | `ticket`, `early-data`, and `tickets-given`, which changes nothing |
| Pending connections | `silent` with `connect --times N` |
| An opening that is too long | `length-over`, `length-at-bound` |
| No message before both proofs | `early-message` |
| The pool for callers | not hostile: `connect --times N --hold SECONDS` in the role of a caller |
| A missed rotation, exclusion, an old credential | `refused-credential`, with `revoke` or `raise-floor` at the issuer |
| A lost answer, and a crash in the transition | `lose-answer`, `stop-before-commit` |
| The secret is not enough, a secret taken, a lost key pair | `key-other` |
| A wrong secret | `code-wrong`, `secret-other`, `number-earlier`, `request-other-machine` |
| A request that is not of this connection, and a replayed opening | `recorded` with `--recorded TRANSCRIPT`, `request-binding`, and `relay` |
| A false issuer | `false-issuer`, `issued-other-issuer`, `recorded`, and the variants of the proof |
| Nothing else on the connection | `message-behind-request`, `message-behind-answer`, `message-with-answer` |
| Both halves are needed | `code-wrong`, `secret-other`, `old-signature-missing`, `old-signature-other`, `key-other` |
| No order, no rotation | `order-unknown`, or `--order` with one that is used, withdrawn or another machine's |
| Two requests at once | not a variant: `rotate --two-keys` |
| A refusal taken as proof that a rotation committed | `enroll-while-rotating` |

The halves: `credential-mldsa-missing`, `credential-mldsa-altered`, `credential-ed25519-missing`,
`credential-ed25519-altered`, `floor-mldsa-missing`, `floor-mldsa-altered`,
`floor-ed25519-missing`, `floor-ed25519-altered`, `proof-mldsa-missing`, `proof-mldsa-altered`,
`proof-ed25519-missing`, `proof-ed25519-altered`, `issued-mldsa-missing`, `issued-mldsa-altered`,
`issued-ed25519-missing`, `issued-ed25519-altered`, `request-mldsa-missing`,
`request-mldsa-altered`, `request-ed25519-missing` and `request-ed25519-altered`.

**What no peer can play alone.** A run needs the product on the other side for all of it, and more
than one connection of one peer for these: every case that has a group commit, a home, a lease or a
move in it; renewal, and how a machine learns of an order, because edition 16 fixes no bytes for
them; a shared secret of one component changed (**Both components are used**), which needs a hand
inside the key schedule; the composite as a signature scheme of TLS, which OpenSSL does not have,
and a responder that uses a scheme which nobody offered, which OpenSSL will not play; a certificate
that chains to a real public authority; the search of logs, checkpoints and backups for keys; a
stop at each point inside a transition or an installation of the product; and a change of suite.

## How it reads the specification

Where the specification or edition 16 leaves a choice or a doubt, this is the reading taken. The
two implementations can differ exactly here.

**The opening.**

- *The initiator knows the responder's credential beforehand.* R9.4 has the initiator send its
  whole opening first, and its proof names the responder's credential, which it has not received
  yet. It takes the identity from `peers`: given by hand, or learned from the last opening with
  that machine in either direction. Without one it refuses to connect (`peer-unknown`). A responder
  that has changed its credential since refuses the opening (`proof-peer`) and says nothing.
  With `--initiator-names nobody`, `listen` and `connect` take the other reading: the initiator's
  proof carries `null` there, as the responder's does to an enrollee. ManyTalk's port reads it so.
  Both sides of a run must read it alike, and only the administrator of the specification can say
  which is meant. This implementation keeps its own reading unless it is told.
- *A ClientHello that offers anything beside the one version, group, suite and scheme is refused*,
  and so is one with a pre-shared key or early data. A stock TLS responder would pick what it knows
  and go on. What offers no algorithm is let pass: `psk_key_exchange_modes`, a session identifier
  and the other signs of middlebox compatibility. This peer sends them, unless `--plain-hello` is
  given.
- *Tickets that a responder gives are ignored.* The initiator never uses one.
- *The initiator looks at nothing in the certificate*, and so not at whether it is self-signed.
- *The order of checks* is the context, the issuer's credential, the floor, the peer's credential,
  its role, whether it stands, whether the side's own credential stands, and the proof.
- *The responder judges first and sends its opening afterwards.* To a peer that it refuses it sends
  nothing, not even its newer floor.
- *A side without a floor statement refuses at once*, and does not take its first one from an
  opening.
- *A floor statement is verified whatever its sequence.* One that is not higher and not genuine
  refuses the opening. One that is genuine and not higher is ignored.
- *A revocation dropped too early is seen only in part.* A floor lists identities and no epochs.
  This peer refuses an omission where the epoch did not move, or where the credential is its own.
- *A later floor that no longer retires a suite is refused.*
- *Any issuer credential that the trust root signed for the lineage is taken*, and none is pinned.

**The records.**

- An unsigned integer is one of at most 64 bits. A bignum there is malformed.
- A sorted array ascends strictly, so a role, a revocation or a suite named twice is malformed.
- An `MCRED` with no role is well-formed and may act in none.
- A floor with more than 1,024 revocations is malformed for its reader, too.

**Enrollment and rotation.**

- *The enrollee knows the identity of the issuer's machine*, because its context must name it.
  TESSERA §6.5.3 does not list it among what provisioning gives.
- *A first enrollment over a key that this issuer has certified before, for any machine, is
  refused* and marked. Checks 6 and 7 of R9.5 alone would grant the old key of an excluded machine
  once the epoch had advanced, and TESSERA §7.10 wants it refused.
- *A refusal because the floor revokes the credential that would be issued sets no mark*: it is
  under neither of the two rules that §6.5.3 names for the mark.
- *A repeated request gets the same signed bytes.* If the roles of the record have changed at the
  same epoch, it gets a new credential: R9.5 counts the roles among what determines a credential.
- *Bytes behind a request refuse it* if they have come before it is judged. Bytes behind an answer
  close the connection and are reported. The answer stands.
- *A rotation signs its floor before it issues.* Where that floor makes the issuer advance its
  epoch, the credential is at the new epoch.
- *A forced rise issues to no machine first*, because no bytes of a renewal are fixed. The machines
  enroll again. Whether a rotation period has passed before `raise-floor` is the operator's to
  know.
