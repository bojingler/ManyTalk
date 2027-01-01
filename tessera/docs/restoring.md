# Bringing a group back

**You cannot do this in a real deployment yet.** The identity authority of a real deployment refuses to restore
(`restoring is disabled in profile …`), and switching that on is a decision that has not been taken. What this page
describes runs in tests, with real processes. Read it all the same if you make backups, since it says what a restoration will
need: above all **the trust root's key**, and a backup that is not on the disks that were lost.

**When it is the way.** A majority of a group's nodes will not run again. Where two of three machines still work with their
disks, start their nodes: nothing needs to be brought back. A disk that is whole may move to another place in the same machine. Where the
machines are gone and some of their disks can still be read, this page is for you, and those disks are worth a great deal
([below](#the-disks-of-the-old-machines)).

A restoration ends the old group for ever. A new one, on other machines, goes on from a backup.

## What you need

- **The trust root's key.** The new group is of another *recovery lineage*, which has an issuer of its own that the root certifies. Without the
  root's key nothing can be brought back.
- **The file of a registered backup** ([deploying.md](deploying.md), "Backups of a group"), from another machine than the lost ones. Keep it until
  the new group has made and registered a backup of its own.
- **The identity authority's data,** as they are. They are never brought back from a copy.
- **A machine for each new node,** with a data directory that no node ever used, and with a name that no node of the old group had.
- **What is left of the old machines' disks.** They hold what was done after the backup.
- **Every machine enrolls again,** the callers' and the operator's too: a credential of the old lineage is worth nothing in the new one. **Give
  each caller the caller name that it had** (`TesseraTrustRecords caller: 'alice' utf8Encoded`): a request belongs to that name, and under another
  one nobody can ask what became of it.

What the group did after the backup is lost, unless a disk of an old machine shows it. A request of that time is
answered with `outcomeUnknown`, and never as if nothing had happened.

## How to run a step

An operator's machine takes the steps, as a caller to whom the authority's process was told to give the right (`TesseraAuthorityMain`,
`restoredBy: #('operator')`). Nobody has it otherwise, an operator who may revoke and exclude no more than others. There are three rights, and none includes another:

| Given with | The right to |
|---|---|
| `restoredBy:` | take the steps below, `settle:` among them |
| `lossesDecidedBy:` | say that a lost change is dealt with (`decided:`, [below](#what-becomes-of-the-requests-of-before)) |
| `bodiesGivenUpBy:` | give the old machines' data up for good (`giveUpBodyOf:`) |

Whoever has one of them may look: `standing`, and `late:`.

- **Give the right to restore for the time of a restoration only.** That lasts until step 10 is done and the old backups are said to be destroyed ([below](#how-long-the-old-machines-data-are-kept)). Start the authority without it afterwards. As long as somebody has it, they can tell the homes that a request
  never ran, and a caller who believes that runs it again.
- **Somebody else decides about losses.** Whoever had a part in a restoration is refused to decide about what it lost, also where they have both rights: otherwise one person could
  bring back an old state and settle alone what became of the rest. Where a single person runs the deployment, say so with `oneHolder: true` as you start the authority. Each such decision is recorded as one of that kind.
- **Who had the homes say what stays recorded at the authority,** for as long as the deployment lives. `standing` shows it.

Each step is a process on that machine, with your application's classes in the project:

```sh
manytalk run --project tessera --kernel corpus \
    --build-dir operator/build --data-dir operator/data \
    --keys-dir operator/keys --secrets-dir operator/secrets --connect 7400 --no-step-limit \
    --eval "(TesseraRestorer at: 7400) standing"
```

Files that a step reads lie in `operator/data`. `standing` changes nothing. It tells how far the restoration is and whether a new machine may
begin. It does not know what the homes were told: for that run step 10 again.

## The steps

| | Step | What it does |
|---|---|---|
| 1 | `look: 'g1.n1.l1.000000001234'` | reads a backup's file whole, and says what is in it and whether it is registered. Take the one with the highest entry that reads whole |
| 2 | `reserve: #(#(2 #('next-1' 'next-2' 'next-3') 'g1.n1.l1.000000001234')) lineage: 1` | names the new group, its machines and the backup's file. The group can begin from this backup and no other. It names the homes that are not in it: they come back only if a disk of an old machine shows them |
| | `unreserve: 2` | takes the reservation back, as long as the old group has not ended. It goes on as before, and the next reservation gets number 3 |
| 3 | `makeIssuer` | writes `issuer.l2.req` on the authority's machine. Carry it to the root, which runs `certifyIssuer: 'issuer.l2.req'`; compare the digests, and carry `issuer.l2.cert` back |
| 4 | `beginIssuer` | takes the certificate in |
| 5 | `endLineage: 1 for: 2` | **ends the old group for ever.** Then let the operator's own machine enroll again, or no further step is answered: [see below](#after-the-old-group-has-ended) |
| 6 | `lost: 'node-3' of: 1 lineage: 1` | says that nothing can be read of an old machine any more; one call for each |
| | `keep: 'node-1' of: 1 lineage: 1 in: 'node-1' as: #copiedAfterTheWait` | or that its data are there: [see below](#the-disks-of-the-old-machines) |
| 7 | `recover: 2 from: '…' reading: { … } like: …` | brings back what the kept ones show. Leave it out where none is kept |
| 8 | `(TesseraAdministrator at: 7400) expect: 'next-1' roles: { TesseraTrustRecords replicaOfGroup: 2 }` | provisions a new machine, and each caller's; they enroll as ever. Then start the new nodes, each with the file in its own data directory and `beginningFrom: '…'`. **A home that the backup lacks begins empty,** where the nodes are told of it: what was in it is lost, and it answers the requests of before with `outcomeUnknown` |
| 9 | `returnToService: 2 accepting: #()` | the group serves. It is refused while a node does not run |
| 10 | `settle: 2 from: '…' reading: { … } like: …` | has the homes say of the requests of before what became of them. Leave it out where no old machine is kept |

- **A new node that is started before steps 6 and 7 are done ends,** and says what is missing. That protects you: the first one that begins settles what
  the group begins from.
- **There is a wait.** The old group's nodes held leases, and until the last has run out they could still have answered somebody: 62 minutes, where
  `leaseMillis:` is 3600000. `standing` says how long it still takes. `keep:`, `recover:` and `returnToService:` are refused until then; `lost:` is not.
- **`accepting: #('next-3')`** goes ahead without a machine that never began. It cannot begin later, so the group has no spare from then on: the
  next machine that is lost ends it. Use it only where that machine cannot be had.
- **To begin again,** with another backup or other machines, reserve another lineage in place of the present one: `reserve: … lineage: 2`, and so on from
  step 3. The wait begins again only where the new nodes had leases already. Every old machine that holds more than the backup is asked for again, those
  of lineage 2 too.
- **Where the chosen backup's file is gone** before the group serves, say so: `destroyed: '<digest>'`, as `standing` gives it. No machine begins with it any more, and another lineage can be
  reserved with a backup that is left, even one that lacks a home. That home is lost then, unless an old machine shows it.

### After the old group has ended

Step 5 provisions the operator's own machine for the new lineage, and says so: `provisioned operator under number 1, its secret operator.p1.l2`. Carry two
files from the authority's machine: `operator.prov` from its data directory, and the secret from its secrets directory into the operator's.
Then the operator's machine runs `TesseraTrustSetup here takeIn: 'operator.prov'`, and the steps go on.

If a step ends with `the identity authority did not answer`, look at the authority's lines before anything else: where they say that it serves lineage 2, step
5 was carried out and only its answer was lost. The two files are there all the same.

## The disks of the old machines

Each one that you can still read may hold what was done after the backup, and helps the homes to say of a request that it never ran. Two or three
settle nearly everything: what stands at the very end of a log, and what nobody had noted to be done before the machines stopped, stays open. **That can be
a request whose caller had been told that it was done,** a moment before the end, where the one machine that shows it is lost. So keep every disk that you can. One alone
brings back what it knew to be done, and no more.

- **Do not start an old node again.** It would write into its data, and they count for nothing then. A node of the old group gets no lease any more and
  serves nobody.
- **Copy its data directory after the wait.** If a disk is failing, copy it at once, and copy it again after the wait if it still reads.
- **Say truly which copy it is.** `as: #copiedAfterTheWait` is one that was made when `standing` named no lease any more, `#itsOwnDisk` is the disk itself,
  and `#copiedEarlier` is any other. An early copy may lack the last requests. It counts for what it shows and for nothing that it lacks. **Called a later one, it can
  have a request that was carried out answered as one that never ran,** and nobody can find that out for you.
- **Put each copy directly into the operator's data directory,** under a name of its own: `node-1`. The backup's file goes beside them.
- `keep:` reads the copy and refuses one that is damaged, or of another machine. What it finds there is what `recover:` has to find: a copy that was
  changed since is refused.
- `reading:` names every old machine that is kept, each with its directory; `like:` is what the new nodes are told, without `run`:

```smalltalk
(TesseraRestorer at: 7400)
	recover: 2 from: 'g1.n1.l1.000000001234'
	reading: { 'node-1' -> 'node-1'. 'node-2' -> 'node-2' }
	like: ((TesseraNodeMain node: 1 peerPorts: #(7411 7412 7413) clientPorts: #(7421 7422 7423) authorityPort: 7400)
		root: #TesseraStock classes: #(#TesseraStock))
```

`recover:` writes a file, `g2.l2.recovered.…`, and says its name: the new nodes begin from that one, and no longer from the backup. Where the old machines show no
more than the backup, it says so, and they begin from the backup. **Keep that file** beside the backup. If it is lost, the same call with copies
that show what it held writes it again.

- **One more disk turns up before a node has begun:** `keep:` it, and run `recover:` again from the file that it wrote, with every kept machine in `reading:`.
- **One turns up after that:** go on, and use it in step 10. The new nodes begin with what the first one began with.
- **The old machines contradict each other or the backup:** the step says so, and names which lack something and which show it. One of them was started again, is an older copy, or was changed. Find out which, and say `lost:` of that one.
- **Two attempts:** where machines of two lineages are kept, the group can go on from one of them. `recover:` asks you to name it
  (`recover:lineage:from:reading:like:`), once you have said of every machine of both what became of it. What the others show can be listed later: step 10 with
  `settle:lineage:from:reading:like:` says which file it needs for that, the last state that both histories have in common.

Reading two old machines with full logs of 48 MiB and a backup of the same took 25 seconds and 1.4 GB with `--heap-limit 1G`, and carrying out again
what the logs hold took 17 seconds for 10,000 requests, measured on a Linux machine.

## What becomes of the requests of before

- A request that is in the state that the group began from is answered as it was, with the same receipt.
- After `settle:`, one that the old machines show never to have run is answered `closedSession`: it did not happen, and the caller may ask for it under a new key.
- Any other stays `outcomeUnknown`. `settle:` says for which sessions, and why. It may be run at any time again.

**A disk that is found when the group already serves** cannot change its objects any more. Say `keep:` for it, and run `settle:` with it, from the file that the
group began from. Then:

- `late: 2 home: 1` lists each request that was carried out by the old group and whose change is missing, with what it asked for, and the effects that the old
  group may have sent. Look for an effect at its recipient before you do the work again: it could be sent twice. TESSERA never sends it. Below them stand those that were decided.
  Where the group began from a backup that was made before a decision, the authority still knows that, and the list says so. `decidedAsBefore: '<key>' of: 2 home: 1` gives the home that decision, by the same right.
- `decided: '<key>' of: 2 home: 1 because: '…'` marks one as decided, by the right that `lossesDecidedBy:` gives. It stays on the list for good, and the authority keeps who decided. Keep the reason yourself: of that
  there is a digest alone. Until somebody has decided, the home keeps the request's result, and its session with it. Where the list says that no home has confirmed a decision, it isn't known to have been
  carried out, and the request is still open.
- `settle:` also names requests whose results the old group had already thrown away, a day after they ended. They stand nowhere else, so keep what it prints.
- For a machine of an earlier lineage there is `settle: 3 lineage: 1 from: … reading: … like: …`.

## How long the old machines' data are kept

The old machines' disks hold what the homes did after the backup, readable by anybody who has them. TESSERA never deletes them. **When nothing needs them any more, `giveUpBodyOf: 1` says so,** by a right of its own
(`bodiesGivenUpBy:`), and only after it may you destroy them. It cannot be taken back: what is unknown then stays unknown for good. After a second restoration there are two old groups, and each is given up by its own step.

**`standing` tells you beforehand** whether the data of each old group may still be needed, and why. `giveUpBodyOf:` is refused for the same reasons:

| Refused while | Why | What to do |
|---|---|---|
| a restoration is under way, from `reserve:` until the new group serves | the new group may begin from them | finish it, or take the reservation back (`unreserve:`) |
| a home has not said that it knows what became of every request that those machines may show | they may be all that shows it. Where the old group began with more than the present one did, those are the requests of the groups before it too | step 10. What those machines show of an *earlier* group's requests, step 10 does not tell, and the refusal says so: only another restoration that reads them brings it back, from the backup that the old group began from or an older one. Where nothing more is to come back, `giveUpUnaskedTheBodyOf: 1` |
| nobody has said what became of an old machine, and something above or below is open | its disk may be there | `keep:` or `lost:`, as in step 6 |
| a later group began without a home that the old group may have had | they may be all that shows what was in it, also where the home is served again, begun empty | another restoration that reads them, or `giveUpUnaskedTheBodyOf: 1` |
| a backup may still be restored that is not known to hold what became of those requests | a group that began from it might need them again | a new backup, and say that the old ones are destroyed, as below. **You can change this rule** |

**To be done with the old backups,** once the refusal names backups and no longer homes, for every old group: step 10 needs the file that the group began from, and another restoration an old backup.

1. Let the new group make a backup: its nodes do, where you told them `backsUpEvery:` ([deploying.md](deploying.md#backups-of-a-group)). Copy its file into `operator/data` and read it (`look:`).
2. Say that the older ones are destroyed, all at once, by the right to restore, with the file of the new one:

```smalltalk
(TesseraRestorer at: 7400) destroyedAllThatIsReplacedBy: 'g2.n1.l2.000000005678'
```

It reads that file whole, and then counts every backup as destroyed that the new one can stand in for: each earlier state of the same history, where it holds no home that the new one lacks. Nobody can restore them any more, whatever files are left.
Those that the nodes had deleted by themselves are among them, which nobody had told the authority.

3. **Look at those that are left.** The answer says how many the new one cannot stand in for, and `standing` lists them. Where the group began from an older backup than the newest, the newer one may hold requests that this group never saw, and be all that shows them. The same holds of one that
   has a home with which the present group did not begin. `destroyed: '<digest>'` says of a single one that it is destroyed.
4. Destroy the files last: of each backup that counts as destroyed, with its copies, and the one that `recover:` wrote.

A node that could not reach the authority registers its backup later, perhaps once the old data are gone. `standing` marks such a one: **do not restore it while there is another.**

### If your own rules forbid keeping them that long

Whether backups are waited for is a policy of your deployment. It is set in one place, on the identity authority's machine while the authority's process does not run, as the session rate is
([deploying.md](deploying.md#the-identity-authority)):

```smalltalk
TesseraTrustSetup here keepOldData: #untilSettled
```

| Policy | The old machines' data are kept |
|---|---|
| `#whileABackupNeedsThem` | until every home knows what became of the old group's requests, and every backup that may be restored is known to hold it. This holds unless you state the other |
| `#untilSettled` | until every home knows it. No backup is waited for |

It holds for the whole deployment, until you state it again. The authority says which one holds each time it starts, `standing` shows it, and the authority's journal records each change.

- **What `#untilSettled` may cost:** if the new group is lost too, and you go back to a backup that does not hold what became of those requests, they are `outcomeUnknown` again, for good. `giveUpBodyOf:` names such
  backups as it goes ahead. Make a new one soon, and destroy them as above.
- **What no policy changes:** nothing is given up during a restoration, and `giveUpBodyOf:` waits for the homes as long as anything may be left of an old machine.
- **If the data have to be gone by a date,** `giveUpUnaskedTheBodyOf: 1` goes ahead on any day outside a restoration, under both policies and whatever is open. It asks the homes for a minute at most, and says which have not said that they know everything, and which backups
  may lack it. No date is watched for you.
- **Who gave what up, whether unasked, and what that left** stays in the authority's journal.
