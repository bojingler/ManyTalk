# Bringing a group back

**You cannot do this in a real deployment yet.** The identity authority of a real deployment refuses to restore
(`restoring is disabled in profile …`), and switching that on is a decision that has not been taken. What this page
describes runs in tests, with real processes. Read it all the same if you make backups, since it says what a restoration will
need: above all **the trust root's key**, and a backup that is not on the disks that were lost.

A group is brought back when a majority of its nodes have lost their data for good. Where two of three still have theirs, start them: nothing
needs to be brought back. A restoration ends the old group for ever, and a new one on other machines goes on from a backup.

## What you need

- **The trust root's key.** The new group is of another *recovery lineage*, which has an issuer of its own that the root certifies. Without the root's
  key nothing can be brought back.
- **The file of a registered backup** ([deploying.md](deploying.md), "Backups of a group"), from another machine than the lost ones.
- **The identity authority's data,** as they are. It is never brought back from a copy.
- **A machine for each new node,** with a data directory that no node ever used, and with a name that no node of the old group had.
- **What is left of the old machines' disks.** They hold what was done after the backup.
- **Every machine enrolls again,** the callers' and the operator's too: a credential of the old lineage is worth nothing in the new one.

What the group did after the backup is lost, unless a disk of an old machine shows it. A request of that time is
answered with `outcomeUnknown`, and never as if nothing had happened.

## The steps

An operator's machine takes them, as a caller to whom the authority's process was told to give the right (`TesseraAuthorityMain`, `restoredBy: #('operator')`; nobody has it
otherwise, an operator who may revoke and exclude no more than others). Each is one call, in a process that may connect to the authority (`--connect 7400`):

```smalltalk
(TesseraRestorer at: 7400) standing
```

`standing` changes nothing, and tells at any time how far the restoration is and what is missing. Look at it after each step.

| | Step | What it does |
|---|---|---|
| 1 | `reserve: #(#(2 #('next-1' 'next-2' 'next-3') '<digest>')) lineage: 1` | names the new group, its machines and the backup, by the digest that `standing` shows. It answers which homes are in no backup: they are lost with this |
| 2 | `makeIssuer` | writes `issuer.l2.req` on the authority's machine. Carry it to the root, which runs `certifyIssuer: 'issuer.l2.req'`; compare the digests, and carry `issuer.l2.cert` back |
| 3 | `beginIssuer` | takes the certificate in |
| 4 | `endLineage: 1 for: 2` | **ends the old group for ever.** It cannot be taken back. The operator's own machine is provisioned for lineage 2 with it, and enrolls again |
| 5 | `lost: 'node-3' of: 1 lineage: 1` | says that nothing is left of an old machine; one call for each |
| | `keep: 'node-1' of: 1 lineage: 1 in: 'node-1' copied: true` | or that its data are there: see below |
| 6 | `recover: 2 from: '<file>' reading: { … } like: …` | brings back what the kept ones show; only where one is kept |
| 7 | `TesseraAdministrator … expect: 'next-1' roles: { TesseraTrustRecords replicaOfGroup: 2 }` | provisions a new machine, and each caller's; they enroll as ever |
| 8 | start the new nodes with `beginningFrom: '<file>'` | each takes its state from the file, once, and needs the file never again |
| 9 | `returnToService: 2 accepting: #()` | the group serves. It is refused while a node does not run; `accepting: #('next-3')` goes ahead without one |
| 10 | `settle: 2 from: '<file>' reading: { … } like: …` | has the homes say of the requests of before what became of them |

A new node that is started before steps 5 and 6 are done ends, and says what is missing. That protects you: the first one that begins settles what the
group begins from.

The old group's nodes held leases, and until the last has run out they could still have answered somebody. Steps 6 and 9 are refused until then (62 minutes, where
`leaseMillis:` is 3600000), and so is `keep:`. That an old machine is lost may be said at once.

## The disks of the old machines

Each one that you can still read may hold what was done after the backup, and lets the homes say of a request that it never ran. Two of three
settle everything; one alone brings back what it knew to be done, and no more.

- **Do not start an old node again.** It would write into its data, and they count for nothing then. A node of the old group gets no lease any more and serves nobody.
- **Copy its data directory after the wait,** when `standing` says no more that a lease may last. A copy made earlier may lack the last answers.
- **Put each copy directly under the data directory of the process** that takes the steps, under a name of its own: `node-1`. The backup's file goes beside them.
- `keep:` reads the copy and refuses one that is damaged, or of another machine. What it finds there is what `recover:` has to find: a copy that was
  changed since is refused.
- `reading: { 'node-1' -> 'node-1'. 'node-2' -> 'node-2' }` names each old machine and its directory; `like:` is what the new nodes are told, without `run`:

```smalltalk
(TesseraRestorer at: 7400)
	recover: 2 from: 'g1.n1.l1.000000001234'
	reading: { 'node-1' -> 'node-1'. 'node-2' -> 'node-2' }
	like: ((TesseraNodeMain node: 1 peerPorts: #(7411 7412 7413) clientPorts: #(7421 7422 7423) authorityPort: 7400)
		root: #TesseraStock classes: #(#TesseraStock))
```

`recover:` writes a file, `g2.l2.recovered.…`, and says its name: the new nodes begin from that one, and no longer from the backup. Where the old machines show no more
than the backup, it says so, and they begin from the backup. It may be run again with one disk more, from the file that it wrote, until a node has begun.

Reading two old machines with full logs of 48 MiB and a backup of the same took 25 seconds and 1.4 GB with `--heap-limit 1G`, and carrying out again
what the logs hold took 17 seconds for 10,000 requests, measured on a Linux machine.

## What becomes of the requests of before

- A request that is in the state that the group began from is answered as it was, with the same receipt.
- After `settle:`, one that the old machines show never to have run is answered `closedSession`: it did not happen, and the caller may ask for it under a new key.
- Any other stays `outcomeUnknown`. `settle:` says for which sessions, and why.

**A disk that is found when the group already serves** cannot change its objects any more. Say `keep:` for it, and run `settle:` with it, from the file that the group began from. Then:

- `late: 2 home: 1` lists each request that was carried out by the old group and whose change is missing, with what it asked for, and the effects that the old
  group may have sent. Look for an effect at its recipient before you do the work again: it could be sent twice. TESSERA never sends it.
- `decided: '<key>' of: 2 home: 1 because: '…'` takes one from the list when a person has decided about it. Until then the home keeps its
  result, and its session with it.
- `settle:` also names requests whose results the old group had already thrown away, a day after they ended. They stand nowhere else, so keep what it prints.
- For a machine of an earlier lineage there is `settle: 3 lineage: 1 from: … reading: … like: …`.

`giveUpBodyOf: 1`, by a right of its own, says that nobody will look at the old disks again. What is unknown then stays unknown for good, and only after it
may you destroy them.
