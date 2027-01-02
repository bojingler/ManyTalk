# TESSERA changelog

What changed in TESSERA on ManyTalk, by milestone, the newest first. TESSERA has no release of its
own. It was developed on the branch `TESSERA` until it was merged into `main` after ManyTalk 0.10.0
(decisions T5, D256), and is maintained there. Each milestone lists what the
project `tessera/` gained and, apart, what changed **under the hood** — ManyTalk's kernel, crates
and commands, the hood items H1 to H18 —, which ManyTalk's own
[CHANGELOG.md](../CHANGELOG.md) tells by subject. The reasons are in the design record
[ADR-T01](../docs/maintain/adr/ADR-T01-tessera-remote-objects.md): its notes of each milestone and of each
hood slice, and the decisions T1 onward. What comes next is [ROADMAP.md](ROADMAP.md).

## Since the slice 6o

### Many callers no longer end a node (2027-01-02)

A node took up to 1,024 callers, whatever the operating system allowed its process to open. Linux usually allows 1,024 files and connections, a Mac often 256. When callers had them all, the node could not open its own log any more and its
process ended; the group went on under another leader, where the same could happen. It took about 1,000 callers at a time on Linux, and about 230 on a Mac. Now a node and the authority keep 160 for themselves, take as many callers as are left, and say at their start how many that is
([deploying.md](docs/deploying.md), "Callers at a time"). Below 176 they do not start, and say what they need.

**If you have many callers, raise the limit.** With the usual ones a node now takes fewer callers than it did until it ended: 864 on Linux, where it was about 1,000, and 96 on a Mac with 256, where it was about 230. With `ulimit -n 1184` or more it takes all 1,024.

- **Under the hood** (H18): `NetSocket class >> descriptorLimit`, how many files and connections a process may open.

### What a key's hash writes is undone (2027-01-02)

A home asks a key of a `Set` or a `Dictionary` for its `hash` when it applies an entry, and your class may define it. One that wrote something there changed the key at each node by itself, and could reach into the home. Now whatever
such a `hash` writes is undone, at every node alike. A `hash` that only reads, as it should, answers as before.

### What a killed write leaves goes (2027-01-02)

A node that is ended while it replaces a small file leaves another beside it, `.<name>.replacing-<process>-<number>`. The ones in the directories of its voter's log went at its next start, and those beside its backups and in its
data directory itself stayed. They go now too, by exactly that form of a name.

### A request that asks for too much memory is refused (2027-01-02)

A request, or a query, may allocate 256 MiB while it runs, whether it keeps what it makes or not. Past that it is `NotAdmitted(LimitExceeded(privateAllocation))`, a query `Unavailable`: nothing is recorded, and the home
serves the next one. Until now ManyTalk ended the process of such a turn. Its caller heard only that the outcome is not known, and the other homes of the node had a full heap meanwhile. No request that the
[profile](docs/profile.md) admits needs as much: the largest that we could write takes 185.8 MiB. The rule of a write-once binding is within this bound and the one on work.

- **Deeply immutable copies** have 4 MiB together in a request, by the size in which they are stored, also where a child transaction that made them is discarded. The home makes them, so they don't count toward the 256 MiB, and a hundred copies of 4 MiB could end a node's turn before.
- **The `hash` of a key's own class** was asked without any bound while such a copy, or an object of another home, was made. One that never ends held its home for ever. It is within bounds like a request's now, and from its second copy on a
  request asks each of these keys once itself, which counts toward its own work.

### A backup leaves the disk to the voter more often (2027-01-02)

A node writes a backup in pieces of 1 MiB now, each synced, where it synced up to 8 MiB at a time. The voter writes its log to the same disk, and waits for less of a backup there. The files are
the same as before. Nobody has met a group that lost its leader over this; on a slow disk the waits would be longest.

A node whose identity authority goes away while it has a backup registered hears so at once, and no longer after 10 seconds. The project's test of it takes 5 seconds and not 15, which was more
than `manytalk test --parallel` allows a test unless it is told.

### A request that could run twice, or end its home (2027-01-01)

Either of two rare things was enough, with a second request to the same home in the same moment, in 0.11.0 and 0.11.1. ManyTalk 0.11.2 has this repair too:

- **A node lost the lead while it evaluated a request, and had it back before the request was committed:** some seconds at least, as after a network that was gone for a moment.
- **A node ran out of memory at the end of a request,** after its entry was committed and before the home had applied it.

What the home did next rested on a state of before. If an object had changed meanwhile, every node refused the entry for good, also after a restart, and the home with it. If not, a request that the caller had sent again was carried out a second time. An instruction whose effect was done already could be sent to its recipient again.

- **Now a home commits only what it read after it was made ready, in the term in which it was, and a node's voter refuses everything else.** A caller then hears that the outcome is not known, or for a question that the home is unavailable, and asks again, as ever.
  It holds at a node that runs this version. In a group in which others still run 0.11.0 or 0.11.1 it can happen while one of those leads.
- **A search by machine keeps it so:** for each kind of work that a home does, and at every single contact of the home with its log, another leader steps in, the memory ends, both, or the log has no room. Every entry is then judged on the state before it.
  It finds each cause that we know of where its repair is taken out, and found two that nobody knew.
- We know of no deployment in which any of it happened.

### What storing a field costs (2027-01-01)

- **A request that stores or publishes many fields holds its home five times shorter than before.** Each field was asked for its class's superclasses at every pass, in ManyTalk code that runs uncompiled inside a request.
  Now each class is asked once. On a Mac, 75,200 empty fields stored in Arrays take 0.35 s instead of 1.6 s, and published by `publishDeeplyImmutable` 0.45 s instead of 2.2 s. ManyTalk 0.11 has the slow way.
- **It was found by counting, not by a complaint:** this work of the home is not counted in the bound of a request's work, so a request within every bound could hold its home for a minute (9,000 Arrays of 376 fields: 57 s). It is 8 s now.
  The home answers nobody else meanwhile.

### How long old machines' data are kept (2027-01-01)

Restoring stays switched off. For a deployment whose group was brought back from a backup:

- **The old machines' data are kept while a backup needs them.** `giveUpBodyOf:` is refused as long as a backup may be restored that is not known to hold what the homes settled, since a group that began from it might have to read those machines again.
  Until now the guide alone said so. The refusal names the backups, and what can be done; `standing` says the same beforehand.
- **Each deployment can change that rule,** since its own rules may forbid keeping the data that long: `TesseraTrustSetup here keepOldData: #untilSettled`, on the identity authority's machine, in that one place. The authority records each change, says at its start which rule holds, and
  `standing` shows it. [docs/restoring.md](docs/restoring.md) says what the shorter one may cost.
- **The authority judges whether old data may go,** and no longer the operator's tool alone. It knows from the homes' own words up to which entry each has settled everything, and compares a backup's last entry with that, not the time at which it was made. An old machine of which nobody has said what became of it counts as one that may be kept.
- **One step for all old backups:** `destroyedAllThatIsReplacedBy: '<file>'` says of every backup that this one can stand in for that it is destroyed, and how many others there are. Until now `destroyed:` had to be said of each.
- **`giveUpUnaskedTheBodyOf:` goes ahead on any day outside a restoration, as before, and says what it leaves:** the homes that have not said that they know everything, and the backups that may lack it. The authority's journal keeps that.

### A stored class whose variables changed places (2027-01-01)

- **A node does not start with a class whose instance variables have another order or other names** than those with which it stored the class's objects. It says both. Until now only their number was looked at:
  with two variables swapped the group started, and each value stood in the other's place; what a request wrote then would have stayed so. **ManyTalk 0.11 does not look at them either.** Each node keeps the names in the file `classes` of its data directory from its
  first start with this version on. [docs/deploying.md](docs/deploying.md) says what to do where a variable only gets another name.

### Who may do what in a restoration (2027-01-01)

Restoring stays switched off. What a deployment will need when it is switched on:

- **Deciding about a lost change needs a right of its own** (`lossesDecidedBy:`), which nobody has unless told, and whoever had a part in the restoration is refused even with it. Until now the right to restore was
  enough, so one person could bring back an old state and settle alone what it lost. A deployment that a single person runs says so when its authority is started (`oneHolder: true`), and the record of a decision shows it.
- **What was decided stays on the list,** marked so, also when the request's session is long gone, and in a group that began from a backup made before the decision. Until now it was taken from the list, and lost with the session.
  Nobody decides a second time. A decision stands once the home has carried it out; until then the list shows the request as open, and who ordered what about it.
- **The authority records who had a home say what became of earlier requests,** before the home does it, under each request key, and keeps that for good; `standing` shows it. A home's log had the evidence's digest alone.
- **Whoever has one of the three rights may look.** So the checked way to give old data up (`giveUpBodyOf:`) no longer needs the right to restore, which is best given for the time of a restoration only.
- **Old data cannot be given up while a restoration is under way,** from the reservation of the new group until it is in service. Until now it was enough that some later group had once been in service: in the middle of a
  second restoration the disks could be given up that alone still showed acknowledged work. A reservation can be taken back before the old group has ended (`unreserve:`).
- **An old machine's checkpoint counts for that machine** when it is judged whether a request never ran. Where the others had shortened their logs, such a request stayed unknown for good. A majority has to lack it, as before.
  A checkpoint of another timeline of the home, as a fork will have, or of another lineage, says nothing here. A home of a timeline that is not the first names it in its checkpoint from now on; no such home exists yet.
- **A checkpoint that lacks what is shown to have ended is refused,** and nothing is concluded from any of the machines. By itself it would have passed a request that ran for one that never did.

### A caller goes to the node that leads (2026-12-31)

- **`TesseraNodeCaller` begins a request at the node that answered last**, and follows a redirect to the leader without a wait. It began
  each one at node 1 and waited 100 ms after a redirect, so that a commit took 146 ms where another node led, and 33 where node 1 did;
  it takes 32 now whichever leads (a Linux machine, three nodes, 100 commits in a row by one caller). A node that is out of reach is
  tried once, and not at every request. Only a second redirect in a row waits, since two nodes can name each other during an election.

### A leader that stood against itself (2026-12-31)

- **A home no longer stops answering after an election under load.** On a slow machine a node could be elected, and at once stand for the next term, since it had asked for that before the votes came.
  It led no more without a word, and a home whose entry waited then answered nobody (`no answer from the home within 50000 ms`) until another entry of the group was committed. No data were lost, and nothing ran twice.
  **ManyTalk 0.11 has this fault.** It does not end by itself there. A request to another home of the group ends it at once, and so does starting the nodes again, one after another (tried with 0.11.0); the
  requests that waited are then answered rightly under their keys. The nodes say nothing of it: only the callers see that no answer comes.
- Groups under load elect a leader less often: it was mostly this that ended a leader's term.

### Updating from ManyTalk 0.11 (2026-12-31)

- **A group is updated one process after another and goes on meanwhile, but a node cannot go back.** Its voter keeps on disk how far its
  log is committed, which 0.11 does not know: started with 0.11 again, the node says that a record fails its checksum, and
  ends. Nothing is damaged; it starts with the newer version. [docs/deploying.md](docs/deploying.md) says how to update.
- **A tool tries it before every release:** `tessera/tools/update_run.py`, twelve cases with real processes ([docs/update-run.md](docs/update-run.md)). From 0.11.0 every one
  lost nothing, on macOS, Linux and Windows.

### The log of a node with several homes (2026-12-31)

- **It is shortened as far as every home's checkpoint reaches.** Until now a node with two or more homes often dropped nothing, because
  another home's checkpoint was a little older, and its log grew until the storage was nearly full. No data was lost.

### A home that is added later (2026-12-31)

- **A home added to a deployment that has run for a while opens.** Once the group had compacted its log, the replicas of a new home
  found neither the log's beginning nor a checkpoint of their own: the home never opened, its callers were sent from node
  to node, and the group compacted its log no more, since one home had no checkpoint. Now such a home begins where the
  log begins. A node still never takes a home for new whose checkpoint is missing, and a leader that cannot tell the two
  apart sends no checkpoints to another node.
- After an update from ManyTalk 0.11 or earlier a node records at its first start which homes it holds. Start every node once
  before you add a home.
- The nodes may be started with the new home one after the other. A node that still runs without it keeps the group's log from that
  home's first entry on. A version before would have let the entries go.

### What crosses is told by its class (2026-12-30)

- **An instance of a subclass of `Array` no longer arrives as a plain `Array`.** It is refused, as the guide had always
  said: as an argument before anything is sent (`TesseraEncodingError`), as an answer with `#resultNotAValue`. The same
  holds for a declared value whose class answers true to `isNil`, `isString`, `isArray` or the like, or that has a
  method `tesseraStructure` of its own. A "null object" arrived as `nil`, and stayed in a field as `nil`. The encoding
  asks no object any more what it is, but looks at its class. A program that sent such objects now gets an error where
  it silently got something else. Found by cases of ManyTalk's on stand-ins.
- One question is left on purpose: an instance of a `RemoteObject` subclass is asked `isRemote`. A stand-in answers it
  from the kernel, and a home does not open with a class that defines it. A class that no home has, and that claims to
  be a stand-in, crosses as the reference it names, which anybody can build.
- **An object that lies about its class is refused, published and reported as what it is.** A class may override
  `class`, and its class side `name`. An answer of such a class reached the caller as a bare error instead of
  `#resultNotAValue`, and the keyed request was not recorded, so that a retry was evaluated again, though nothing
  changed in the home; a remote object of one could not be published, or was published as an object of another class.
  The same holds for an application's error whose class overrides `class` or `messageText`. Found by a second reader's
  cases.

### A checkpoint that ends at a voter's last entry (2026-12-30)

- **A voter starts again whose last entry gave way to a leader's checkpoint that ends at the same place.** Its record went
  on naming the entry of the earlier term until the next validation, and a process that ended before that did not start
  again: `names entry … in another term: it stops`. No data were lost, but the node stayed out of its group. A directory
  that was left so is put in order as it is opened.

### Towards restoration from backups (TM9, from 2026-12-30)

- **A voter keeps on disk how far its log is committed.** It writes this into a record that every entry updates anyway,
  and once more where 100 to 200 ms pass without a further entry: at most five writes a second more, and none under
  load. A later restoration can then recover what was committed from a single machine that is left; without it, only
  what the last checkpoint holds. Nothing that runs reads it yet.
  A data directory written before is read as it is. A node that has run with this version does not start with an older
  ManyTalk over the same directory; the identity authority does.
- **After a leader's checkpoint a voter reports nothing that it did not validate.** One that had led alone, and whose
  lease ended while the checkpoint took the place of what it had written, reported the entries that came next as
  eligible, and the leader counted it. Nothing rests on that rule before there are restorations.

- **A directory without the identity of its storage does not start.** A node that found its log and neither copy of the
  identity drew a new one and ran on; the identity authority then refused it. It stops now. So a node can be moved to
  another disk of its machine: `deploying.md` has the steps, the last but one of which makes the old copy unusable.
- **A node whose group has several homes notices a checkpoint that is gone.** With one home it always stopped. With
  several it ran on without the one, and as the leader could pass the gap on: a node that had fallen behind took
  its checkpoints and let go its own older one of that home. The log's base names the homes it rests on now, and a
  checkpoint that lacks a home which its receiver holds one of is refused.
- **A power failure within the append after a shortened log no longer looks like damage.** Files that had been emptied and
  deleted could stand there again, and the half written record was then not the last one of the log. The node did not
  start, though nothing was lost.
- **The guide says what a node does that finds damage as it starts:** its process ends, with the reason on its standard
  error. It said that the process runs on, which holds for damage found later.
- **What the old machines still show can be judged** (package `Tessera-Recovery`): which entries of a fenced lineage's log
  were committed, which were provably not, and which stay unknown, from what each voter left behind; and from that, for a
  request key, whether it completed or was never admitted. Bytes at a majority show nothing, a missing record shows
  nothing, a wiped machine is no empty log, also where its node was started once more, and evidence that contradicts itself is refused whole. An entry beside one of another
  term that is shown committed at its place was never committed, and neither was what follows it in its log. It is the judgement
  alone: nothing restores yet.

- **The identity authority can keep several recovery lineages.** It registers backups on the word of a replica, reserves a new
  lineage, ends the old one in a single record, confirms a backup to one storage of a machine once, and records the return to
  service with the places that stay empty. Fencing a lineage, and giving up what its machines retained, are two rights that
  nobody has unless the deployment names callers. **Restoring stays switched off in the profile**, and an authority with keys
  refuses it altogether: no node takes part in it yet.

- **A home knows what a restoration leaves it ignorant of.** Restored from a backup, it answers nothing until its fence is
  installed, and admits nothing until its recovered baseline is declared. A request of before that it has no record of is
  `#outcomeUnknown` from then on, never "not admitted" and never run again, until something proves what became of it. Until the
  return to service new requests and reads get the reason `Unreconciled`.

- **A backup of a group can be made and checked, and a new machine can begin from it,** as objects in the image.

- **A running node makes backups of its group** (`TesseraNodeMain backsUpEvery:keeping:`; `deploying.md`, "Backups of a group"). Each is one
  file, which the identity authority registers. A task beside the voter's loop makes them from the voter's files, so that the group works on
  meanwhile. No group can be brought back from them yet.

- **New machines can begin from such a backup,** in a test: three nodes that lost everything give way to three others, which take the backup's
  file (`beginningFrom:`), wait until nothing of the old group can still write, and serve. A request of before the backup is answered as it was, a later
  one honestly as unknown, unless the disks of old machines are left: the operator says what became of each, and the new group begins from what
  they show committed beyond the backup, and says of a request that never ran that it did not. **The switch stays off:** a real deployment's authority refuses to restore. [docs/restoring.md](docs/restoring.md) says how it goes and what it needs, the trust root's
  key above all.

- **A node starts again after a home was added.** One that had kept the deployment's facts from before went on naming the old number of homes and
  ended with `the deployment has no home 2`; it asks the identity authority again now.

- **In simulated time a whole group is restored from its backup,** while the old one runs on until its leases end, and with machines
  that fail in between.

- **What the old machines still show comes back.** A backup ends where it was made. The new group begins with everything after it that
  the old machines show to be committed: its requests are answered with the receipts that they had. Where enough of the old
  machines can be read, a request that they do not show was never carried out, and the answer says so in place of `#outcomeUnknown`.

- **A request that is found too late is answered honestly.** An old machine may turn up when the restored group has gone on, and show a
  request that the group's state lacks. It changes nothing any more. Its caller gets `TesseraChangeLost` with the old result, its effects
  are held and never sent, and the home lists it until a person has decided (`TesseraHome lateReport`).

- **The runs of restored groups are judged by the checker written apart** (the history format's version 13).
- **The identity authority of a deployment with keys can pass to a new recovery lineage** (`TesseraTrustSetup makeNextIssuer`, `beginNextIssuer:`). It needs the trust root's key, and every machine enrolls anew. The steps are asked over channels (`TesseraRestorer`), by callers with a right of their own; the profile disables all of them. A node may register a backup of its own all the same.

### The runs across machines

- **The ports drawn for one machine of an inventory are not drawn for another.** `machines.py` gave each machine's free
  ports back before it asked for the next one's, and on Linux about one inventory in 85 named one twice and was refused:
  `two of the inventory's ports are the same place`. It concerned inventories whose machines are directories of this one.

### With ManyTalk 0.11's changes to the kernel (after the merge)

- **Images have to be built anew:** the runtime layout is 16. The stand-in is as it was in layout 15, and the bytes of
  the port's records are the same.
- **The node tests hold on a machine that is a hundred times slower.** What is only waited for has 55 s, one bound for
  all; a grant's time left is compared with the time that has passed; the isolated quorum begins to commit as soon as
  the credentials are revoked. A test that is cut off while its machines set up their leases leaves no listener open.

### The load of a node at rest (2026-12-27 and 28)

- **A node at rest does less than a quarter of the work that it did**, 2.3 million steps a second where it was 10.4
  million. In each of its passes, 200 a second, a node asked of every channel whether its own credential was a later one
  by now, and took the whole credential apart and hashed it each time. The trust keeps the record of it, made once as it
  is installed. What that takes of a processor core depends on the core that the system gives a small load: on one Mac
  between 12 and 24 % were measured, and between 31 and 45 % before.
- **And it looks seldom while nothing is under way.** A loop looked every 5 ms whether its homes had asked something. It
  does so now for a second after a question or a message to a home, and otherwise rests until its next deadline, 25 ms
  at most. On a Linux machine a node at rest takes 5 to 9 % of a core where it took 14 to 22 in the same minutes, and the
  authority 3 % where it took 8 to 12; one commit after another takes as long as before. What it costs: the first
  request after more than a second of quiet takes some 10 ms longer (a median of 48 to 50 ms, where it was 38 to 39), and
  some 25 where the node that the caller asks first does not lead.

### A turn that ends in the middle (2026-12-29)

- **A request that runs out of memory holds nobody else up.** ManyTalk ends the process of such a turn, and no code of the
  home's runs at its end. So the home did not say that others waited in its queue: their requests lay there until somebody
  asked the home for something else, 50 seconds at most. Whoever had sent the request itself heard nothing either, nor did
  another delivery of it. Now the home reports to a warden (`TesseraHomeWarden`), which gives it a further turn: those
  who waited for the lost evaluation hear that its outcome is unknown, and the queue goes on. The same holds for any
  other error that ends a turn of a home.

### Sending a request again (2026-12-29)

- **The restart `#sendAgain`.** Where a request or a strict query got no answer that may come later,
  `TesseraUnavailable` is signalled under it. A handler anywhere above chooses it, or an `AnswerPlan` around
  `parallelCollect:`, and the same request is delivered once more under its key, after a wait that grows. The handler
  never sees the key, so it cannot take another one and have the work done twice. `canSendAgain` says whether it is
  offered for that very request, also in a handler of another ([docs/answers.md](docs/answers.md)).
- **The façade waits before it sends a refused request again by itself.** Its three deliveries followed one another
  without a pause, at a home whose queue was full too. They keep the backoff of the specification's Appendix A now, 50
  to 100 ms and then twice as long, so that a request that is refused three times is heard of after 150 to 300 ms. One
  that passes a bound of the profile is not sent again: it is refused at every attempt.

### Keys at a recovered replica (2026-12-29)

- **A replica recovered from a checkpoint finds every key that the others find.** Where the keys of a home's Sets and
  Dictionaries are Arrays or other collections that hold much, their hashes shared a budget for everything that is filled
  at once. That is one turn's change for an entry, and the whole home for a checkpoint: past a million objects and values
  the rest of the keys stayed in their collections and were not found there, though what lay under them was committed.
  Each part of a key is hashed once now, and there is no budget to share. A key has a place or not by what it holds alone.
- **A key that a turn took out, changed and put back is found after the turn.** The Dictionary held the same objects as
  before, so that it had no new version and no replica placed the key anew: the turn found it, no later one did, and the
  next store under it made a second entry. Only a replica recovered from a checkpoint had it in its place. A Set or a
  Dictionary with objects as keys is in the entry now whenever the turn put one in or took one out, or sent `rehash`, and
  is charged as any other that is stored into. Another value under a key that is there is logged as before, and the same
  value not at all. `rehash` helps where a key was changed in its place, too ([docs/modelling.md](docs/modelling.md)).
- **What a class's own `hash` looks up in a Dictionary is there**, in the one that the key stands in or in another, in
  whatever order they are filled. Keys were lost where one turn, or a checkpoint, brought both; and a deep copy failed
  where such a `hash` signals as long as it finds nothing.
- **A Dictionary that was large once and is emptied costs no more to walk than a small one.** It had kept its table at the
  replicas that went on, whose turns met the work bound where those of a recovered one did not.

### What a new leader finds (2026-12-29)

- **What a leader answered just before it stopped is taken up by the next one.** A sale was committed and answered, the
  leader's machine went down within the next heartbeat (100 ms), and the shipment stayed in the home's outbox until
  somebody sent the home another request: the next leader had the sale in its log, could not know that it was committed,
  and did not look. In the simulated world a group whose machines had all started again stood still in the same way. A
  new leader now looks into its log for completions, closures and checkpoints of the home that it has not applied, and
  commits an entry of its own at once where it finds one, which settles them. A home where nothing happened still writes
  nothing at an election.
- **The outbox quota of a group holds after a restart.** A node that began with its checkpoint did not count the items
  in it toward the group's quota (§2.4, 256 MiB) until the home's outbox next changed. A group restarted while its
  journal was away could take in more effects than the quota allows.
- Neither changes a record, an encoding or the profile. What an operator may see: one block (`BLK`) more in the log of a
  home that completed something, before anybody asks: after a start of all its machines, or where a leader stopped
  right after an answer.

### A case that lost its own evidence (2026-12-29)

- The relay's case of a path slower than a checkpoint failed on a loaded machine, "node 1 did not give its log", where
  every node was well. Its caller fetched the log for the checker after each commit, and where the group dropped a stretch
  between a commit and that, the caller asked for what no node had any more, until the end. A Task of its own fetches the
  log now, twenty times a second. A gap that comes all the same is named as one, after fifteen commits.

### The cases with processes on Windows (2026-12-28)

- `tessera_gate`, `tessera_nodes` and `tessera_relay` run on Windows as on macOS and Linux, 54 cases. A directory of keys
  or of secrets gets its access rights there by the function that `run` itself uses, and a node is ended, since Windows
  asks no process gently that has no window.
- In the case of the authority's outages a commit no longer waits for a session. Its bound between two commits is two
  seconds in place of three, so that a node's loop which waited for a connection on Windows would be noticed.
- The case that starts a machine from a backup copies the data of one that runs. A file could go in the middle of it, and
  the case failed once in 14 runs on a busy machine; the copy is made anew now, as the one who makes a backup has to.

### A caller's patience (2026-12-28)

- **A client tries to open its channel for as long as it was told, and no longer.** `to:port:role:over:within:` counted the
  rests between its attempts and not the attempts. Where each takes two seconds, because the other machine is off,
  `within: 1000` took 23 seconds, and the 20 seconds of the guide's example would have been seven minutes. It goes by
  the clock now: 2.0 seconds in the same place, the last attempt going to its end.
- The guide says that a caller waits for what it asks of the authority, and how it goes on with its requests meanwhile
  ([docs/deploying.md](docs/deploying.md), "A caller").

### How soon a revocation counts (2026-12-28)

- **A node or a journal on a forgotten path hears of a revocation within some 40 seconds, and not after ten minutes.** The
  authority tells every machine that stays on its channel of a new floor at once. Where a firewall had started again and
  forgotten that channel, nobody was told, and the machine, which only listened there, found out when it asked for its
  orders, once in ten minutes: until then it went on trusting the machine that was revoked. It asks after half a minute
  of quiet now. Measured with leases of an hour, as the guide has them: 27 seconds for a node and for the journal, where
  both took 597. The tests' leases of 20 seconds had hidden it at the nodes. What counts when is in
  [docs/deploying.md](docs/deploying.md), "Excluding a machine".

### Repairs after the cases of ManyTalk 0.11 (2026-12-28)

- **A store into a frozen `Array` is found.** The home compares what a turn froze with what it holds when the turn ends;
  for a plain `Array` it compared the Array with itself. So `anArray publishDeeplyImmutable at: 1 put: 0` was committed,
  and the new content was published with the immutable flag; the same for an Array that another frozen object holds, and
  for a copy. A store into an Array of another home's object, which the turn or the query reads from a staged copy, was
  not found either: nothing of it was published, but the turn went on with the changed content. Both are
  `Rejected(ImmutabilityViolation)` now, and such a query stops with `MutationRequiresRequest`. It was so since the first
  version; the other collections, a remote object's fields and a `ByteBuffer` were always compared rightly.
- **An object of a class that the home's configuration does not name is refused.** A turn that published one was
  committed, but no replica could make the object from the entry: the home answered nobody again, after a restart
  neither. Such a request is recorded as rejected now (`#notPersistable`), and a home whose root's class is not named
  does not open ([docs/modelling.md](docs/modelling.md)).
- **A made-up object ID no longer ends a home.** A turn may store a reference to an OID of its own home under which
  nothing is published (§1.1.2). Such a turn was committed, but no replica could apply its entry, and the home answered
  nobody again, after a restart neither. An argument that names an invented OID was enough, so any caller whose request
  a home stores could do it. The reference is kept now; a send to it is `Rejected(NotYetPublished)`, or `ObjectGone`,
  and once an object is published under the OID, the field holds that object.
- **References to one object are always `==`.** A field that names an object of another home held a value of its own once
  the entry was applied: `aField == anArgument` was true in the turn that stored it and false in every later one, and
  `identityHash` differed. The field holds a stand-in now. And a reference that the code of a turn makes to an object of
  its own home is that object, as one among its arguments is. A field's stand-in is of the class `TesseraObject`, since
  a field names an object by its ID alone; a reference to an object of another timeline is refused there
  (`#notPersistable`), because a field names no timeline.
- **No image carries a home.** A home that a class-side `initialize` of a project opened, while its image was built,
  was in the image; two systems started from it both went on with it and gave out the same OIDs and the same sessions.
  `manytalk build` ends with an error now that names the actor: a home, its log, the identity authority or a simulated
  group. A home is opened by the program that a system runs ([docs/deploying.md](docs/deploying.md)).
- **No handler comes between the code of a turn and its turn.** `Tessera outbox enqueue:`, the three primitives of
  §1.1.3 and a message to another home's object reached the turn by a signal, and the nearest handler took it. Inside
  `[ … ] on: Exception do: [ … ]` an undeclared read was committed with the handler's value, an instruction was lost and
  a graph stayed mutable, and nobody learned of it; a query answered in the same way. They ask the turn directly now.
  A rejection, and in a query the refusal of `enqueue:`, ends the turn where it arises: no handler and no cleanup block
  of the application runs any more, also in a `Transaction atomicNested:`, whose discard took the rejection with it.
- **An object has its `identityHash` from the start.** In the turn that made it, at its home afterwards and through a
  stand-in it had three different ones, and another in every image; it has its ID's everywhere now. A turn's new object
  takes its ID when it is made, in the order of making. IDs of objects that the turn drops stay unused for good, however
  the turn ends: also those of a child transaction that was discarded, and those of a turn that ran out of memory, after
  which the home goes on with a new block of IDs. So a turn makes at most 10,000 remote objects, TESSERA's bound:
  `NotAdmitted(LimitExceeded(privateAllocation))` past it.
- **A reference in an `Array` arrives as its object.** Among a request's arguments, or in an `Array` that its block
  captures, it arrived as a `TesseraQualifiedReference`, which understands none of the object's messages; only one that
  was an argument by itself was the object of the turn's home, or a stand-in of another home's.
- **A value is as immutable as what it holds.** `isDeeplyImmutable` answered `true` for every value, also for one of an
  application's class that holds a mutable remote object or a collection. It looks at what the value holds now, and
  `publishDeeplyImmutable` goes there ([docs/modelling.md](docs/modelling.md)). No home keeps such a value yet, so
  nothing wrong was published.
- **The router hands out no home.** `TesseraRouter homeOf:` answered the reference of the actor that serves a home, and
  any code could send to it past the request contract. The router offers the contract's operations in its place:
  `submit:toHomeOf:`, `closeSession:atHomeOf:`, `query:references:timeline:home:` and `fetch:timeline:home:`.

### With the merge into main (2026-12-27)

- **A default action that leaves its handler is a rejection.** An application's Warning whose default action ends with
  `return:` or `retryUsing:`, handed on by one of its handlers, put a value of its own in the place of the turn's
  outcome: the caller got an internal error in place of an answer. The home went on, and nothing wrong was recorded.
- **What a turn refuses is signalled where the application asked**, and a default action runs where its Warning was
  signalled, so that the application's handlers see what they see outside a turn, also under the handler search of
  ManyTalk 0.11. [docs/guide.md](docs/guide.md) names what stays different once a handler has handed a Warning on.
- `TesseraExampleDeployment walk`, the example that the README begins with, reads the entries of version 7 and runs to
  its end again.
- The checker takes a nested value of any depth on Windows too.
- **A node's loop closes its connections before it says that it has ended**, and not after: who reads that end may end the
  loop's process, and a listener stayed open then. A listener that is refused its rule on pending connections is closed.
- **The end of a message is sent also where something stands unread on its connection.** The last 64 KB at most could
  stay behind in the runtime for good, and the peer waited for them, if nobody read or wrote on that connection any more
  while a message of the peer stood there. A node, its server and the authority read all their connections in each round.
- **A message forwarded by a stand-in survives a collection at any moment.** The runtime held the forward's selector
  across an allocation; where the kernel's symbols may move (`--gc-frozen-code off`), the program could end there.
- The tests of nodes wait by time and not by rounds, and turn a key epoch once the authority's clock has moved on, which
  on Windows takes up to 15.6 ms.

### TESSERA v1.6's thirteenth and fourteenth draft (2026-12-26)

The thirteenth draft answers the two findings of the review before the merge, with edition 18 of the reproducibility
part and `P0-default-24`; the fourteenth answers the three that taking it in had brought (38 to 40), in the text alone
([ADR-T01](../docs/maintain/adr/ADR-T01-tessera-remote-objects.md), 'TESSERA v1.6, its thirteenth draft').
The port's profile is at **version 7**, with its edition MT-4 ([docs/profile.md](docs/profile.md),
[docs/edition.md](docs/edition.md)). A machine under version 6 and one under version 7 open no channel.

- **No value stops a home.** An `Array` that holds itself, as the result of a turn or of a query or as an instruction,
  was encoded without end, where no work bound counts, and the home answered nobody again. So was, for any purpose, an
  `Array` that holds another one twice, that one a third twice, and so on forty times, in a field too as array literals;
  and the same bytes held ten thousand times filled the memory. Any caller that may send a block could do it, with one
  request. It is so since the first version. The home counts now while it encodes, and the attempt ends by the bound
  that the value passes.
- **What nests too deep is `NotAdmitted(LimitExceeded(nesting))`**, a query `Unavailable`, and nothing is recorded: a
  result nested more than 4,095 levels, an instruction more than 4,093, an object more than 4,096, or an Integer of
  2^4096 or more. The caller got an internal error before, or, for such an Integer, a recorded rejection. A binding of
  more than 4,095 levels is malformed.
- **What nests as deep as it may can be recorded.** An object version, a logged observation and a completion's outcome
  stand as canonical bytes in a home's log, in its checkpoints and in the snapshot of a copy, where they stood as
  structures and took some of the 4,096 levels for the records around them. Logs and checkpoints written before are read.
- **Edition 18's four new vectors** are reproduced by the port, by the checker and by the second peer, which both
  refused more than R1 allows. The two-peer run has a new case, an opening nested too deep.

### After the review of the Foundation's new features (2026-12-26)

A review asked which of ManyTalk 0.10.0's new features TESSERA should use (few: see
[ADR-T01](../docs/maintain/adr/ADR-T01-tessera-remote-objects.md)'s last notes), and found faults on the way.

- **A `Dictionary` and a `Set` keep every key that is equal by what it holds**, and find it. A home, a turn that
  reads another home's objects, a copy of a remote object and `deeplyImmutableCopy` filled a collection before
  the `Array`s that are its keys. While they were empty all of one size were equal, so of 21 entries five were
  left when the turn had committed, and a lookup found nothing; the next store into the collection made the loss
  final. It is so since the first version. `OrderedCollection`s, `Dictionary`s and objects that define `=` were
  concerned too, not values: Strings, Symbols, numbers and array literals.
- **No entry stops a home.** A key that a turn changes into one that holds itself, or whose class's `hash` fails in
  the state it is left in, made an entry that no replica could apply: the home answered nobody again. Such a key
  stays in its collection now, and is not found. What the keys of one entry may cost is bounded as a whole.
- **A refused turn is `NotAdmitted`, whatever its cleanup does** (R5.7). Where an `ensure:` block of the application
  failed while the refusal left the turn, the caller got that error, and from a node no answer at all. New with
  the changes to the Foundation that came on 2026-12-25.
- **An array literal is an instruction** (edition MT-3, section 7). `Tessera outbox enqueue: #(#ship 7)` was recorded
  as rejected. New with the same changes.
- **An exception that is no `Error` is the application's failure** (R5.3), recorded as a rejection, and a `Warning`
  that a handler hands on with `pass` or `outer` goes on, as outside a turn. Both ended the request without an
  answer of TESSERA's.
- **A deep copy finds its keys.** In the `deepCopy` of a local graph, a key or a member that holds a remote object, as
  the `Array` in `prices at: { item. 2 } put: 7`, was there and not found, since it was placed before the object was
  copied in, and an entry whose value is a remote object too could be there twice. The original was not concerned, nor what a home keeps. Under the hood (`RemoteDeepCopies`).
- **The guide names a limit**: no `enqueue:`, no primitive and no read of another home inside `Transaction
  atomicNested:`.

### The security layer (TM7, 2026-12-25)

- **A message can end no more than its own connection** (found by the review before the merge with `main`).
  The decoder of TCE-1 believed the counts that a message states, and it reads the first message of a
  connection before anybody has proved who they are: nine bytes ended a node or the authority, and a bignum
  of 131,000 bytes held it for two minutes. No count is believed now beyond the bytes that are left, those
  that the arrays around it still need set aside; a bignum has at most 512 bytes (R2's bound), and arrays
  and maps stand at most 4,096 deep in each other, written or read. The callers' wire, a binding, a
  statement, a text that is not UTF-8 and the object versions of another home are checked field by field,
  every number of a request is an unsigned integer below 2^64, and an error in the judging of an opening
  closes that connection. `TesseraFalsifier` tests every reader with thousands of falsified messages
  ([docs/testing.md](docs/testing.md), "Bytes from outside").
  [docs/deploying.md](docs/deploying.md) says what starts a process again that ended.
- **A stranger's message costs little** (the same review). An opening of 128 KiB could hold 32,000 entries,
  and took 1.8 seconds to read. What comes before the proof is now read up to 128 elements, a credential
  or a floor up to 4,608, and refused beyond them, in less than a tenth of a millisecond and in 15 ms.
- **A voter killed while it takes a leader's checkpoint starts again** (the same review; §7.3). Three of the
  five moments at which the process could end left a store that refused to open, because the record of what
  is eligible named an entry that the checkpoint had replaced. `TesseraStoreEndingTest` ends each change
  of the store at each of its points.
- **A rebuilt voter votes for nobody until it holds what it acknowledged** (the same review; §2.1). It kept
  its term and its vote, but voted while its log was still empty: together with a voter that had been away
  it could elect a leader without a request that had been committed and answered. It now asks its leader how
  far the log goes, in two new messages between voters, and votes once it holds that much. No running
  deployment was affected, as a rebuild is not a command yet. Whoever emptied a node's directory did the
  same without knowing it, so a store now remembers beside its directory that it was begun.
- **A voter does not come back with an empty disk** (the second round of the same review; §2.1, §6.5.3). The
  guide's way to bring a node back let one whose disk was lost begin anew and vote, and a request that had
  been answered could be lost. Each storage has an identity now, the authority binds a voter to it with its
  first lease, and refuses any other. The guide says that such a node's place stays empty.
- **The authority's journal notices that its log lost anything** (§6.4.1), the whole file or its last entry, and
  stops: it says after each entry how many it holds. It would have given out sessions a second time.
- **A checkpoint beyond 16 MiB arrives** (the same review; §2.1). A leader sends the copies of all homes of a
  group in one message, and one larger than a frame was never sent: a voter that had been away too long
  stayed behind for good. It goes in pieces of 256 KiB now (`TesseraPieces`), and heartbeats between them.
- **A node says when its voter stops, and why** (the same review; §2.1). A node with a damaged log ran on in
  silence. The user pages name the hard limits now: 8 MiB for a home, stored classes that keep their
  instance variables, and that TESSERA is new.
- **The guide no longer advises to put the authority's backup back** (the same review; §6.4.1). An authority
  that runs from an older copy gives out sessions and ranges a second time.
- **TM7 is closed** (slice 7z; §6.5, §7.10). Version 6 of the port's profile is published with the edition
  MT-3 ([docs/profile.md](docs/profile.md), [docs/edition.md](docs/edition.md)), and the report of Phase
  0b claims the trust layer's half with its runs and its numbers
  ([docs/conformance-0b.md](docs/conformance-0b.md), 'The trust layer'). Phase 0b is claimed whole, under
  the exceptions that the report names.
- **The runs between machines are complete** ([docs/testing.md](docs/testing.md), "On several machines").
  A group was left alone for 70 minutes; its leader's machine was taken off the network, hibernated, and
  had its clock set an hour ahead. A Windows machine took part, for the first time. What the program
  sends there arrives also where the SSH server starts a PowerShell, which had read part of it.
- **An array literal is a value of a home** (T74). `#(1 2)` is a value of its own class in ManyTalk now and
  equals no `Array` (`main`'s changes to the Foundation, below). Stored in a field or sent in a request, it
  stays what it is: the port's edition has a value kind of its own for it, 64
  ([docs/edition.md](docs/edition.md), section 7). An `Array` still crosses as a tuple, and its bytes are the
  same. Before, a literal in a field was an object of the home with an OID.
- **`main`'s changes to the Foundation are merged** (811aee640, for 0.10.0; ADR-T01's notes of the merge).
  A stand-in compared with a value by `=` answers `false` itself, without asking its home. Under the hood
  the stand-in's runtime layout is 15, `RemoteObject` has the defaults of `=` and `hash`, and a failure
  summary holds no stand-in. Images have to be built anew.

- **The model of machine trust follows the twelfth draft** (slice 7r; §6.5.3, §7.10). New are a forced rise
  that waits an opening deadline at most, a renewal while a key rotation waits, a new secret for a machine
  that has not learned yet that it was provisioned again, and an order that outlives a provisioning. All
  keep every property, and the first three have a variant each that breaks one. Of two machines that rotate
  while the floor's list is full none is refused, as both renew meanwhile; without that one is, which the
  model found and the draft answers ([docs/checker.md](docs/checker.md)).
- **A key or data directory that is given back is free at once** (T48, T69). The lock went with the closing
  of its file, of which a process that is just being started has a copy. No node was affected: it holds
  its directories for its whole life.
- **A voter that comes back over a slow path costs its group nothing** (slice 7p; §2.1). A node that was away
  until its peers had dropped the log it lacks gets a checkpoint. Where that took as long as an election, the
  voter used to depose the leader again and again, and copies of what it had been sent already kept it out.
  - *It asks before it campaigns*: a voter raises its term only when a majority would vote for it. One that
    was cut off for a while no longer costs an election when it returns.
  - *Each entry and each checkpoint goes once*, and again only where it did not arrive. Before, both went
    with every heartbeat until they were acknowledged.
  - The voters' messages changed: all nodes of a deployment have to run this version.
- **A program that runs a deployment on several machines** (slice 7l, second part;
  `tessera/tools/machines_run.py`; [testing.md](docs/testing.md), "On several machines"). It founds a
  deployment as an operator does, each machine making its keys itself, starts a node on each of three
  machines, and plays nine cases that need more than one, §8's decisive case among them; four more wait
  for somebody at a machine. It ran on three directories of one machine at first, and between three
  machines in slice 7r. Beyond loopback it opens nothing unless it is told to, and names the addresses first.
  - *An enrollment secret* goes from the authority's machine to its own over the program's memory; it
    is printed, logged and kept nowhere. Processes end at a deadline on their own machine, and by the
    exact id that was written there; what was made is removed, or named where it could not be.
  - *Windows* is written and was not tried: what would be sent is tested as text.
- **A long path is measured** (slice 7l, second part; §2.1). Under a delay of up to 300 ms each way a group
  commits, more slowly, and no election starts without a cause.
- **A new secret after a lost master secret** (slice 7o; §6.5.3, §7.10). The enrollment master secret was
  the one thing at the authority that could not be lost without provisioning machines again.
  `TesseraTrustSetup replaceLostMasterSecret` makes another and gives every machine that is enabled a new
  number and a new secret, in one durable step; the machine takes them in with `takeIn:` and keeps its key
  pair and a key rotation under way. Nothing is revoked, and renewals go on meanwhile. A master secret that
  is there is never replaced, and `makeEnrollmentSecret` makes no second one under the old numbers
  ([deploying.md](docs/deploying.md), "When the master secret is lost"). `<machine>.prov` has one field
  more: write a file that was not taken in yet anew.
- **A deployment's identity takes at most 256 bytes** (slice 7o; Appendix A): no machine is provisioned for
  a longer one. With every name at its bound the largest opening has 95,012 bytes and the largest answer to
  an enrollment 104,739, under the bound of 131,072.
- **The tenth draft's cases of §7.10 for the issuer and its machines** (slice 7o): a lost master secret, with
  a rotation under way within a period and after one, and a second party that has a copy of a new secret; an
  excluded and a departed machine provisioned again; an old key under a new number; three epochs after an
  early advance; a first contact and one after a renewal. The rules of the nineteen findings are cited from
  the text now, where comments called them the port's reading.
- **A session rate for each caller** (slice 7o; §1.5). The identity authority issues at most as many
  sessions to one caller in any minute as the deployment states (`TesseraTrustSetup sessionRate:`; 600
  until then), refuses a further request with `LimitExceeded(sessionRate)`, and signs and records
  nothing for it. Its process says the rate at its start.
- **After a restart the authority's clock is not behind the epoch it issues at** (slice 7o): the reading
  that begins an epoch counts as a reading of its clock. An epoch could last up to a minute too long.
- **A voter that was away catches up without waiting for heartbeats** (slice 7o): the leader sends the
  next batch of entries as soon as the last one is acknowledged. 240 entries took 5 seconds, in which
  the voter's vote did not count.
- **Neither side of a channel reads on while its peer does not** (slice 7o; §6.5.4's unsent bound):
  the side that made the channel holds back too once 1 MiB waits there. A case across processes shows
  a caller that asks for more than it takes: the group commits on, and its channel alone ends.
- **The two implementations agree in everything that edition 17 fixes** (slice 7o; §7.10). The second
  peer follows the edition from its text alone, and the one field that the two had read differently is
  settled: an initiator's proof names its own credential and nothing of the responder. The two-peer
  run has 251 cases. New are an opening after the other side has renewed, a proof that names a
  credential where it must not or names none where it must, and floors that a faulty issuer signs:
  the epoch lowered, a revocation withdrawn, a retired suite accepted again.
- **The model of machine trust follows the tenth draft** (slice 7o; §6.5.3, §6.5.4, §7.10). What it
  had left open is a rule now, with a variant that breaks it: all but one of the variants of L3222
  to L3231, that one being a test of the port's. New are the opening of a channel at a first contact
  and after a renewal, and that no credential serves past two rotation periods
  ([docs/checker.md](docs/checker.md)).
- **A new secret says whether the machine keeps its key pair** (slice 7r; §6.5.3). `<machine>.prov` says
  whether the issuer's record holds a certified key of the machine. Where it holds none, since the machine has not
  enrolled since it was last provisioned, the machine makes a key pair for its first enrollment, whatever it
  held. Write a file that was not taken in yet anew. An unused rotation order outlives an exclusion, and a
  forced rise waits an opening deadline at most, as before; the cases cite the text now.
- **The first deployment between machines** (slice 7r; T70): nine runs between two Macs and a Linux machine,
  §8's decisive case, a revocation, a key rotation, a copied data directory and the second peer among
  them. The histories were accepted by the checker written apart. What the runs found is repaired:
  - *A caller or an operator could not reach a machine farther off than 25 ms*, and lost a connection now
    and then to one nearly so far: `netConnect` with a time limit gave each attempt 25 ms and began anew.
    It makes one attempt for all of the time now (`mt-net`). Nodes connect in another way and were not
    concerned.
- **A voter whose lease request was refused asks under a new one** (slice 7r; §6.4.3). Where the grant of its
  request was lost, and it was then out of the authority's reach for longer than the guard time, it repeated
  the request and was refused, for up to an hour, and had no vote meanwhile. Only deployments with leases
  shorter than the profile's 60 minutes were concerned.
- **The program for several machines asks again where an enrollment's opening was late** (slice 7r), as a
  node does by itself, and its report counts it. A network filter that judges each program was seen to hold up the
  first opening of a new `manytalk` file for 5 to 11 seconds ([deploying.md](docs/deploying.md)).
- **TESSERA v1.6's eleventh and twelfth draft** (2026-12-25), in which the administrator answers the ten
  findings that TM7 had against the tenth, and six against the eleventh. No value, encoding or edition
  changes; ADR-T01 lists what each finding became. A machine whose key rotation waits should renew
  meanwhile, as the port's does.
- **TESSERA v1.6's tenth draft, with edition 17 of its reproducibility part and `P0-default-23`**
  (2026-12-24). The administrator agreed with TM7's nineteen findings; ADR-T01 lists what each became.
  The port sent edition 17's bytes already, so that its vectors changed in the tests alone. What the
  draft asks beyond that is slice 7o's.
- **Cases of the machine-trust gate across processes** (slice 7z, first part; §7.10). A machine from a
  backup without its keys opens no channel and enrolls nowhere; 160 connections that say nothing hold
  up neither commits nor open channels; a voter that starts again gets its channels while callers fill
  their pool; three rotation periods pass without an operator, the authority away for a part of each
  and one voter out of its reach ([testing.md](docs/testing.md), "The machine-trust gate across
  processes"). Every case there and in `tessera_nodes.rs` ends with a search of all that its processes
  wrote for their private keys and secrets.
  - *A node takes* `callerChannels:`, a bound of its own on its callers for a gate run, and
    `tellsEvents:`, a line for each event of its loop ([deploying.md](docs/deploying.md)).
- **The gate's cases of machine trust, read against the text** (slice 7z, first part; §7.10). Each
  sentence of a case was looked up in the test that asserts it; most of those without one got one. The
  new cases, among others:
  - *A forced rise with machines out of reach*: eight machines through four pending places come back
    by themselves, and no operator acts.
  - *A rotation under backlog*: a sale committed while the journal is away is registered once after
    the floor has passed every credential of its time, and a replica that shows an old one is not
    heard.
  - *A connection that is not an open channel* is given nothing, holds a pending place, and ends at
    its deadline in every state.
  - *Keys and secrets in two hands*, a lost pair, a departure in good order, and acts by anybody but
    an authorized caller, each as one run with the issuer, the machine, the second party and a peer.
  - *What speaks for the identity authority carries its signature*, on its own channel too.
  - *Revocation is not a fence, the lease is*: two voters that hear nobody go on committing after
    every credential of the lineage was revoked, and stop when their leases end.
  - *Two homes commit while every key of the deployment is rotated*, the identity authority's too.
  - *A signed statement whose session closed, or whose home went on*, changes nothing when it is
    presented again.

  One case found a defect, which is mended: **an opening that the machine itself could not sign**,
  because its key pair was gone or its directory of keys failed, ended the machine's loop and not
  that opening alone. So a machine that lost its pair did not come back when it was provisioned
  again. Now the opening ends, the operator is told, and the machine enrolls.

  Another was found in what the rotation of the authority's key costs, and is mended too: **a leader
  whose lease ends waits for the next one in its role**, for at most the shortest election timeout, and
  what its homes propose waits with it. It stepped down at once before, so that every home stood still
  for an election, 2.5 to 4 s, where the text allows one round of lease requests (§6.4.3, §7.10). Now it
  is about a third of a second.
- **A silent channel is given up after ten seconds** (slice 7n; §6.5.4). Where a path forgets its
  connections, as a firewall does that starts again, or a machine loses its power, nobody is told.
  The system found that out after minutes, and until then a voter was cut off and a caller waited a
  minute for each answer. Now a process that got a message and has no answer ready gives a sign
  within two seconds, four bytes; the side that made the channel gives it up where nothing at all
  comes for ten seconds after it wrote, and opens another. A caller goes on under the same key, and
  nothing runs twice.
  - *Idle channels send nothing* and stay open, and a machine that slept ends none for its sleep. The
    authority and the journal close one on which nothing was asked for thirty minutes, since a path
    may have forgotten it; whoever made it opens another when it asks.
  - *A loop that stands still for more than ten seconds* loses the channels on which others wrote to
    it; they open them again ([deploying.md](docs/deploying.md), "When a machine is not reached").
  - *Every process of a deployment has to run this build*: an earlier one refuses the sign as a frame
    beyond the bound.
- **A deployment's processes may stand on several machines** (slice 7l, first part; decision T70;
  §6.5.1, §6.5.4). A node, the authority, the journal, a caller and an operator name each other by a
  *place*: a loopback port as before, or an address with its port, `'192.0.2.7:7401'`. The process is
  granted each address when it starts ([deploying.md](docs/deploying.md), "On several machines").
  **It ran on one machine alone so far**; the runs between machines are still to come.
  - *A peer that is far away or switched off holds no loop up.* A connection is begun and the loop goes
    on; the link opens when the connection is made, or ends without a word when nobody took it.
  - *Cases with an adversary in the path*: a relay between every two processes records, changes,
    repeats, exchanges, cuts, stalls and slows what passes, and holds no key
    ([testing.md](docs/testing.md), "A relay in the path"). It found two rules missing, and nothing
    false was said for want of them: a leader that hears nobody while it is still heard did not step
    down (the next entry has it), and a channel was not given up for silence alone (the entry
    before).
- **A leader that no majority answers steps down** (slice 7m; §2.1), after about four seconds, and a
  voter that hears a leader leaves other requests for its vote unread. A network that loses one
  direction alone no longer stops a group. A group's timing takes a fifth element, the heartbeats
  that a leader sends without an answer before it steps down.
- **A machine changes its key pair while it runs** (slice 7h; §6.5.3, "Key rotation"). An operator
  orders it with `TesseraAdministrator rotate:`; the machine hears of the order on the channel where
  it stays, or at its next start or renewal, makes a new pair, and has it certified on a connection
  of its own, with the signatures of both keys and the code of its enrollment secret. The authority
  revokes the old credentials in the same step, the machine destroys the old pair and opens its
  channels again, and its group goes on committing. A lost answer or a stop at any moment costs
  nothing: the machine asks again with the same pair until it knows which one holds. The authority's
  machine changes its own key in the same way ([deploying.md](docs/deploying.md), "Changing a
  machine's key").
  - `withdrawOrder:` takes an order back, and `stateOf:` names the unused ones.
  - *A machine without its enrollment secret cannot change its key*, and says so once.
  - The run of two independent peers plays key rotation from both sides.
- **The identity authority signs a certification once** (slice 7i; decision T65; §1.5, §6.3). It
  certifies each maximal run of closed sessions with one signature and gives that statement again to
  whoever asks, until the run grows or the authority's credential changes. So a close of a session
  that is closed already, a request for the closed runs, a session stated anew and a repeated lease
  request cost it no further signature, and what expires is signed only when a home asks. A home
  verifies a statement of the authority once under a floor.
  - *A close is answered with the certification of the run* that holds the session (type 3), no
    longer with one of the session alone (type 2), and the first run of an answer is no longer cut
    at the ID that was asked for. `closeExpiredAt:` answers the runs that closed, not statements.
  - *A machine's name and roles* take at most 4,096 bytes in their encoding (`TesseraProfile
    machineBound`, the port's own), so that every credential fits the opening of a channel. The
    largest opening, enrollment answer and renewal, with a floor of 1,024 revocations and true
    signatures, are tested over loopback connections, and an opening at its bound and one byte over
    it (§7.10).
- **Credentials change, and a machine can be excluded, while the deployment runs** (slice 7g;
  §6.5.3, §6.5.4, §6.5.5, §6.4.3). The identity authority begins a credential epoch every 30 days,
  and the floor under which nothing is accepted follows one period behind. Every process that has a
  loop stays on a channel to the authority and hears of a change at once; it opens its other channels
  again before the old credentials fall, so that a rise of the floor closes nothing in use. A voter
  whose lease was signed under a credential that fell stops and asks for another in the same pass; a
  caller whose session was, has it stated anew and goes on under the same key.
  - *An operator acts over a channel*: `TesseraAuthorityMain runAuthority:obeying:` names the callers
    whom the authority obeys, and `TesseraAdministrator` asks for `revoke:`, `exclude:`,
    `expect:roles:`, `clearMark:` and `stateOf:` ([deploying.md](docs/deploying.md), "Excluding a
    machine"). `runAuthority:` obeys nobody.
  - *A gate run scales* the rotation period, to 60 seconds at least, and the number of revocations a
    floor lists: `runAuthority:obeying:period:bound:`. The authority writes both when it starts.
  - *A machine that stops reading holds nobody up*: what its connection does not take waits on that
    channel alone, 32 MiB at most, and the channel ends after ten seconds without progress. Before,
    a write waited up to 30 seconds for the peer. A large frame is also put together faster: 1 MiB
    took 0.4 seconds.
- **Machines enroll and renew by themselves** (slice 7f; §6.5.3). The operator carries a machine's
  enrollment secret to it once, with a public file; when its process starts, the machine asks the
  identity authority for its credential on a connection of its own, and renews it at every start and
  every ten minutes after that. A machine that was away for so long that its credential lapsed
  enrolls again, over the key it has, without an operator. After a machine's first enrollment its
  secret alone gains nothing: the authority refuses another key, and says on its Transcript that the
  machine is contested. The steps are `TesseraTrustSetup makeEnrollmentSecret`, `expect:roles:`,
  `takeIn:` and `forget:` ([deploying.md](docs/deploying.md)); a machine may still be given its
  credential out of band. `TesseraCredentialKeeper` is what a process asks with.
  - *The journal's process takes the authority's port*: `TesseraJournalMain
    runJournal:recipient:authorityPort:`.
- **Every process proves who it is** (slices 7d and 7e; §6.5.3, §6.5.4). The voters, the identity
  authority, the callers and the test journal speak over channels alone: TLS 1.3 underneath, then an
  opening in which each side proves, with its machine's own key, which machine it is and in which
  role it speaks. There is no unprotected way in. A node, the authority and the journal do not start
  on a machine without a credential that stands, and node `<n>` starts on the machine of voter `<n>`
  alone. **A deployment of before must be made anew** with the operator's steps
  ([deploying.md](docs/deploying.md)).
  - *How a process is started changed.* `(TesseraNodeMain
    node:peerPorts:clientPorts:authorityPort:)` is told what else it needs, `root:classes:` or
    `homes:`, `scaled:`, `journal:port:outboxQuota:`, and then `run`; `TesseraAuthorityMain
    runAuthority:` takes the port alone, the deployment's genesis being in its journal from the
    operator's step. The deployment is named nowhere else: the machine's trust store knows it. `run`
    needs `--keys-dir`.
  - *A caller speaks for itself.* It asks the identity authority for its session on a channel of its
    own, which no node relays any more, and a node refuses a request, a retry or a status lookup
    under another caller's key before its home sees it (§1.4).
  - *A node serves many callers side by side*, up to 1,024 channels, apart from the voter's loop. It
    served one at a time before.
  - *The group's committed log* is given to callers only by a node started with `givesEvidence:
    true`, for a harness; before, any caller could read it.
  - *A supplier's statement* in staging is verified under the supplier's credential, and that under
    the issuer's key, by the home that takes it.
- **A deployment's keys, credentials and first floor, out of band** (slice 7e; §7.1, §6.5.3).
  `TesseraTrustSetup` has the operator's steps for the trust root, the authority's machine and
  every other machine, each a process of its own, with public files carried between them
  ([deploying.md](docs/deploying.md)). `TesseraIssuingAuthority` is the identity authority that
  holds the issuer's key: it keeps the enrollment records in its journal and signs its statements
  with its machine's own key.
- **A machine is provisioned again once none of its credentials stands** (§6.5.3):
  `TesseraIssuerRecords provision:roles:` refuses before that, since the machine's new key would
  be refused and an honest machine marked.
- **The trust suite TS-1 and a machine's trust store** (slice 7e, first part; §6.5.2, §6.5.3,
  §7.1). `TesseraSignedSuite` signs and verifies with the runtime's primitives; which scheme a
  record takes follows from its context alone, and what this machine lacks is
  `TesseraTrustUnavailable`, never a refusal of a peer. `TesseraTrustStore` keeps a machine's
  provisioning, the names of its key pairs, its credential and its floors over its starts, each on
  the disk before it is acted on.
- **A stopped store answers no entries** (§2.1). A log damaged in its first record answered an
  empty list where any later damage signalled `TesseraLogFault`, so a journal replayed from it,
  the identity authority's among them, looked empty until its first write was refused
  (`TesseraFileStore entriesFrom:`, `TesseraMemoryStore entriesFrom:`).
- **A model of machine trust** (slice 7k): `tessera_trust_model.rs` explores §6.5.3's floor,
  enrollment and key rotation and §6.5.4's ending of channels, with loss, replay, crashes and a
  second party. The rules hold but for the number of credentials that stand, which is three and
  not two; what depends on a choice the text leaves open is a test each
  ([docs/checker.md](docs/checker.md)).
- **The records of secure channels, enrollment and key rotation** (slice 7b; edition 16 R9.4 to
  R9.6): `TesseraTrustRecords` builds `CHCTX`, `CHPROOF`, `ENROLL`, `ESEC` and `ROTATE`, and
  `TesseraChannelContext`, `TesseraChannelProof`, `TesseraEnrollment` and `TesseraRotation` read
  them and refuse a malformed one. Every `TS` vector is reproduced, the codes and the enrollment
  secrets included, and the length before an opening message is held to its bound.
- **The port's edition MT-3** ([docs/edition.md](docs/edition.md), section 6): the context of a
  channel names the profile version `MT-P0-1-v6`, with two vectors.
- **Floors are ordered by their sequence alone** (§6.5.3). Before, a higher epoch won over a higher
  sequence. A machine now ignores a floor whose sequence is not higher and refuses one of a higher
  sequence that lowers the epoch, withdraws a revocation at the same epoch, or accepts a retired
  suite again (`TesseraFloor replacing:`); a malformed one, or one with more than 1,024
  revocations, is no floor.
- **A statement speaks for its signer's lineage alone**: one that names another suite, deployment
  or lineage than the credential it is signed under is refused (`TesseraStatement
  verifiedWith:signer:floor:roleKind:`), and a floor of one lineage accepts no credential of
  another.
- **A verification record keeps the signer's suite**, so that a floor which retires the suite drops
  what was verified under it.
- **The opening of a secure channel, apart from its socket** (slice 7d, first part; §6.5.4, edition
  16 R9.4). `TesseraOpening` is one side of it: it makes this side's opening message, judges the
  other side's, and answers the open channel (`TesseraChannel`) once the proof verifies over the
  connection's own binding. `TesseraMachineTrust` holds what one machine trusts, the root's key, its
  floor and its own credential, and judges issuers, floors and credentials in one place.
  `TesseraChannelPools` counts the open channels in the two pools of §6.5.4.
- **A connection from its handshake to its end** (slice 7d): `TesseraChannelLink` steps an opening
  over a connection without waiting, holds it to the opening bound and the opening deadline, takes
  and returns its place in the pools, carries frames only once both proofs verified, and closes
  where a floor refuses either credential.
- **Who may speak on each wire, and what** (slice 7d; §6.5.3, "Role confinement"):
  `TesseraWireRoles` says which openings the voters', the authority's, the node's and the journal's
  path admit, and holds every request against the peer's role and, where the request names a machine
  or a caller, against the peer itself.
- **What the issuer records and grants** (slices 7f to 7h; §6.5.3): `TesseraIssuerRecords` keeps the
  enrollment records, the credentials that stand, the epoch, the floor with its revocations and the
  rotation orders, and judges by them: one certified key, one holder, a renewal that keeps its key,
  a key rotation in one transition, an early epoch at half of the floor's list and a forced rise at
  its bound. Each act is one record, durable before it is answered. The authority takes it up with
  the initialization of Phase 0a (slice 7e).
- **An enrollment and a key rotation as one request and one answer** (slices 7f and 7h; R9.5, R9.6):
  `TesseraKeyAsking` is the machine's side and `TesseraIssuerDesk` the issuer's, with the checks in
  the edition's order, the code before any signature. They run without a socket until slice 7c.
- **A floor in an opening is verified whatever its sequence**, unless it is the very statement held:
  one that was not higher used to be ignored unverified.
- **A second implementation of the machine trust** (slice 7j; §7.10, "Two independent peers"):
  [tools/second_peer](tools/second_peer/README.md), in Python over OpenSSL, written from the
  specification alone by an author who read nothing of the port. It opens channels, enrolls and
  rotates keys, acts as an issuer, and plays 71 hostile variants.
- **The two run against each other** (§7.10): [tools/two_peer_run.py](tools/two_peer_run.py), 168
  cases. Each verifies the other's statements, enrolls at the other, opens a channel to it and
  accepts one, and refuses its hostile variants for the reason that is written there. The two read
  one field of the opening differently, which only the specification can settle; the run shows that
  difference and that there is no other.
  - *The carrier is stricter:* a responder refuses an initiator that offers an algorithm beside the
    suite's, where it used to pass over it.
- **Malformed signed bytes are refused as such**: a credential, a floor, a statement or a proof
  whose signed part is no canonical encoding is a `TesseraTrustRefused`, where the decoder's own
  error came through before.
- **Private keys have names.** The suite's seam is `signRecord:key:` and `sign:context:key:` with
  the name of a key, where it took the key itself; anything but a name is refused.

### Under the hood

- **What the review before the merge found in the hood** (ADR-T01's notes of the review). A conditional
  whose receiver is a stand-in is refused, and no home is asked. A weak collection refuses a stand-in as it
  refuses a value. A resident that another execution may write is copied in one transaction. What an
  application adds to the deep copy (`DeepCopies >> defersCopyOf:`, `afterWalk`) is asked again, and a deep
  copy that meets no stand-in costs what it costs on `main`. A block may
  be nested as deep as its source is: from 257 levels on `cleanRefusal` ended the virtual machine. The
  inspector shows a stand-in's OID and timeline without its home. A compiled super send does not test its
  receiver any more.
- **Thirteen primitives no longer end the process-local space under `--low-latency`** (ADR-037 B.2's
  audit): the byte copies, the digest, a Float's bytes, the stand-in's three, the clean block's three,
  the clock that counts through sleep and the check of a signature. Each froze its process's local
  objects before it ran. Over four test classes of the kernel's and TESSERA's, 39,972 local collections
  became 683. Without the switch nothing changes.
- **Addresses beyond loopback, granted one by one, and no plain byte on them** (TM7's slice 7l; T70;
  hood rows H4 and H8; ADR-008 amended). `manytalk run --listen <address>:<port>` and `--connect
  <address>:<port>` name literal addresses; every other form ends the command before the image loads,
  and no other command takes them. `mt-net` refuses what was not granted before a packet leaves, and
  lets nothing pass on a connection beyond loopback until it is secured. `NetListener class >>
  onAddress:port:`, `NetSocket class >> connectToAddress:port:timeoutMillis:`. `serve` and `mcp` stay
  on loopback.
- **A connection that is begun and not waited for** (the same slice): `NetSocket class >>
  beginConnectToPort:timeoutMillis:` and `beginConnectToAddress:port:timeoutMillis:`, over the
  primitive `netConnectBegin`. `readyAmong:timeoutMillis:` says when it is made or was refused, and
  `wasNotMade` which of the two.
- **Connections over TLS 1.3, one wait for a thousand of them, and a bound on those that have not
  opened** (TM7's slice 7c; hood rows H7 and H8; §6.5.4). `NetSocket >> secureAs:` carries a
  loopback connection through the carrier of slice 7a from its first byte on; `isSecured`,
  `exporterFor:` and `rekey` go with it. `NetSocket class >> readyAmong:timeoutMillis:` waits on one
  thread for up to 1,200 connections and listeners. `NetListener >> pendingPlaces:deadlineMillis:`
  bounds the connections that have not opened, each closed at its deadline whatever the image does,
  until `NetSocket >> opened`. Seven primitives; `serve` and `mcp` use none of them.
- **Signatures, private keys by name and the cryptography of a TLS carrier** (TM7's slice 7a; T67 to
  T69; hood row H8). `manytalk run --keys-dir <dir>` and `--secrets-dir <dir>` grant a process a
  directory of key pairs and one of enrollment secrets, `manytalk test` scratch ones; an image names
  a key and never sees it. `SystemTrust` signs, checks, and makes the codes of an enrollment, over
  ten primitives: ML-DSA-65 with Ed25519 as RFC 10073's composite for machines and issuers,
  SLH-DSA-SHA2-192s for the trust root, HKDF and HMAC over SHA-384 (§6.5; edition 16's R9). The
  check of a signature is pure and runs inside a turn. TESSERA's own code uses none of it yet.
- **The first third-party crates of the shipped program** (T67, T68; ADR-007): RustCrypto, dalek and
  `rustls`, in the new crate `mt-trust` alone, 59 at most per platform with those the build runs.
  `THIRD-PARTY-NOTICES.txt` carries their licences, `deny.toml` the closed list, and the gate fails
  when a dependency changes unrecorded. The release binary grows by 4 %.
- **The data directory's files are opened without following a link at any moment** (TM7's slice 7.0;
  T48; hood row H5): the granted directory is held open, and each name is opened in the directory
  before it, through `mt_platform::Dir`. A directory swapped for a link while an operation runs
  leads it nowhere else.
- **Main's 0.9.3 merged** (D217): formats as before, so an image of the branch runs as it is, and
  the kernel's fixes come with a rebuilt one. A `^` in a nested block of a child signals
  `CannotReturn` now; no block that TESSERA gives to a child holds one, so no answer changes.
- **Main's 0.9.2 merged** (D215): formats as before, so an image of the branch runs as it is, and
  the kernel's fixes come with a rebuilt one. Main's comparison of two values no longer recurses
  over their nesting; the rule for stand-ins — two of one remote object are identical (ADR-T01
  D.4) — moved into its look at a pair, with a test in both forms of the walk.
- **Main's 0.9.1 merged** (D211 to D213): image format 2 and runtime layout 13 stay, so an image of
  the branch runs as it is; the kernel's fixes come with a rebuilt one. Nothing in the extension
  cancels a process, and its cleanups are short, so D211 and D212 change no answer of a home.
- **A step limit and a cancellation, after main's D211 and D212** (hood row H3; ADR-019 B.12 as
  amended). A cleanup of `ensure:` now runs to its end when a cancellation waits, so the limit is
  what ends one that loops inside a transaction; a request made meanwhile is delivered after the
  transaction's failure. A cancellation whose cleanup failed still wins over the limit, and one
  whose place a layer's failure took is delivered after it, where the limit would have lost it.

## After TM6 — the history format's version 12 (slice 6o)

- **A call to the recipient is written with the attempt it was sent under and the time it was
  sent**, so that the checker judges a deposed leader's packet that arrives late (§6.4.2 L1649) by
  its own attempt. A home's request carries the attempt beside it (`TesseraHome
  ask:of:with:ids:attempt:`), and the simulated world notes both (`TesseraWorldDispatch`).
- **The shop's `enqueueMany:` and `keepItems:`, and `countOf:` as a request, are operations of the
  format's `shop-2`**, and `publishPriceList: c of: s` publishes `c + 1` objects there, the list
  and its entries, as the shop always did.
- **Every simulated case's history goes to the checker** but the counterexamples run on purpose:
  the two cases left out until now are exported (`outrunsTheHistoryFormat` is gone).
- **TESSERA v1.6's seventh draft** (2026-12-23): the administrator's revision answers the two
  questions of this slice. A leader never sends an attempt it holds unsent once its item is
  `UnresolvedDelivery`, and reports it (§6.4.2, §6.4.1 L1631); a resolution that no order was
  made needs the finding that no attempt can still arrive (§6.4.2); §7.8 asks a model to break both
  (L2876, L2877). Committed unedited. The home needed no change:
  it sends an attempt in the turn that receives its authorization, so it never holds one unsent.
  The test as the operator now resolves an item as not ordered only on that finding, and notes
  what stood against it otherwise (`TesseraDispatchCase notResolvedOf:`); a resolution on an order
  it finds needs none. The history says which of the two a resolution is (`finding`).
- **The outbox model and the oracle learn the seventh draft** (T27). The model gains a resolution
  that no order was made and two properties, that none is made after it and that a leader sends
  nothing for an item its home holds `UnresolvedDelivery`; L2876's and L2877's variants each yield
  their counterexamples (44 tests in about 25 s, the sweep 419 combinations). The oracle rejects
  both at a recipient without idempotency, the first send where the history shows who knew of the
  item's state, and a resolution on an order where none was made (401 tests); it accepts all 260
  histories.

- **TESSERA v1.6's eighth draft** (2026-12-23, 12:07): the administrator's revision answers the
  three findings against the seventh. §6.4.2 L1651, a paragraph of its own, holds both rules at
  either kind of recipient, and a leader gives up what it holds unsent for good; a resolution that
  an earlier reconciliation made stands after a loss (§6.4.1 L1631); §7.8 gains L2878. 2,618 line
  references move with it, by two from L1652 on and by three from L2876 on. Committed unedited.
  The port conforms as it is; one case more shows the operator's finding at an idempotent
  recipient (`TesseraForgettingJournalTest`).
- **The outbox model and the oracle learn the eighth draft** (T27). The model runs both rules at
  either kind of recipient and gives the operator a record of its own decisions, from which a
  resolution is recorded again after a loss; L2876's to L2878's variants each yield their
  counterexamples at both recipients (47 tests in about 30 s, the sweep 429 combinations). The
  oracle rejects at an idempotent recipient too what it had noted there, and an attempt allowed or
  authorized after a resolution (412 tests); it accepts all 261 histories.
- **TESSERA v1.6's ninth draft** (2026-12-23, 12:42): the administrator's revision answers the two
  findings against the eighth. After a loss reconciliation makes the new registration also to record
  an earlier resolution again (§6.4.1 L1633), and an attempt let stand on the recipient's
  idempotency alone is not answered: a later finding covers it (L1631). §7.8 asks a model to break
  both (L2879, L2880), so 343 line references after them move by two. Committed unedited; the port
  is unaffected, since its test journal reconciles nothing after a loss (the profile's difference
  30).
- **The outbox model and the oracle learn the ninth draft** (T27). In the model an attempt is
  answered once a finding covered it, and L2879's and L2880's variants are faults of its own (47
  tests in about 33 s, the sweep 429 combinations). The oracle's rules of version 12 judged the
  case already; in versions 9 to 11 it no longer rejects a late packet at an idempotent recipient
  after a further attempt was allowed (415 tests, no other verdict changed, all 261 histories
  accepted).

## After TM6 — the per-home storage quota (slice 6i2)

- **A home has its own quota of a voter's store** (§1.1.2 'Size', §2.4; Appendix A's Per-home
  quota; 2026-12-22): one home's log and what its next checkpoint copy can take fill at most an
  eighth of Q, and the homes of a group together 70%, where one ceiling of an eighth held the whole
  group's entries before. A home at its quota refuses what would grow it and is still read, while
  its neighbours commit. The voter that leads counts its store by class and by home
  (`TesseraStorageAccount`), what an entry can add to a copy by an upper bound
  (`TesseraProfile copyGrowthOf:size:`); `homeStorageAt:` reports it for a simulated voter.
- **A full home comes free again**: a refusal for want of room has every home of the group whose
  copy is behind cut a checkpoint within a tick interval (`askForRoom`, `roomWake`). Before, a home
  filled by its reads, one that had just retired what it held, and a busy home beside a quiet one
  could stay full with checkpoint storage at hand, against §7.3's fourth point.
- **`OutboxControl` takes the reclamation reserve** (L1024), so that a full home can resolve and
  compact the outbox items it holds.
- **§7.3's general exhaustion test with concurrent homes and entries of the largest size** (L2514 to
  L2521): `TesseraGeneralExhaustionTest`, eight homes with Q scaled to 32 MiB; the quota's own cases
  are `TesseraHomeQuotaTest`'s. ADR-T01's note of slice 6i2 has the reasons and the measurements.
- **The simulated store checks a checkpoint copy once while it stays the same**, as it does an
  entry (`TesseraMemoryStore`): a run with several large homes no longer spends most of its steps
  on hashing them at every heartbeat. A damaged copy is another value and is found as before.
- **A node draws its election timeouts from the system's entropy** (`TesseraNodeLoop newRandom`).
  Its seed was its id plus the wall clock's milliseconds, one number for two nodes started as far
  apart as their ids: after the loss of their leader such a pair split every vote and elected
  nobody. A full check met it in `staging_across_homes`; ADR-T01's TM6 notes have the evidence.

## After TM6 — the runs T66 named (slice 6n)

- **L2537's late commit across a change of leader** (§7.3 'A delayed anchor'; §1.5 'A commit';
  2026-12-17): the simulated Raft node holds its log's eligibility back from one entry on while its
  term and vote are validated as ever (`TesseraRaftNode holdEligibilityFrom:`, the world's hold
  `#eligibility`), so that both followers hold a compaction durably and not eligible while one of
  them is elected; the compaction commits only with the new leader's entries, at second 65, and
  its record is kept for the period of real time after the commit
  (`TesseraDelayedAnchorTest`, three cases). The port's new leader ticks only once its readiness
  entry commits, so its first tick covers the compaction; the case runs too with a leader that
  ticks at its start, as §1.5 allows (`#ticksAtItsStart`), and the broken ledger that takes the new
  leader's first tick for the anchor (`#anchorsAtTheNewLeadersFirstTick`) drops the record within
  seconds of the commit, the counterexample.
- **The outbox model learns a lost registration** (§6.4.1 L1631; §7.8; T27): the journal that
  loses a key's whole registration, the home that never registers it again on its own and takes
  its items to `UnresolvedDelivery`, and the operator's reconciliation; a new property (R) and four
  faults that each yield a counterexample (`tessera_outbox_model.rs`, 32 tests in about 18 s). Four
  findings against L1631's text go to the administrator (ADR-T01).
- **TESSERA v1.6's fourth draft** (2026-12-18): the administrator's revision answers slice 6n's
  five findings (no attempt authorized before the home commits `Registered`, a change batched with
  none that follows an authorization; after a lost registration the leader sends no attempt under
  an authorization of it and reports those it holds, and reconciliation's new registration at a
  recipient without idempotency needs its proof that none can still be dispatched; L2537's new
  leader ticks first, and a leader that commits another entry first runs the case again with one
  made to tick first; two broken variants more in §7.8, L2875 and L2881), and changes nothing else.
  The port needed no change. Committed unedited; the port's 323 references to the specification's
  lines from L2875 on, in 42 files, now cite it.
- **The outbox model learns the fourth draft** (§6.4.1 L1627, L1631; §7.8 L2875, L2881; T27): a
  property (P), no attempt authorized before the home commits `Registered`; after a lost
  registration the leader withholds and reports what it holds unsent, and the operator registers
  anew at a recipient without idempotency only on its proof that nothing under the lost
  registration was dispatched; L2881's attempt authorized while `Pending` and a send after the loss
  was found yield their counterexamples (35 tests in about 25 s). Three findings against the text
  go to the administrator (ADR-T01).
- **§7.3's steps 1 to 12 under leaders that do not stay** (L2525 to L2530 with L2541 to L2552;
  2026-12-18): `TesseraChurnStepsTest` runs the retirement and session test as one sequence while
  the leader is changed at intervals shorter than `T_retire` throughout, in both regimes of terms,
  a gate run apart from the suites (T64), and both pass: 224 changes of leader and 82 waiting tails
  with terms of 15 to 25 s, 1,461 changes and 595 tails with terms of 1 to 4 s, every retirement and
  compaction no sooner than `T_retire` of real time after its inclusion (conformance-0c.md). The
  run found two faults of the port, each now with a case of its own in the suites:
  - **a checkpoint carried each voter's own allocation cursors** (§5.1; L2525), so that once every
    voter had led a term with no transition after its block no cut qualified and nothing was
    retired or compacted; it now carries the first serial and effect ID that no committed block
    has taken (`TesseraHome checkpointContent`; `testACutQualifiesOnceEveryVoterHasLed`);
  - **a new leader asked for certification only once ready** (§1.5 L882), and an idle one under
    churn never was, so a session whose `T_session` ended at the authority was never closed at
    the home; the leader now asks at its election, ready or not, and becomes ready only to commit
    what is certified (`askForCertificationAtElection`, `TesseraCertificationAsker` version 2; the
    profile's difference 31; `testAnExpiredSessionIsClosedAtTheHomeUnderIdleLeaders`).

  A leader that stops ticking because nothing waits now tells its port (`TesseraHome endWaiting`;
  the simulated world's line `#waitingEnded`), and the churn cases measure a waiting tail from the
  tick at which the term's last waiting began, as §1.5 defines it. A finding against L882's text
  goes to the administrator. The project's tests: 695 (655 passed and 40 skipped under the
  reference executor, 694 and 1 under the parallel one); the oracle accepts all 249 histories.
- **The outbox model and the oracle learn the sixth draft** (§6.4.1 L1627, L1633; T27): the leader
  learns reconciliation's decisions by lookup at the journal, after a loss the new registration
  comes with the first decision that resolves or opens an item of the key, and a `Resolved` item
  the journal had not acknowledged is compacted once the journal acknowledges it there; the
  compaction on reconciliation's evidence that the fifth draft allowed is now a fault breaking
  (C) (39 tests in about 30 s). The oracle quotes L1633; no verdict changes.
- **TESSERA v1.6's sixth draft** (2026-12-18, 13:19): the administrator's revision answers findings
  10 to 12 in five lines changed in place, so no line number moves: the deployment's statement of
  how reconciliation establishes that nothing can still arrive covers the ordinary case too
  (§6.4.2 L1649); reconciliation records its decisions at the journal and the home learns them by
  lookup (§6.4.1 L1627), after a loss in a new registration made once it resolves or opens an item,
  a `Resolved` item compacted once the journal acknowledges it there (L1633); a later
  reconciliation may take a quarantined item further (L1627). Committed unedited.
- **TESSERA v1.6's fifth draft** (2026-12-18, noon): the administrator's revision answers findings
  6 to 9 (one rule for a further attempt at a recipient without idempotency, §6.4.2 L1649, which
  §6.4.1 L1631 follows after a loss; what a new registration carries, L1633; a deposed leader's
  worker under the deployment's statement; a new leader asks for certification once its term
  begins, ready or not, L882, as the port does, so that the profile's difference 31 is one no
  longer; §7.3's 'Leaders that do not stay' asserts it, L2525), and changes no value or encoding.
  Committed unedited; the port's 2,706 references to the specification's lines from L1633 on, in
  122 files, now cite it.
- **The fifth draft in the port** (§6.4.2 L1649; §7.3 L2525): the simulated world's test as the
  operator authorizes a further attempt only on its finding that no attempt made an order and
  none can still arrive, none held unsent and none in flight (`TesseraWorldDispatch
  findingAgainstAnotherAttemptOf:`, `TesseraDispatchCase notAuthorizedOf:`); the case that showed
  a second order as the operator's decision now shows the operator resolve instead, and a new one
  a further attempt that waits while a call is on its way (`TesseraUnresolvedDeliveryTest`). The
  world notes each request for certification with its voter's term, and the runs under churn
  assert that every new leader asked once its term began
  (`TesseraChurnCase assertEveryLeaderAskedForCertificationSince:`).
- **The outbox model and the oracle learn the fifth draft** (§6.4.2 L1649; §6.4.1 L1631, L1633;
  T27): one finding decides a further attempt before a loss and after one, a worker of a deposed
  leader among what can still send; a new registration carries each item resolved, quarantined
  or open, and the journal authorizes nothing for the first two, a property (A); a lost dispatch
  no longer quarantines an item for ever; a reconciliation over an attempt held unsent and a new
  registration without the state found yield their counterexamples (38 tests in about 27 s, the
  sweep 362 combinations). The oracle takes a call after an unknown outcome for the attempt's
  late packet, and rejects another attempt allowed after an order at a recipient without
  idempotency (331 tests). Three findings against the text go to the administrator (ADR-T01).
- **Main's 0.9.0 merged** (image format 2; ADR-038, ADR-039, D205): every image is rebuilt, the
  loader refusing format 1. The stand-in's runtime layout is **13** (the branch's own 11 until now;
  main's 11 and 12 are the resized objects' and the hashed tables'), and with `RESIZED` on H0's bit
  7 beside `REMOTE` on bit 6 the object header has no reserved bit left. The loader and the heap
  verifier refuse a stand-in marked resized, which neither rule alone did, and
  `CompiledMethod >> cleanBlockAt:copying:` reads its Array at the logical size, as main now reads
  every program's Array (`stand_in_tests`, `clean_blocks`). Nothing in the project reads the hashed
  tables. Main changed the enumeration order of hashed collections above 64 slots: the codec sorts
  such a collection's elements by their encoded bytes, and no code of the project removes elements
  from a collection it is walking. With the hood's methods the kernel's frozen code reached the
  20 MiB heap limit of one of main's tests; the test now sizes its limit from the image (`frozen`).

## TM6 — Phase 0c, reclamation at scale and the outbox (2026-12-17)

Reclamation at scale and the outbox (TESSERA v1.6 §7.1, L2059), in the slices of TM6's design (the
administrator's decisions T61 to T66; ROADMAP.md).

- **Phase 0c's step is claimed** (slice 6z; T61) under the profile MT-P0-1, version 5
  (`docs/profile.md`: the certification interval and count, the open sessions, the outbox
  quota's ratio and dispatch; differences 29 and 30), in the conformance report
  `docs/conformance-0c.md`. Its gate passes: §7.3's drain test with its repeat, §7.6's outbox
  lifecycle cases, and §7.8's reclamation and outbox models. The counts no scaling clause covers
  run once at the profile's values apart from the suites (T64): 100,000 sessions open at the
  identity authority (`openSessionsAtTheAuthoritysCount`), 10,000 at a home, the certification
  count of 1,024 (`gateRunAtTheProfilesCount`), and the drain test's repeat over three `T_retire`.
  Not yet run (T66): §7.3's steps 1 to 12 under leaders that do not stay, in both regimes of
  terms, and L2537's late commit across a change of leader, which needs eligibility held per entry
  (slice 6n below runs the second). The oracle written apart accepts all 245
  simulated histories in the format's version 11. The pages say how to close a session at the
  identity authority and what its keys answer in a retired range (`answers.md`, `guide.md`), what
  an effect promises (`modelling.md`), and how to test the outbox (`testing.md`); edition.md's
  section 5 names the journal's records and wire; the plugin's skills follow.

- **Runs and certified coverage** (slice 6a; §1.5, L832): sets of session IDs kept as runs
  (`TesseraIdRuns`, checked against single IDs on seeded rounds); a certification closes a range —
  one of type 3 names it, one of type 2 is the range of its one session — as RSC [78, …], which
  closes the range's sessions that are not closed yet, those the home never saw among them, as one
  closure of runs, and records the range as the home's certified coverage, in the checkpoint and the
  digest; the same certification again changes nothing, and a session closed before keeps its
  closure. The identity authority certifies a range of closed sessions and refuses one that holds an
  open session or an ID not issued. This builds the coverage of one session that v1.6 puts in 0a.
- **The identity authority certifies ranges** (slice 6b; §1.5, L822, L823): it keeps its closed
  sessions as runs, closes every session whose lifetime has ended before it answers any act, issues
  no session while 100,000 are open (`LimitExceeded(openSessions)`, a count the suites scale),
  certifies a range only of closed sessions, and answers the runs closed at or above an ID, each its
  own type-3 statement; its wire carries a close at the authority and a request for those runs. A
  close of a session already closed is answered with its certification, whoever asks (the
  administrator's T65); a close of an ID never issued is refused and records nothing.
- **A home asks for certification** (slice 6c; §1.5, L882): its leader asks the identity authority
  for the runs of sessions closed there once when it becomes ready, at least every 6 hours, and at
  once when more than 1,024 sessions have been closed at the home outside its coverage since it last
  asked; each certified range it does not hold yet is closed as a certification a caller presents
  is. A session closed at the home and open at the authority makes it ask once, not again. The
  request travels in the simulated world and between processes; the history format's version 7
  writes each range closure as `closeRange`.
- **Retired ranges, the horizon and pins** (slice 6d; §1.5, L857 to L882): a leader compacts each
  maximal run of closed sessions within its certified coverage whose delay has passed to one
  retired range, SRR [92, …], those the home never saw among them. An open session, one inside its
  delay or one not covered pins, and the runs on either side join once it is retired. A range
  absorbs the markers inside it, whose sessions keep their own dispositions, and keeps one record
  for its run, naming the sessions with admissions; a run that retires nothing records nothing. The
  retired ranges are in the checkpoint and the digest; the horizon, the range from the first
  session, moves the home's request for certification above it. A session closed by its caller
  outside coverage still compacts to its own marker. While sessions keep closing round after
  round, the retired range's upper end advances and the session-retirement records stay bounded.
  The history format's version 8 writes each range as `compactRange`.
- **Open sessions at a home** (slice 6e; §1.4, L627): while a home holds as many sessions recorded
  and open there as its configuration allows (10,000, Appendix A; a run scales it), the first use
  of another session is refused `LimitExceeded(openSessions)` before it is evaluated and records
  nothing. A recorded session is never refused for it, a caller's close is still admitted, and the
  refused request is admitted once a recorded session closes.
- **The test journal and recipient** (slice 6g; §6.4.1, §6.4.2, §6.4.5): NonProduction mode's
  doubles, in a new package `Tessera-Dispatch`. The journal registers a key's complete association
  (idempotent for the same bytes, quarantined for others), authorizes each outbound attempt — at
  most one outstanding for a recipient without idempotency, whose unknown outcome stays unresolved
  until reconciliation —, takes the operator's reconciliation and acknowledges a resolution. The
  recipient creates one order per effect ID (`createIfAbsent`), or one per call without
  idempotency, or shows the defect of marking an ID seen before creating its order. Both can be
  made unavailable, lose a reply or answer ambiguously.
- **The outbox lifecycle at the home** (slice 6h1; §6.4.1, §6.4.2, §6.4.5, §7.3): where its
  configuration says so (`dispatchMode` `#nonProduction`), a home's leader registers each key's
  items with the test journal, has each attempt authorized, dispatches it to the test recipient
  under its effect ID with its order `[home, revision, ordinal]`, reports what it came to, and
  compacts the item once the journal acknowledges the resolution; every state change is an
  `OutboxControl` entry (OBC 93), and the outbox quota counts an item until it is compacted. A
  lost reply is resolved by another attempt under the same effect ID; a new leader reports an
  attempt of an earlier term as of unknown outcome. A simulated world keeps the journal and
  recipient across the homes' crashes and injects their faults. §7.3's drain test runs items 1
  to 4. Histories are written in the format's version 9; `stock-1` gains
  `replenish:reorderingBelow:`.
- **Unresolved deliveries** (slice 6h2; §6.4.2 L1649, §6.4.5 L1796, §7.3 L2501, L2511): with a
  recipient without idempotency an attempt of unknown outcome — a lost reply, or one a crashed
  leader recorded and never made — leaves its item `UnresolvedDelivery`; the leader makes no
  further attempt and looks the item up every 5 s until the test, as the operator, resolves it or
  authorizes one more. The drain test is repeated with a delivery left unresolved, while
  completions retire and a closed session is compacted: for three `T_retire` in a gate run apart
  from the suites, and for 1.58 in the suites. With the journal unavailable alone no committed
  result changes. While the journal is unavailable, a failed lookup of an unresolved item no
  longer shortens its 5 s poll (it had polled every 50 ms), and a leader decodes only the
  pending items that are due.
- **The outbox quota across a group's homes** (slice 6i; §2.4 L1031 to L1033, L1107): the group's
  leader keeps an account of every home's applied outbox backlog, which each replica reports to its
  voter as it applies, and reserves an effectful transition's charge from the group's quota before
  the transition is proposed. Where the group's quota cannot hold it, the attempt is
  `NotAdmitted(OutboxBacklogExceeded)` and records nothing, though its home's own quota would
  admit it; mutations without effects, reads and lookups go on. Two homes' sales at the quota's
  edge are admitted one at a time. A stalled outbox holds back its neighbour's effects until its
  items are compacted. A new leader holds the same account. The home's configuration carries the
  group's quota, and the profile reports the ratio, 1/8 (`TesseraGroupOutboxQuotaTest`).
- **§7.6's outbox lifecycle cases** (slice 6j; L2671 to L2675): a failure at the home's commit,
  the registration, the authorization, the dispatch and the order's creation, each ending with one
  order per effect; four keys dispatched side by side, and one effect dispatched by a deposed
  leader whose packet arrives after its successor's; a recipient that marks "seen" before it
  creates, whose lost order the run shows; an ambiguous answer without idempotency, not retried
  across a change of leader; two effects in one request registered whole after retirement,
  compaction and failover; another binding or effect set for a journaled key quarantined. The
  history format's version 10 adds `stock-1`'s `sellOneFor:andOneFor:`.
- **Sessions across processes** (slice 6k1; §1.5 L834, L857 to L882): a caller closes its session
  at the identity authority's process, and the homes, which ask it for the certification of
  closed runs at a scaled interval, close the certified range and compact it once `T_retire` has
  passed. The retirement run across processes shows it, and its caller writes the history in the
  format's version 10. The profile's difference 21 ends.
- **The journal's process** (slice 6k2; §6.4.5 L1789, §6.4.1 L1605, §7.3 L2502 to L2510): the
  test journal and recipient run in a process of their own (`TesseraJournalMain runJournal:
  recipient:`), recording every call before they answer it and replaying their records at a
  restart; nodes started with `journalPort:outboxQuota:` dispatch their homes' outbox to it, a
  call answered unavailable while it is down and lost when its connection ends. §7.3's drain test
  runs across processes, the journal's process killed with items pending and started again: the
  items drain and the refused key commits. A node now gives the authority's certifications to its
  home as a simulated world does, so that a closure's commit that finds leadership lost ends the
  home's leadership.
- **The models of Phase 0c, apart** (slice 6l; T27): two executable models of §7.8 on
  `stateright`, written from the specification alone. The reclamation model checks retirement,
  closure at the authority and certified ranges, compaction to markers, retired ranges and the
  horizon, a pin without a time bound, retirement under churn and late inclusion (L2805, L2846,
  L2848, L2850), and finds every reclamation fault one home can show; the outbox model checks an
  item's lifecycle against the test journal and recipient with their faults, reconciliation, the
  quotas with the drain test, and scoped progress (L2810, L2815, L2819), and finds the outbox's
  faults (L2873 among them).
- **A journal that does not know an item** (slice 6m; v1.6's third draft, §6.4.1 L1631, L1627):
  where the leader's lookup finds no record at the journal of an item its home holds `Registered`
  or `Dispatching` n, the journal has failed its assumption (§6.3); the home commits the item
  `UnresolvedDelivery` under its last attempt — from `Registered` directly, attempt 0 — and never
  registers it again, and only reconciliation takes it further. The test journal's `forget:`
  makes it fail so (the world's fault `{ #forget. effectId }`), and two simulated cases run it, at
  `Registered` and at `Dispatching`; a `Resolved` item the journal does not know stays `Resolved`.
  The test journal reconciles nothing it does not know (a difference of the profile). Every
  simulated run's history is of the format's version 11, the `journal` event `forget` added.

## Since TM5

What follows TM5's close-out, toward the slices that ROADMAP.md lists under 'Left open by TM5'.

- **Checkpoints withheld: the records come back within the bound** (slice 6d2a; §7.3 L2560 to
  L2563): with checkpoint storage withheld on two voters, sessions closed at the authority and the
  home for longer than the inclusion lag bound and `T_retire` together are not compacted, no prefix
  is dropped, and the session-retirement records grow; once the storage is back the next checkpoint
  qualifies within the bound, each closure waits its whole delay from that inclusion, and one
  retired range is all that is left (`TesseraRetirementRecordsTest`). The cases of retired ranges
  and of the records take Raft timing × 10: under the default the heartbeats were most of their
  events, and the expanding run had come within a thousandth of a test's step budget.
- **Leaders that do not stay, a first part** (slice 6d2b; §7.3 L2525 to L2528; §1.5): a
  completion and a closed session under a leader changed every 15 to 25 s, and every 1 to 4 s,
  with no leader for part of each change and the voters' timers far apart, one fast and one slow
  by the rate bound (`TesseraLeadersThatDoNotStayTest`, on `TesseraChurnCase`): both are retired
  and compacted, each term's waiting tail samples what §1.5 bounds, and nothing goes before
  `T_retire` of real time from its inclusion. §1.5's two examples, a 10 s and a 240 s tail
  (`TesseraWaitingTailTest`). Fixed in the simulated world: a home's wake now runs on its voter's
  timer, where a leader fast by the rate bound had ticked a hundredth late by its own. Waiting that
  begins late in a term ticks from where it began, and three broken ledgers — doubling from the
  term's start, crediting across leaders, ticking once an interval — are each caught
  (`TesseraLedgerVariantTest`; a configuration's `ledgerVariant`, which only a test sets).
- **A delayed anchor, a first part** (slice 6d2b; §7.3 L2532 to L2535): a session's compaction
  whose commit, or whose news to the leader, is held back 65 s under a disposition period of 60 s
  (the world's `#holdOnProposal`): the record is kept for the period after the commit, and its
  baseline is the first tick the leader proposes once it knows; a ledger that anchors as the
  compaction is proposed drops it within a second of the commit (`TesseraDelayedAnchorTest`). A
  new leader that learns late of an earlier term's compaction ticks as soon as it knows. An
  inclusion record held back both ways retires the completion no sooner than `T_retire` after
  its tick, and a leader that records an inclusion before it holds the verifications is caught
  (`TesseraHeldInclusionTest`).
- **TESSERA v1.6** (2026-12-05): the administrator's revision, committed unedited in place of
  v1.5's fourteenth draft. It answers every finding that ADR-T01 had collected for the
  administrator (its note 'TESSERA v1.6'); edition 16's files and `P0-default-22` are unchanged.
  The port's references to the specification's lines (1,747 in 90 files: the documents, the Rust
  tests and models, the comments of the project's sources) now cite v1.6, each mapped to the line
  that holds the same paragraph. What v1.6 asks of the port comes in slices 5k to 5q.
- **The checker decides `shop-2` and version 4** (slice 5j, its checker's half, written apart
  under T27): the history format's operation specification `shop-2`, for TM5's staging cases
  (shelves, catalogues, chains, blobs, marks, and what a turn keeps), allowed from version 2, and
  its version 4, a world of several groups, each with its log; the oracle's reader and rules for
  both, with fixtures.
- **The simulated world writes them** (slice 5j, its writer's half): a world whose homes are open
  in more than one group writes the format's version 4 (`TesseraWorld historyLines`;
  `TesseraHistoryWriter linesFor:log:groups:`), each group with its voters, its homes and its
  whole committed log, for which the world now keeps the entries a compaction drops by group
  (`committedLogOfGroup:`); the shop is written as `shop-2` from version 2. The format's `shop-2`
  gains the three publications two cases used and it lacked (`publishLink:holding:`,
  `publishLeaves:`, `publishHolderOf:`), and the oracle, written apart, their rules with fixtures.
  The oracle now accepts every one of the 159 simulated cases' histories
  (`export_histories.py --every`), where it decided 87 of 151 at TM5's close-out.
- **v1.6's further waits** (slice 5k, its first part; §7.2 L2312, L2313): 'Not held by another
  home' now asserts that once the answer shows the leaf published, the leaf's fetches name the
  answer's revision (the lagging replica declines the first, another supplier answers the next),
  and slice 5g's case is v1.6's 'A second wait in the same pass'. v1.6 describes these cases with
  a lagging replica, which the port's ran already, and moves those with a collected member to
  §7.5, not run. L2316's repeat, with an OID whose range the stager does not know, comes with
  slice 5m's routing by range reservation records.
- **An observation follows an observation** (slice 5l; §2.3 L966, §7.2 L2305, L2306): where a home
  holds a request, its last state-dependent entry was an observation and no other work waits (a
  ready attempt, or work a tick made due), the next entry is the observation that answers it; the
  NoOp the port committed between them at an idle home, as the fourteenth draft of v1.5 required
  (finding 9), is gone, and with it the publication report's count of them. A new case,
  `TesseraPublicationTest>>testARequestJustAfterAnObservationBeganIsAnsweredByTheNext` (L2306),
  shows the second request answered by the very next entry; the thousand-key case (L2305) keeps
  its bound with B's queue full. The history format says so; the oracle's rule follows apart (T27).
- **Routing by range reservation records** (slice 5m; §1.2 rule 5, L453 to L456; ADR-T01 finding
  10): a leader learns a declared OID's home from the ranges its home's state holds, the
  deployment's records of every home's first reservation (the static directory keeps them with each
  home's group; a node's loop holds them from the deployment's facts), and the ranges its lookups'
  answers named, which it caches with each answer's record (`TesseraRangeCache`); it looks up an OID
  that none holds, whatever its key says. A lookup's answer, on the authority's wire too, carries
  the record `{ home. low. high }`. An OID of a placed home's key outside that home's reservations
  is now `Rejected(NotYetPublished)` naming the turn's own home, not the home its key names, and
  that rejection names the revision of the state the evaluation read (L456, L2287), not the revision
  the turn is recorded at. A fetch made while a lookup is out leaves the looked-up OID a share of
  the staged-byte bound, so that the OID is fetched at once when the lookup names its home (L2293's
  repeat). New cases in `TesseraLookupTest`: an OID of a range reserved later, looked up and its
  range cached, and an OID of a placed home's key outside its reservations. L2316's repeat, left
  from slice 5k, runs in `TesseraLookedUpRangeTest`: with ranges of 24 OIDs, B spends its first
  reservation and publishes the chain in a further range; the key at A awaits the authority once and
  B once, and commits. A leader caches the records its port answers too, so that the port is asked
  once a range. A rise of the floor that refuses the credential of a lookup's answer takes the range
  cached from it (L465): every attempt that fetches, awaits or holds an observation's answer for an
  OID of that range looks it up again, giving up its place for the wait, and an observation's answer
  kept for the OID serves only once the new lookup names the home that gave it (L2294's third
  repeat). Early shedding and probes look only at objects whose range the leader holds (L493): an
  attempt that declares an object of no known range is not shed on its account (`TesseraProbeTest`).
  L2290: a key sent once B has published in a range reserved after A's leader cached B's first is
  looked up and commits.
- **Fit on what staging counted, fact charges included** (slice 5n; §1.2 rule 6, L470; ADR-T01
  finding 11): a staging whose count passes the staged-byte bound, a fact's charge as much as an
  object's size, ends `NotAdmitted(LimitExceeded(stagedBytes))` before it fetches more, so that the
  order in which sizes and facts arrive does not decide it. Before, a closure that filled the bound
  to within less than a fact charge, beside a declared OID under which nothing is published, was
  admitted once the observation's answer came after the closure. A new case,
  `TesseraFetchWindowTest>>testAFactChargePastTheBoundIsRefusedLimitExceededInEitherOrder` (L2229),
  reads a link of B that holds an object of a third home, so that B's answer arrives once before the
  closure is staged and once after it; both attempts are refused.
- **A status observation names its answer alone; `PublicationObservation`** (slice 5o; §2.1 L918,
  L923, §2.4 L1040, §7.2 L2142): a logged status observation of a retired request records edition
  16's answer 4, `RetiredRequest`, its disposition being the key's retirement evidence, which a
  checker reads from the log; the port's answers 8 and 9 (decision T40) are withdrawn, and
  histories carry 4 since. An observation of publication is logged with type
  `publicationObservation`, appended to the log's types so that earlier codes stand; the history
  format's versions 3 and 4 still write it as `strictObservation`. A strict read refused for a full
  store is `Unavailable(ResourceExhausted)`, as L1002 spells it. New
  `TesseraFailingHomeTest`: L2297 (a queue full of attempts that wait) and L2300 (a session that
  closes during a wait) in one group, B's observations held back while its suppliers answer, as
  L2142 makes a home that cannot make an entry.
- **What a rebuilt voter keeps of its vote** (slice 5p; §2.1 L904, §7.3 L2499): a rebuild restores
  a voter's log and state alone, and keeps its term and vote where their record verifies. Where it
  does not, the voter may have cast a vote it no longer knows of, so it votes no more under its
  membership and rejoins only as a new voter: the memory store now refuses that rebuild
  (`TesseraStoreRefused`), as the file store did with neither copy of the record intact, where it
  used to abstain in that term alone. `TesseraRaftNodeTest` gains L2499's two cases, run over
  both stores: a voter that votes and then has its log corrupted keeps its vote and grants no
  second in its term; one whose record of its term and vote is corrupted is not rebuilt, and the
  other two elect and commit without it.
- **The dependency set** (slice 5q; §1.3 L582, L583, §2.1 L923, L925, Appendix A L3332, §7.2
  L2205): a turn records its dependency set, each published object of its own home that it read,
  tested or stored into, once, in the order of their OIDs, with the version it read
  (`C(TCE(OBJ))`), as its transition's expected versions; a rejection records its set as a commit
  does. The home takes the turn's reads from the kernel (`Transaction recordReads` before the
  evaluation, `readObjects` right after it; H14) and maps them to its published objects as it maps
  what the turn wrote (`TesseraHome dependenciesOf:written:`), with each object whose flag the
  turn tested, which the home answers from its table without reading it (`TesseraTurn tested`;
  found by the checker written apart); objects staged from other homes are not in it. Each
  dependency is charged 32 bytes toward the transition bound, where the binding's declared
  dependencies were charged until now, and a set of more than 10,000 objects is refused
  `NotAdmitted(LimitExceeded(dependencySet))` (`TesseraProfile dependencySet`), nothing recorded.
  Every replica checks each expected version before it installs a transition (`checkExpected:`),
  so a replica whose version of an object a turn only read has diverged is quarantined too. The
  profile `MT-P0-1` is at version 3: its difference 4 (no read set) is gone. New cases:
  TesseraHomeTest's 'tests - dependencies' (each object read once; an object stored into, and
  one the turn publishes; one whose flag is tested; a rejection's set; the bound),
  TesseraGroupRecoveryTest's read-only dependency at another version (a sale of a sold-out
  stock). The bound is the configuration's `dependencySet`, the
  profile's unless a run scales it (`withDependencySet:`), and the bound's case scales it to 100:
  at 10,000 it would publish 9,999 objects in one turn, about 8 s in the image, past a test's
  step budget under `manytalk test`. A turn's versions are now put in order from the table's own
  order of OIDs (`TesseraHomeTable inOidOrder:`), not sorted by their bytes.
- **The history format's version 5** (slice 5q): version 4's layout for every shape, one home in
  one group included; a `mutationCompletion` carries its `dependencies`, `{oid, version}` each;
  an observation of publication is an entry of type `publicationObservation`; and
  `LimitExceeded(dependencySet)` is a refusal. The simulated world writes every run in it, and
  the node caller its histories (`TesseraWorld historyLines`, `TesseraNodeCaller`); the tests of
  versions 3 and 4 name their version. A rejection's or a query failure's detail of reasons 5, 10
  and 11, the array of its elements in edition 16's R7, is written as such
  (`TesseraHistoryWriter detail:`), where the writer refused it in every version until now.
  TesseraStagingTest's new case: a turn that reads only what was staged from another home has no
  dependency, one that stocks its shop has the shop among them, a rejection carries its set, and
  the observation of publication is typed.
- **Waits on real loops and joined bytes no longer spend steps** (2026-12-08): a node's port
  waits for its loop's answer by sleeping a millisecond between looks outside a transaction
  (`TesseraNodeLogPort await:otherwise:`), where it spun on `Processor yield`; and a store's
  records, its whole-file reads and a memory disk's appends are joined by primitive copies
  (`TesseraByteWriter join:`), where `ByteArray`'s `,` (ValueSequence's) adds byte by byte, about
  118 steps a byte, so that a log's appends grew quadratically in steps.
  `TesseraLeasedNodeLoopTest`'s `testAKeyRetiresOnRealLoops` spent some 330 million steps in
  8 s, 195 million of them in its homes' waiting turns, and under `--workers 2` ran out of its
  step budget about one seed in five, with the JIT on and off; it spends about 46 million now,
  flat in time. The leased real-time cases take 8 to 9 s a test by their schedules, close to the
  parallel runner's 10 s default, so the project's parallel runs name `--timeout 30`
  ([docs/testing.md](docs/testing.md)).

- **Copies of remote objects** (the decisions T53 to T57; ADR-T01 D.11; profile version 4, edition
  MT-2): a stand-in's `deepCopy` is a local copy with nothing remote left in it, read from one
  snapshot at the object's home — a strict query of the port's operation `tesseraSnapshot`,
  answered from the applied versions with the port's record SNAP (90) — with the deeply immutable
  objects of other homes fetched as closure bundles and a mutable one refused. `level1Copy` keeps
  the objects of other homes as stand-ins, their classes named by `tesseraClassesOf:`. A local
  deep copy holding stand-ins copies deeply immutable ones in and refuses a mutable one, once its
  walk is complete; so does the deep copy of a shared graph (D180, main's WS-K75), whose walk runs
  inside one transaction and asks the routes after it, wherever the graph holds the stand-ins —
  a slot, a member of a `Set` or a `Bag`, a dictionary's key or value. Classes match strictly by
  name and instance variables. Every kind of copy is also made while `allocateDuring:` selects a
  shared region, and is then the region's: the copier and its decoders, allocated there with the
  copy, hold no block, which no object of a shared region may hold (`BoundaryViolation` before).
  Refusals are `DeepCopyRefused` with a reason, a subject and whether a retry may help;
  `deepCopyIfRefused:` answers a block instead. New: `TesseraCopier`, `TesseraSnapshotDecoder`,
  `TesseraCopyRead` (a copy inside an application's own transaction is refused,
  `insideTransaction`), `TesseraCopyTest` (15 tests), SNAP-01; the guide says how an application
  copies mutable objects of several homes consistently itself.
- **The history format's version 6, and every history decided** (slice tessera-checker-gaps,
  2026-12-15; §1.2 rule 5 L453, §7.2 L2293; §1.1.3 L324–L325, §7.2 L2239): the format carries the
  identity authority's further reservations as `reservation` events, so that an OID of a range the
  home's log does not hold resolves to the home it was reserved to, and `shop-2` names the request
  `republish:`. The simulated world notes each further range the authority reserves
  (`TesseraWorld noteReservation:`: a leader's, which the world carries, and a case's own through
  `TesseraGroupCase reserve:number:for:`), and `historyLines` writes version 6; a node's caller
  across processes stays at version 5. The checker written apart (T27) reads version 6, checks the
  events against the header and the logs, and models `republish:`, with 15 new fixtures. It now
  accepts every one of the 201 simulated cases' histories (`export_histories.py --every`), where
  it decided 199 before.

- **TESSERA v1.6's third draft** (2026-12-17): the administrator's revision answers the nine
  findings of slice 6l's models (an outbox item compacted only on the journal's acknowledgement; a
  journal that does not know an item; an authorized attempt the home has not recorded is an
  `UnresolvedDelivery` at a recipient without idempotency, not resumed by a new leader; "resolved"
  in §2.4's backlog isolation; a range's delay from the closure that first closed each session; the
  time within which condition 4 is met; step 10's count; the journal's assumption; the party that
  never closes), and changes nothing else. Committed unedited; the port's 3,745 references to the
  specification's lines, in 143 files, now cite it.
- **TESSERA v1.6's second draft** (2026-12-15): the administrator's revision answers the six
  findings of TM6's design note (the outbox lifecycle cases of §7.6 in 0c's gate; the
  session-retirement records defined; the bounds on open sessions at a home and at the authority
  with their refusal; the outbox quota refused only after the evaluation, as the port does; a
  compaction with an empty run recording nothing; the drain test's span), and changes nothing else.
  Committed unedited; the port's 2,221 references to the specification's lines, in 104 files, now
  cite it. The 0a report states the two parts of 0a the port builds in TM6: the coverage of one
  session and the bound on open sessions.

### Under the hood

- **Main's batch AY merged (D190, WS-K93, WS-D3; slice 6.0)**: identity is the virtual machine's.
  The runtime answers every send of `==` and `~~` before any lookup, and the policy refuses either
  defined outside `Object`, so `RemoteStandIn` drops its own; two stand-ins of one OID and
  timeline stay identical by their bodies. A stand-in now carries `Object`'s five `perform:`
  forms, which send their selector again: `perform: #==` is the runtime's answer, as for every
  receiver, and any other selector is forwarded as itself, no longer as `perform:with:` (ADR-T01
  D.3 and D.4 amended; `RemoteStandInTest >> testPerformSendsTheSelectorAgain`). Main's
  `docs/understand/architecture.md` is split into `docs/understand/architecture/`; the branch's header row, bits-6-7
  bullet and stand-ins paragraph moved to `object-header.md`. Main's copy-timing hold measured
  `RemoteDeepCopies` (D180's hood) against `DeepCopies` on the branch's binary: 0.7 % to 4.7 %
  more per copied object, most under the JIT and on the Dictionary graph.
- **Main's batch AX merged (D189: WS-K89 to WS-K92)**: the MCP endpoint waits for an event
  instead of polling, both compilers inline `ifNil:` and its kin on literal blocks, a safe
  callable over immutable bindings shares one environment, and `serve` and `mcp` collect in quiet
  gaps. The hood adds no store into shared cells (WS-K89 announces every one) and uses no safe
  callable; a stand-in's own `ifNil:`, `ifNotNil:` and `ifNil:ifNotNil:` answer as the inlined
  identity test does (ADR-T01 D.3 amended). `SpikeTurnTest` waits for its log actor, so that no
  turn of it is left running under two workers (WS-K79's report).
- **Main's batches AV and AW merged; the test run's data directory reaches every session**
  (WS-K80W, WS-K84 to WS-K88, D186 to D188; ADR-T01's notes of slice tessera-hood-data amended):
  `manytalk test` opens a session afresh after a test that left something running (WS-K77) and,
  under main's new `--jobs N`, runs sessions side by side in processes of their own (WS-K86).
  The scratch data directory each run grants (H5) now reaches both: a renewed session keeps the
  run's, and each `--jobs` session makes one of its own. `scripts/check.sh` takes main's lanes
  and tail (WS-K85) with TESSERA's tools' tests and plugin check (T36) in them.
- **A stand-in answers Object's header queries itself** (the administrator's agreement of
  2026-12-15; ADR-T01 D.3 amended): `basicIsInRegion` and `basicIsShared` join the stand-ins'
  protocol, read from the stand-in's own header — false, a stand-in being immutable, wherever it
  was made — instead of being forwarded to the home, which answered for its resident. The slot
  accessors `basicAt:`, `basicAt:put:`, `basicSize` and `basicResize:` stay forwarded, as
  `instVarAt:` is: they are the remote object's fields. `RemoteStandInTest` has a new test.

- **Main's batch AT merged; deep copies defer stand-ins** (WS-K74 to WS-K78, version 0.8.1;
  D180; ADR-T01 D.11 amended): main's `deepCopy` is now one walk read in one moment
  (`DeepCopies`), inside one transaction once it reaches an object another execution may write,
  where no home can be asked. The hood's `RemoteDeepCopies`, the map every deep copy walks with,
  defers each stand-in the walk meets (K75's `defersCopyOf:`, by `Behavior >>
  describesRemoteObjects` and `isRemote`) and asks its route once the walk is complete — after
  the walk's transaction, or inside the caller's —, a `RemoteCopyPlaceholder` standing for it in
  a rebuilt `Set`, `Bag` or dictionary key meanwhile, so that the rebuild never sends it `=`.
  `RemoteLevel1Copies` marks a level1 copy; `RemoteObject >> deepCopyIn:` takes K75's rule in
  place of `isOwnedByCaller`. `RemoteStandInTest` has three new tests. The primitive table: 322
  rows, 78 in the kernel table's third column.
- **`deepCopy` and remote objects** (slice tessera-hood-deepcopy; D174 (3); ADR-T01 B.1, D.3 as
  amended): a stand-in answers `deepCopy` and `deepCopyIn:` with itself from the stand-ins'
  protocol, so that a deep copy shares it, as the receiver and as a referent, and sends nothing
  to the home; `copy` stays forwarded. A resident is deep-copied inside its home as an identity
  object is: `RemoteObject` defines `deepCopy`, `deepCopyIn:`, `deepCopyInto:` and
  `deepCopySlotsIn:` as `IdentityObject` does (before, `Object`'s answered the resident itself).
  `RemoteStandInTest` pins both.
- **Copies of remote objects go to their class's route** (slice tessera-hood-copy; T53 to T57;
  ADR-T01 D.11, B.1 and D.3 amended again): a stand-in's `deepCopy`, `level1Copy` and a local
  deep copy meeting it (`deepCopyIn:`) go to `RemoteObject class >> remoteCopyOf:mode:in:`, in
  modes `#deep`, `#level1` and `#inGraph`; by default `RemoteRouteMissing`. New in the kernel:
  `DeepCopyRefused` (reason, subject, `isTransient`; a typed escape schema) and
  `Object >> deepCopyIfRefused:`, repeated in the stand-ins' protocol; a resident's `level1Copy`
  keeps the stand-ins it meets. This replaces the stand-in answering itself of the slice above.
  `RemoteStandInTest` has four new tests.
- **Main's batch AP merged** (96519eee; WS-J6b, WS-L1a): under the JIT an attempt and a family
  member outside its attempt run the scaled quantum as sub-quanta that poll every 1 024 steps.
  Round L's first library slice brings `deepCopy`, `instVarNamed:`, `ifNotNil:ifNil:`,
  `assert:`, `Random`, `ScaledDecimal` and `Point` to the kernel; its three primitives join the
  table after main's rows (318 entries, 179 transactional, with the branch's).

- **Main's batch AO merged** (24d6badc; WS-J6, WS-L0): under the JIT the parallel executor's
  quantum outside an attempt is 8 × 1 024 steps; the steps a process counts and every step
  budget are unchanged. Round L's audit (`docs/maintain/archive/library-audit.md`) reads the branch at 008bc3f5
  and lists what it brings to slices L3 to L6.

- **Main's batch AI merged** (d485d39d; WS-J3b2): x86-64 compiles `InAttempt` code too, and
  `mt_jit::COMPILES_IN_ATTEMPT` is gone. `run_in_attempt` keeps H14's test, so an attempt that
  records its reads runs interpreted on both backends, and H14's JIT test runs its control loop
  compiled on both. The x86-64 golden listing is regenerated under TESSERA's send prelude mask.
- **ManyTalk 0.8.0 merged** (c333690d): the JIT is on by default under the parallel executor,
  so the project's tests under `--parallel` and `--workers 2` run with it, and they are the
  project's standing runs beside the reference executor's; the live image runs `--workers 4
  --jit on` (the administrator's decision, 2026-12-08). The version line keeps TESSERA's runtime
  layout 11.

- **Main's batch AH merged** (6f22519c; WS-J3b1, WS-W6): attempts may run compiled `InAttempt`
  code with the JIT on, through `run_for`'s new `run_in_attempt`. H3's step limit (`Transaction
  stepLimit:during:`) wraps it: compiled code is given the steps left under the limit and ends at
  its first poll past them, at most one straight-line run late, where the interpreter ends exactly
  at the limit (ADR-019 B.12 as amended; ADR-T01's notes of H3). A test with the JIT on and under
  its exit stress shows the interpreter's answers.
- **The read set of an attempt** (H14; slice tessera-hood-readset; TESSERA v1.6 §1.3 L582, the
  administrator's decision of 2026-12-05): `Transaction recordReads` makes the running attempt
  record, until it ends, the distinct objects whose contents its code reads in the process's own
  storage — slots, bytes and words, by bytecode and by primitives —, and `Transaction
  readObjects` answers them, each once, in the order of their first read (rows
  `transactionRecordReads`, `transactionReadObjects`). Left out are the attempt's own
  allocations, completed values and read-only objects, runtime-protected objects, shared storage
  and an object's header (class, size, identity). A retry or an abort drops the record, an
  `atomicNested:` block's end keeps its reads; a recording attempt runs interpreted, and
  `parallelCollect:` and its kin are refused while it records. The barrier tells the access mode
  of each owned read (`AccessMode::read_owned`), whose hook is empty in ordinary execution; the
  record deduplicates by a last-object filter and an index by identity hash, valid across a moving
  collection (ADR-019 B.3 and C.12 as amended). Kernel-Tests gains `TransactionReadObjectsTest`;
  the home's use of it is slice 5q's dependency set (above).

## TM5 — Phase 0b's staging, several homes (2026-12-05)

The staging half of Phase 0b, with several homes in a group and several groups in the simulated
world (decisions T49 to T52; ADR-T01's notes of TM5).

### Several homes in one group (slice 5a)

- **A checkpoint per home** (slice 5a1; §5.1, L1015): a voter's store keeps the latest verified
  copy of each home of its group — in memory by home, on a node's disk as a file per home under
  `raft/checkpoints/` — and compacts its log only through a cut that every home's copy covers,
  so that the log keeps what one home still needs. A snapshot carries every copy through the
  least of their cuts, the peer wire's answer to an append lists the voter's copies, and a home
  asks for its own copy by home. With one home nothing a run shows changes.
- **Simulated runs take about a quarter fewer steps** (slice 5a1): the simulated voter's store
  checks an entry, its term and vote, and its record of eligibility once, and again only after
  it changed — a damaged record is always checked — instead of at every read, so that the long
  simulated cases stay within `manytalk test`'s step budget under the reference executor; the
  project's tests take 66 s there where they took 85 s.
- **Two homes in one simulated group** (slice 5a2; §1.1.2, T50): the simulated world opens
  every home asked of it in its group, and each voter runs a replica of each, named
  `{ node. home }`. A voter's commit, election, loss of leadership and crash reach all its
  replicas. A test names the home it addresses (`invoke:operation:node:home:at:replyTo:`,
  `homeOf:home:`, `checkpoint:home:at:`), and the world's selectors that name none mean the
  home opened first, so TM2 to TM4's cases run unchanged. `TesseraSeveralHomesTest` runs two
  homes: each commits its own, a crash and a restart, compaction, and a follower that installs
  both homes' copies.
- **A home's inclusion record compacts what every home's copy covers** (slice 5a2; L1015): the
  voter drops its log's prefix through the least of the record's cut and the other homes'
  copies, where its copy of that home covers the cut (`compactThrough:home:by:`). Before, two
  homes that checkpointed at different times kept the log from ever being compacted again.
  With one home nothing changes.
- **A static directory** (slice 5a3; §1.1.2, Appendix A): `TesseraDirectory` records each
  home's group at placement generation 1 before its creation commits, never moves it, and
  refuses more than 64 homes. The simulated world records every home it opens, and refuses a
  configuration of another group. A group case makes a further home's configuration from the
  identity authority's facts of it, as a node does.
- **The history format's version 3** (slice 5a4; §1.1.2, §2.1, T27): a history of several homes
  lists them in its header, each with its operation specification, initial state and first
  reservations; every invocation names its home; the entries are the group's log, each with its
  home and that home's revision; a binding and a query carry their declared dependencies
  (`declared`); a delivery may be refused `UnstagedDependency` or `LimitExceeded(stagedBytes)`
  (§1.2 rules 3 and 6). Version 3 grows with TM5's slices, none changing what an earlier one's
  history means. A simulated run of several homes is written in it, a run of one in version 2 as
  before.
- **A home's creation is a `PlacementControl` entry** (slice 5a4; §2.1): the home's open
  committed its root as an `Installation`, a move's transition in §2.1, which types `HomeCreate`
  as `PlacementControl`. Version 3 writes it as `placementControl` (`homeCreate`); versions 1
  and 2 still write `installation`, so the process gate's histories read as before.
- **The checker reads version 3 of the history format** (slice 5a4, tessera-checker-v3; §1.1.2,
  T27): written apart from the implementation, from the format and the specification alone, it
  reads the header's `homes`, an invocation's `home`, a binding's and a query's `declared`
  (edition 16's R6, which receipts and read observations now encode) and `placementControl`
  `homeCreate`, and refuses in each version what the version does not know — version 3's
  `notAdmitted` reasons `UnstagedDependency` and `LimitExceeded(stagedBytes)` among them. It
  checks each home over its own history (its keys, revisions from 1, allocation, retirements,
  ticks, checkpoints and closed sessions, its creation first after its blocks), and across the
  homes the group's one log: listed homes, one term and one home at each index, and no OID or
  effect ID of two homes. Fourteen new fixtures, three accepted, nine rejected and two the reader
  refuses; `TESSERA_HISTORIES` reads every version ([checker.md](docs/checker.md)).

### Declared dependencies (slice 5b)

- **A request declares what it reads at other homes** (slice 5b1; §1.2 rule 2): `Tessera
  atomicOn:reading:testing:requestId:do:` and its send form fill the binding's declared
  dependencies, objects for reading and objects whose flag alone the turn tests. The declarations
  are part of the binding, so a retry with other declarations is a `TesseraRequestIdConflict`
  (edition 16 BIND-09). A declaration of the turn's own home stages nothing and costs nothing;
  one of another home is answered `NotAdmitted(UnstagedDependency)` until slice 5b3 stages it,
  and never recorded against the key.
- **A replica supplies what a stager fetches** (slice 5b2; §1.2 rules 4 and 5): `TesseraHome
  answerFetch:` answers a fetch of a root OID with a byte limit from the replica's applied state,
  leader or follower, as a `TesseraBundle`: the closure bundle — the root, then what it reaches
  breadth-first, each member counted at its size plus the fact charge, every OID not sent listed
  as omitted —, a mutable root's fact alone, a root's size where it does not fit or the limit is
  zero, nothing published, or declined. Its items are edition 16's of a statement of staged
  objects and facts (type 14), each with the revision that published its object, which the home
  now records and a checkpoint carries (position 25 of its content). The replica's machine signs
  the statement; in the simulated world a fetch is a delivery the replica answers outside its
  queue, signed on the way back with the voter's credential as a replica of the group, and the
  history notes none of it. `TesseraProfile` gains the staged-byte bound and the fact charge.
- **A home's leader stages what a request declares** (slice 5b3a; §1.2 rules 3 to 8): an attempt
  that declares objects of other homes waits at its queue position for one of four staging places,
  given in the order of positions, and the slot goes to the earliest attempt that is ready. Its
  leader fetches each declared object from a replica of the object's home, one fetch at a time under
  the staged-byte bound (up to 16 at once since slice 5e5c), verifies the signed statement with the
  credential that now travels with the answer (rule 4), stages the members, a mutable object's fact
  and a tested object's size, follows the omissions, and checks again at the slot that the declared
  closure is staged. A verified size that the bound cannot hold refuses the attempt
  `NotAdmitted(LimitExceeded(stagedBytes))`; an answer that does not verify or finds nothing
  published, `NotAdmitted(UnstagedDependency)`. On TM1's one-replica log, which reaches no other
  home, a declaration of another home stays `NotAdmitted(UnstagedDependency)`, and until slice 5b4
  so does a turn that reads a staged object, which is never recorded as `UndeclaredRead`.
- **The staging deadline, and the staging values in a home's configuration** (slice 5b3b; §1.2
  rules 6 and 8): a staging still fetching ends at its deadline, 10 seconds from the start of its
  pass, with `NotAdmitted(UnstagedDependency)`, never `LimitExceeded(stagedBytes)` for being
  slow; its late replies are discarded unread and its staging place goes to the next attempt,
  while a staging that completed keeps its place until its evaluation. `LimitExceeded` now needs
  a verified size that with the fact charge passes what the bound has left.
  `TesseraHomeConfiguration withStagedBytes:places:deadline:` scales the bound, the places and
  the deadline for a gate run, and the simulated world can silence a supplier
  (`#silenceSupplier`).
- **A turn reads what was staged** (slice 5b4; §1.1.3, §1.1.4, §1.2 rule 7): inside a turn, a
  send to an object of another home — through a stand-in, or a stored reference in a field of the
  home — is decided from what was staged for the attempt. A member of the declared closure is read
  from the turn's copy of its staged version, made the first time the turn reaches one; the flag
  test, and `publishDeeplyImmutable` sent to such an object, are answered from the staged fact; a
  read of a declared mutable object is recorded `Rejected(CrossHomeTransaction)`, naming it, and a
  read of anything else `Rejected(UndeclaredRead)`, a deeply immutable object declared for testing
  alone among them, whether or not the application catches the signal. A copy kept in a field is
  stored as its object's reference, a copy answered as the result is its object's live reference,
  and a store into a copy is `Rejected(ImmutabilityViolation)`. A turn that reads a staged object
  is no longer refused `NotAdmitted(UnstagedDependency)`.

### Several groups in the simulated world (slice 5c)

- **Two groups on the same three machines** (slice 5c; T50; §1.1.2, §1.2 rules 4 and 6): the
  simulated world can host several groups of three voters, each machine running one voter of
  each group; each group elects its own leader, keeps its own log and runs the homes the static
  directory places in it. A stager's fetch reaches the other group's replica on the stager's
  machine, signed under the machine's one credential, which has a role for each group, its
  statement naming the supplier's group; with that group down, the staging ends
  `NotAdmitted(UnstagedDependency)` at its deadline while the staging home's group goes on
  committing. Only the first group holds the identity authority's leases, and the history is the
  first group's: a gate configuration beyond `P0-default-22`'s one group. `TesseraGroupCase`
  gains `groupCount`, `leaderOfGroup:` and `newHomeConfigurationInGroup:`; a run of one group is
  unchanged.

### Time in staging (slice 5d1)

- **Slow and silent suppliers, measured** (slice 5d1; §1.2 rules 6 and 8; §7.2 L2248–L2253,
  L2263–L2268, L2274, L2277, L2278): the simulated world's suppliers can be slowed on large answers
  (`#slowSupplier`) and made to sign one member to a reply (`#signEach`), so that a chain arrives
  one member after another; a stager's leader keeps the record of each staging place it gave up, on
  its monotonic timer, and counts the replies it discarded unread. `TesseraStagingTimeTest` shows
  that a closure that fits the bound but not the deadline ends `NotAdmitted(UnstagedDependency)`,
  never `LimitExceeded(stagedBytes)`, and gives its place to the next attempt in queue order; that a
  reply after the deadline is discarded unread; that slow attempts hold places no longer than the
  deadline and a key behind them waits within the bound; and that keys of a supplier that never
  answers suspend nothing. Each run reports its reply times and holds beside the deadline.

### Probes and early shedding (slice 5d2)

- **Probes, and attempts shed early** (slice 5d2; §1.2 rule 8; §7.2 L2266–L2268, L2270–L2272,
  L2274, L2275): a stager's leader probes each home a staging fetches from, a fetch of limit zero
  answered by a reply that verifies within one staging deadline — a statement that nothing is
  published counts, by lineage and timeline alone — and failed at its end. Where its own last probe
  of such a home failed in its current term no longer than a deadline ago, with none answered since,
  an attempt waiting for a place ends `NotAdmitted(UnstagedDependency)` before it takes one, so
  silent suppliers no longer hold places; a staging that ended at its deadline, an earlier term's
  probe, or another machine's report is no evidence. Probes follow one another while attempts for a
  silent home keep coming, so shedding ends within a deadline of its recovery. `TesseraProbeTest`
  runs the shedding, recovery, new-leader and probe-of-nothing cases; the slow suppliers of
  `TesseraStagingTimeTest` answer every probe, and no probe of them fails. The leader's record is
  `TesseraProbes`, leader memory, which `probeReport` and `shedRecords` read.

### Observations of publication at the object's home (slice 5e1)

- **The observation, at the home that would publish** (slice 5e1; §2.3 'Observations of
  publication'; §7.2 L2280 and L2281 at the object's home, L2282): a request of another home's
  leader (`TesseraObservationRequest`) takes no queue position and is never `QueueFull`; the leader
  keeps the latest of each requester, and a follower, or a replica that loses the lead, redirects
  it. When the leader holds a request, its next state-dependent entry is an observation unless the
  preceding one was: one entry, OBP `[77, homeId, revision]` (log type `strictObservation`, the
  port's own record, since edition 16's OBS has no kind for it), answers every request held, from
  every home, each OID published, unpublished or spent as the state at that revision shows
  (`TesseraObservationAnswer`, with the answering machine's credential). TRN, OBV, NOP, SCL and OBP
  take the slot and are counted as they are applied. Where the last was an observation, a request
  is held and nothing else is ready, a NoOp takes the slot first (finding 9 for the
  administrator: §2.3 forbids two observations in a row, so an idle home would otherwise never
  answer). The history format's version 3 writes OBP as `{"observation": "publication"}`, and the
  checker reads it and refuses two in a row. `TesseraPublicationTest` runs the B side.

### Awaiting publication, and the decision (slices 5e2, 5e2b)

- **An attempt that awaits an observation** (slice 5e2; §1.2 rule 5, 'An object under whose OID
  nothing is published'; §2.3; §7.2 L2237–L2240, L2280, L2285): a supplier's reply that nothing is
  published under a declared OID no longer ends the attempt `UnstagedDependency`. Once nothing is
  left that the attempt knows to fetch from that home, it awaits the home, and its staging is not
  complete while it does. The stager's leader sends the home's leader a request for observations
  of publication at once, one outstanding to each home, naming whole attempts in the order of their
  positions, each OID once, up to `k` OIDs, as many as the binding bound holds (478 since slice
  5e5b, below; `TesseraObservationRequester`, `TesseraProfile observationOids`), and sends the
  next at once when the answer arrives or the channel closes. An answer that verifies, from the
  home in the stager's lineage and timeline with a credential that the floor admits in the role of
  a replica of the home's group, serves only the stagings that began before its request was sent.
  An OID shown published is fetched again, every later fetch from that home naming the answer's
  revision as its least. One shown unpublished or spent is staged as a fact at one fact charge.
  At the serialization point a send to such an object, or a test of its flag, records
  `Rejected(NotYetPublished)` or `Rejected(ObjectGone)`, naming the OID, its home and the
  observation's revision (`TesseraUnpublishedRead`). A turn that does not send to the object
  commits. No flag test is answered `false`. An OID of the turn's own home that its table does not
  hold is decided from the home's own state; an argument naming it is now a stand-in, where it was
  a reference value whose flag test answered `true`. The simulated
  world carries the request to the home's leader, holds it while the group has none, and closes
  its channel when that leader's voter crashes or the delivery is lost (`observationLog`).
  `TesseraAwaitingTest` and a case of `TesseraSeveralGroupsTest` run it.
- **A fetch that a lagging supplier declines goes to another supplier** (slice 5e2b; §1.2 rule 5,
  'After an answer shows an OID published'; §7.2 L2281–L2285): once an answer showed an OID
  published, every fetch from its home names the answer's revision as its least, and a supplier
  whose applied state lags it declines. The staging counts these declines for each OID
  (`TesseraStaging declined:kind:`, `supplierTurnOf:`) and makes the fetch again of the next
  supplier of the home: the simulated world takes the voters of the home's group on the machines
  after the stager's own, in turn and from the first again past the last
  (`TesseraWorld fetch:home:token:supplier:replica:incarnation:`). The attempt does not await the
  home again for that OID. TM1's local port and a node's port answer `#unsupported`, as for every
  fetch. `testAFetchALaggingSupplierDeclinesGoesToAnotherSupplier` of `TesseraSeveralGroupsTest`
  runs L2284: the voter on the stager's machine is cut off while the catalogue commits, finds
  nothing published, then declines the fetch made again, and the next supplier answers; the key
  commits, one observation asked. `testAGroupThatDoesNotAnswerLeavesTheStagingUnstaged` now has
  the retry after the group's restart await the first home and commit, where it ended
  `UnstagedDependency` (L2284: none while the home's leader answers). `TesseraAwaitingTest` adds
  two runs to one prefix, one with an evaluation that takes `X` and is not admitted (L2281), a
  request delivered with the evaluation that gives the OID out (L2282), the OID given out after
  the rejection, which a fresh attempt of the first key still answers (L2283), and a binding of
  one unpublished OID under a bound of one fact charge (L2285). Not yet: L2281's repeat at the
  own home and its logs given to the checker; L2284's repeat with the answer just before the
  deadline, and an attempt that gives up its place at the deadline and awaits publication at its
  position (slice 5e3).
- **The checker judges rejections that name another home** (slice tessera-checker-5e2, written
  apart from the implementation, T27; §1.2 rule 5; §2.3 'What it records'): a completion at home
  A recorded `NotYetPublished` or `ObjectGone` whose detail names another home B and a position is
  decided from B's log. The detail names the receiver, of B by its upper 64 bits and declared by
  the binding; B's entry at the position is an observation of publication, committed before A's
  entry and after a delivery that could run the key (check `observed`); nothing is published under
  the OID there through it, and the reason is `ObjectGone` exactly where the OID is spent (check
  `spent`); an OID found spent is never published at B later (check `never-published`). Thirteen
  fixtures. The format models a send to another home's object as a request whose receiver is of
  that home, so the simulated world's cases, which send to an argument, are not yet given to it.

### Awaiting past the deadline (slices 5e3a, 5e3b, 5e3c)

- **An attempt that awaits publication gives up its place at its deadline** (slice 5e3a; §1.2
  rule 5, 'Not a fetch, and not bounded by the deadline'; rule 8; §7.2 L2269, L2284, L2318): at
  the staging deadline an attempt is no longer refused `UnstagedDependency` where nothing is left
  to fetch and an OID still awaits an observation, or where every fetch still out was made after
  the last answer that served it. It gives up its place and what it staged, keeps its position,
  its answers and the revisions they named (`TesseraStaging parkAt:`, `mayAwaitPastDeadline`; the
  class's version 5 adds `declared`, `parked`, `answeredMark`), and its hold is recorded
  `#awaitingPublication`, or `#answerKept`. Once nothing is awaited it waits for a place again,
  and the place it takes stages it again under a new deadline, from what it declared, the answers
  standing as facts. The simulated world's fault `{ #slowAcks. node. ticks }` slows every
  acknowledgment a voter sends, so that a group's entries are slower than the deadline while its
  suppliers answer at once (`TesseraWorld` version 8). `TesseraSeveralGroupsTest`: a key behind
  one that awaits slow entries commits meanwhile, and the first is recorded once the answer comes
  (L2318); back from awaiting, the earliest attempt takes the first place that frees, within one
  deadline, the run reporting the wait (L2269); an answer just before the deadline is kept and the
  attempt is staged again and commits (L2284's repeat).
- **A full queue gives way** (slice 5e3b; §6.2, 'A full queue'; §7.2 L2297–L2298): a delivery
  that finds the attempt queue full ends, unevaluated, the attempt with the latest position that
  awaits publication holding no place (`TesseraAttemptQueue latestAwaiting`,
  `TesseraHome giveWay`), its group answered `NotAdmitted(QueueFull)`, and takes its position.
  It is refused `QueueFull` itself only where no attempt so waits.
- **A session closed during the wait** (slice 5e3c; §6.2, 'When a session closes'; §7.2
  L2300–L2301): once the leader has committed a `SessionClose`, every queued attempt of a key
  under the session ends unevaluated, giving up its place and what it staged
  (`TesseraStaging closedAt:`), and its group becomes the key's group of lookups, answered
  `ClosedSession` by that group's observation (`TesseraHome endAttemptsUnder:`,
  `TesseraAttemptQueue convertToLookup:`); a retry after the closure joins no attempt. Not yet:
  the same with lookups at the identity authority (5e4).

### Lookups at the identity authority (slice 5e4a)

- **An OID that no home holds is looked up at the authority** (§1.2 rule 5, 'An OID that no home
  holds'; §7.2 L2287, L2292, L2293, L2295, L2299, L2302): an OID's key names its only possible home
  (ADR-T01 B.4), so the leader's cache of range reservation records is its port's directory, and
  an OID whose key names neither a home the directory places nor its own home is looked up as soon
  as the attempt knows of it — when its staging begins, and when a bundle names such a member —,
  never behind a fetch (`TesseraHome noteLookupsFor:`, `TesseraStaging takeLookupsWhere:`).
  Lookups are sent as requests for observations are: one outstanding at a time, naming whole
  attempts in the order of their positions (`requestLookups`, `oidsAwaitedBy:`), each awaited
  outside the deadline and at the attempt's position. An answer is accepted only from a machine in
  the role of identity authority, under the floor (`isLookupAnswer:`); anything else is refused and
  asked again. One that names a home puts the OID back to be fetched from it; one that finds no
  reserved range is staged as the fact `{ #answered. #noRange. home. nil }`, on which a send to the
  object, or a test of its flag, is `Rejected(NotYetPublished)` naming the OID, the turn's own home
  and the revision at which the turn is recorded (`stagedRead:in:`); a turn that declares the OID
  and does not send to it is evaluated as any other. A staging awaiting a lookup parks at its
  deadline as one awaiting an observation does, gives way in a full queue, and ends when its
  session closes. New: `TesseraLookupAnswer`; `TesseraStaging` version 6 adds `lookups` and
  `lookedUp`; the ports' `lookUp:token:` (`#unsupported` in a one-replica log and a node's
  process); the simulated world carries lookups with the authority's traffic
  (`TesseraWorldLeases` version 2, `lookUp:token:replica:incarnation:`), and its faults
  `{ #withholdLookups. aBoolean }` and `{ #lookupAnsweredBy. node }` make the authority
  unreachable, or have another machine answer. `TesseraLookupTest`: the rejection and its retry,
  the flag test, the key that does not send (L2287); the wait while the authority cannot be
  reached (L2287); a range reserved afterwards leaves the first key decided, and a new key follows
  §1.1.4 (L2287); a lookup answered late is kept and staged again with no second lookup (L2292);
  the lookup is sent when staging begins, not behind a held-back fetch (L2293); only the authority
  answers (L2295); the repeats of L2298 and L2301 with lookups. Not yet (5e4b): the floor during a
  wait (L2294), the report of the records of answers (L2296), and L2291, which the key's naming
  of its home turns into the own home's case.

### A rise of the floor and the records of answers (slice 5e4b)

- **A rise of the floor drops what it refuses** (§1.2 rule 5, 'Verification records', 'Records
  of answers', 'When the floor refuses one'; §6.5.3; §7.2 L2291, L2294, L2296, L2324): every
  answer of an observation or a lookup is kept with the record of what answered — the credential
  identity and epoch of the home's leader's machine or of the authority's, and the lineage,
  timeline and revision an observation gave; a lookup gives none in Phase 0
  (`TesseraStaging answerRecords`, `TesseraHome recordOfAnswer:lineage:timeline:position:`) —,
  and the leader's records of its answers report them (`TesseraHome answerRecords`, L2296). A
  floor that supersedes the leader's (`TesseraHome raiseFloor:`, `TesseraFloor refusesRecord:`)
  ends an attempt not yet evaluated that staged a member or a fact under a supplier's credential
  it refuses, `NotAdmitted(UnstagedDependency)`, though it had completed, and its retry stages
  again (L2324, as a rise of the floor); otherwise it drops every kept answer whose credential it
  refuses and asks for it again, the attempt keeping its position and its other answers, giving
  up a place it held at once (its hold recorded `#answerDropped`), and neither ending nor
  evaluated on the dropped answer (L2294, in a place and parked). Lookups are counted apart from
  requests for observations (`TesseraHome lookupReport`). L2291 ("the home's own state first")
  runs as the own home's case: an OID of the home's key is never looked up, and the home's state
  at the slot decides it, before and after the turn that publishes it. New: `TesseraStaging`
  version 7 (`answerRecords`), `TesseraObservationRequester` version 2, `TesseraWorldLeases`
  version 3; the simulated world's faults `{ #renew. node }` (a machine's credential, or the
  authority's for its lookups, of the next epoch) and `{ #raiseFloor. identities }` (the
  issuer's next floor, handed to every replica). Not yet: the floors of the lease holders and of
  replicas that boot later, the authority's other statements under a renewed credential (TM7),
  and the cache's entries under a raised floor (5f).
- **The ground of two groups is a case of its own** (`TesseraSeveralGroupsCase`, abstract, as
  `TesseraStagingCase` is): `TesseraSeveralGroupsTest` and `TesseraLookupTest` both build on it, so
  that `manytalk test`, which takes every `test*` selector of a class's chain, no longer runs
  `TesseraSeveralGroupsTest`'s eleven cases again under `TesseraLookupTest`.

### Observations under load, and ticks while an entry waits (slice 5e5a)

- **Observations under load** (§2.3, 'No queue', 'Within two entries', 'Coalesced'; §7.2 L2304,
  L2305; `TesseraObservationLoadTest`): the home B's attempt queue is kept full of its own
  callers' ready attempts, a restock delivered every four ticks, more often than B commits (the
  `QueueFull` refusals are the evidence), for longer than ten staging deadlines, while keys at A,
  and at a further home C of the second group, declare OIDs of B under which nothing is
  published. Each is decided `Rejected(NotYetPublished)` at its first attempt, each request is
  answered by an observation within two of B's state-dependent entries, the requests A sent are
  the requests B received, and B's queue is at its limit at each receipt but for the one position
  a commit may have freed. B's leader keeps with each request the ticks and the positions held at
  its receipt: `TesseraHome publicationRecords` gives `{ revision. requests answered. most slot
  entries since a receipt. most ticks since a receipt. fewest positions held at a receipt }`, the
  ticks apart from the entries (`TesseraPublicationRequests` version 2). The scales — nine
  positions, A's deadline 100 ms (`TesseraSeveralGroupsCase secondDeadlineMicros`, a second as
  before), B's ticks 128 ms, 24 keys from each of A and C in place of a thousand — are a gate
  run's (`docs/profile.md`).
- **A tick while an entry waits** (§1.2: a tick takes no part in the slot and may be proposed
  while an entry of the home is unresolved; §1.5: at least once in every tick interval while
  anything waits). L2304's run with B's commits slowed found that a home whose queue stays full
  appended no tick at all: its turn waits for its entry, the simulated world put off every event
  of a replica whose proposal waits, and a turn that ends with work left was served again before
  the wake it had put off. A wake of the ledger's schedule that falls due while the turn waits
  now reaches that turn on its proposal's reply cell — in the simulated world with the baton
  (`TesseraWorld wakeWaiting:token:`, given back by `yieldWaitingFrom:incarnation:`), in a node's
  process while the cell is empty (`TesseraNodeLoop wakeWaitingProposal:`) — through the ports'
  `propose:home:payload:whileWaiting:`, which replaces `propose:home:payload:` (the one-replica
  log's ignores the block). The home proposes the tick (`TesseraHome wakeWhileEntryWaits:`), and
  the retirements and compactions it may make due take the slot before its next group
  (`takeDueWork`; `TesseraAttemptQueue` version 2, `workDue`). Other wakes still wait for the
  turn's end.
- **Retirement and session compaction are counted entries** (§1.2's state-dependent entries,
  §2.3, 'Within two entries'): RET and SRT take the slot as TRN, OBV, NOP, SCL and OBP do, so they
  are counted as they are applied, and an observation of publication that is due takes the slot
  before each of them (`TesseraHome observeIfDue`, from `retireDue` and `compactDue`). Before, a
  request received in the turn after an observation, which served a group, could see a wake
  commit a retirement before its own observation, which then came third, and the record did not
  count the retirement. No case of its own yet: T_retire is at least 60 s in a gate run.
- **The revision an entry names counts what the leader appended ahead of it** (§2.3; decision T17:
  every applied entry advances the home's revision, ticks and inclusion records too). With ticks
  proposed while an entry waits, the run with B's commits slowed found an OBP naming a revision
  other than the one it was applied at: a tick appended before it advanced the revision first.
  The proposal of a tick or an inclusion record now answers its position `{ index. term }`, or
  nil where nothing was appended (the ports' `proposeTickFor:` and `proposeInclusion:`; in the
  simulated world `proposeTick:replica:incarnation:replyTo:` and its inclusion's form, in a node's
  process `#tick` and `#inclusion` on a reply cell), the leader's queue keeps those past the
  applied index (`TesseraAttemptQueue` version 3, `ahead`, `noteAhead:after:`,
  `aheadAfter:term:`), and `TesseraHome nextRevision` — the applied revision, one, and those of
  the leader's term still to apply — is the revision of an OBP, of a strict query's and a status
  lookup's OBV, and of a turn's `Rejected(NotYetPublished)` for an OID that no home holds.
- **What the simulated world puts off for a waiting replica waits apart** (`TesseraWorld` version 3,
  `deferred`): an event for a replica whose turn waits for its proposal — a notice to apply, a
  wake other than the ledger's, an opening, an armed crash point, a test's probe or checkpoint —
  was scheduled again a tick later, and again, so that every tick a slow commit waited cost the
  run an event for each one put off: the slowed L2304 case took 15,164 events and ran past
  the reference executor's step budget. Such events are now kept in the order they came
  (`putOff:for:`) and scheduled a tick after the proposal is answered or the voter crashes
  (`releasePutOff:`), the tick at which trying again first found the proposal gone: the same
  case takes 5,299 events, with the same observations, ticks, commits and refusals.

### More than one request, and its rounds (slice 5e5b)

- **More than one request holds** (§2.3, 'What a request names', 'The first request, and the next
  at once', 'Rounds are bounded', 'Who waits'; §1.2 rule 8; §7.2 L2307–L2310;
  `TesseraObservationRoundsTest`): at A, 23 attempts each declare an OID of B under which nothing
  is published and a 24th declares `k` of them, so that A's queue, scaled to 24 positions with `k`
  of 6, holds its positions. In every run each key is decided `Rejected(NotYetPublished)`, places
  are given in the order of positions, and every request names whole attempts in that order, as
  many as fit, none whose staging had not begun when it was sent. With B answering at once: 14
  requests, none naming more than three attempts against four places, no attempt awaiting
  publication, and each key's wait for a place within rule 8's bound (the longest 323 ms). With
  B's followers acknowledging 300 ms late and B's observations held back until more than `k`
  attempts await it: every first pass gives up its place at its deadline, at most four in a
  deadline; six requests of 1, 6, 6, 6, 4 and 6 OIDs, each sent at the answer to the one before
  wherever something was still awaited; the large binding named whole in one; each attempt named
  in round 1 to 4, within one more than the waits ahead of it. With 24 new attempts taking the
  positions freed as keys are decided, one a reply and none into a full queue, every key is still
  decided, no request that names a newcomer leaves out an earlier attempt, and the earlier
  attempts' rounds are those of the run without newcomers.
- **`k` is 478, and a configuration value** (§2.3, 'What a request names'; `docs/profile.md`
  difference 24): `TesseraProfile observationOids` was 254, the binding bound less 64 bytes at 32
  bytes a qualified reference, but a binding at the binding bound declares 370 OIDs at 22 bytes
  each, so its OIDs did not fit in one request, as §2.3 says they always do
  (`TesseraRequestsTest testTheOidsOfTheLargestBindingFitInOneRequestForObservations`). A request
  names bare OIDs of one home in one timeline, 17 bytes each in `TCE-1`, so `k` is now 478. The
  home reads it from its configuration (`TesseraHomeConfiguration` version 2, `observationOids`,
  `withObservationOids:`), which a gate run may scale and reports.
- **The records of requests and holds**: `TesseraHome requesterRecords` gives
  `{ token. home. OIDs named. named. left. sent. answered. awaiting }` in place of
  `{ token. home. OIDs. attempts }` — the attempts named, by their keys' digests, each with the
  OIDs it awaits, those of them named and the token of its first pass; those left; the leader's
  timer when the request was sent and answered; and the OIDs still awaited once the answer served
  the stagings (`oidsAwaitedBy:` answers what a request names and leaves;
  `TesseraObservationRequester send:to:token:named:left:at:` and `end:at:awaiting:` replace
  `send:to:token:attempts:` and `end:`). `placeHolds` names each hold's attempt by the same digest
  (`TesseraAttemptQueue noteHold:of:`, `groupOfPass:`) and keeps the last 256 holds, not 64.
- **A simulated world holds back a home's observations** (`TesseraWorld` version 4,
  `heldObservations`): from `{ #holdObservations. home }` until `{ #releaseObservations. home }`,
  a request for observations of the home waits as one waits for a leader, noted `#held`, and the
  release sends them in the order they were made.
- `TesseraSeveralGroupsCase` scales the second home's configuration further where a case asks
  (`scaleSecond:`), and gives stand-ins of OIDs of the first home under which nothing is published
  (`unpublishedOfB:`) and the check of a key rejected on one (`assertNotYetPublished:oid:`), both
  from `TesseraObservationLoadTest`.

### The fetch window, and more than a request (slice 5e5c)

- **Up to 16 fetches of a staging at once** (§1.2 rule 6, 'Evidence awaiting verification', 'The
  bound'; `TesseraFetchWindowTest`): a staging keeps up to the profile's fetch window of 16 fetches
  on their way (`TesseraProfile fetchWindow`, which a gate run does not scale), each reply verified
  as it is received. A fetch for reading names a share of what the bound has left less the limits of
  the fetches on their way, divided among the fetches the staging may make now, so that their limits
  together never pass the bound; a fetch made alone names all that is left, as every fetch did
  before. A catalogue of 182 objects from a supplier that signs one member to a reply, each object a
  fetch of its own, is staged in 158 ms with at most 16 fetches on their way and their limits at
  most the gate's 256 KiB, though its replies one after another take 1,994 ms against a deadline of
  1 s.
- **A root too large for its share** (§1.2 rule 5, 'An object that does not fit a fetch'): its
  verified size with the fact charge establishes `LimitExceeded(stagedBytes)` only where it passes
  what the bound has left; where it passes only the fetch's limit, the root is fetched again first,
  with a limit no smaller, once the replies on their way have freed as much (`TesseraStaging
  need:bytes:kind:`, `limitFor:window:`, `exceedsBound:`); where it fitted the limit, the answer
  ends the attempt as an unstaged dependency, as before. Members that come to more than the fetch's
  limit fail the answer. At a bound of 16 KiB a blob of 6 KiB declared beside two small objects is
  fetched twice and the request commits; of two blobs of 9 KiB one is staged and the attempt is
  refused `NotAdmitted(LimitExceeded(stagedBytes))`.
- **Neither awaits B while a fetch of B is out** (§1.2 rule 5, 'When an attempt comes to wait'; §7.2
  L2311): a key declares X1 and X2 of B, under which nothing is published, with X2's fetch held
  back, and a large binding declares 40 such OIDs, more than the window holds, at a stager whose `k`
  is 40. The large binding is named whole, in a request of its own, once its last fetch is answered;
  the key is named whole once X2 is answered, 301 ms after X1; both are decided
  `Rejected(NotYetPublished)`.
- **A simulated world holds back the fetches of an object** (`TesseraWorld`, `heldFetches`):
  from `{ #holdFetchesOf. oid }` until `{ #releaseFetchesOf. oid }`, a stager's fetch of that root
  is noted as sent and waits before it travels, and the release sends them in the order they were
  made.
- `TesseraHome stage:fetch:limit:in:` replaces `stage:fetch:in:` and `TesseraStaging
  sent:token:limit:` replaces `sent:token:`; `TesseraShopFixture publishBlob:` publishes one large
  object; `unpublishedOfB:` and `assertNotYetPublished:oid:` move up to `TesseraGroupCase`.
- **More than a request holds** (§7.2 L2317; §2.3, 'What a request names', 'The first request, and
  the next at once', 'Rounds are bounded'; `TesseraMoreThanARequestTest`): at the gate staging
  scale, with A's `k` scaled from the profile's 478 to 40 and the profile's staging deadline of
  10 s, B publishes 60 small deeply immutable objects behind a root while its replica on the
  stager's machine is cut off, a third home C publishes an object holding references to all 60, and
  a key at A declares only C's object. Every first fetch of the 60 finds nothing published, so the
  key awaits all 60 at once. Requests to B name 40 and then 21 OIDs, the key's rest with an attempt
  behind it that awaits one OID; with an attempt ahead whose binding declares 30 OIDs, they name 1,
  40, 40 and 10, the attempt ahead whole and the key's 10 filling what was left. The key is named in
  full within `j + ⌈60/k⌉` requests (2 of 2, and 3 of 3), each request naming it but the last full;
  it stages the 60 in about 0.4 s from a supplier that applied the answers — each fetched first and
  again from the lagging replica, which declines the second, then from another — and commits. At
  the profile's `k` the same runs (600 objects, some 1,800 fetches and 8,500 events of the world
  each) gave the same proportions — requests of 478 and 123, and of 1, 478, 478 and 4 — and passed
  in the live image, but not within the reference executor's step budget.
- **A wait once begun goes on** (§2.3, 'The first request, and the next at once': 'an OID of a named
  attempt that the request did not name'; §1.2 rule 5): `TesseraStaging` keeps the OIDs whose wait
  has begun (`waiting`), and an attempt still awaits them while it fetches again from the home what
  an answer showed published, so that the next request names them at once. Before, an attempt with
  such fetches to make awaited nothing from the home, and the rest of a wait of more than `k` OIDs
  was named only after those fetches were answered, a request later than §2.3's bound allows. An
  OID found unpublished by a later fetch, or awaited again when the floor drops its answer, begins
  a further wait once nothing is left to fetch from its home.
- **A staging's turn after a reply costs as many steps as its homes, not its OIDs** (TM5's slice
  5e5c): with hundreds of OIDs in one staging, the questions the home asks after every reply had
  each scanned all of them, and the key of L2317 at the profile's `k` staged for minutes in the live
  image. `TesseraStaging` version 4 keeps the homes of its unpublished OIDs (`unpublishedHomes`)
  and the homes whose waits have begun (`begun`), so that `awaitedHomes` no longer collects the
  awaited OIDs of every home, nor `beginWaitsFrom:` looks for work of a home again until an OID of
  it is found unpublished anew; `takeLookupsWhere:` looks only at the items of work added since it
  last looked (`unchecked`); `limitFor:window:` counts the work for reading no further than the
  room in the window (`readsInWorkUpTo:`); and `TesseraOids homeOf:` reads the first eight bytes
  alone, at 209 steps in place of 560.
- `TesseraShopFixture publishLeaves:` publishes a root of many small objects, and `publishHolderOf:`
  an object that holds references to every object another home's object holds.

### Further waits, and a chain behind a lagging replica (slice 5e6)

- **Not held by another home** (§7.2 L2312; §1.2 rule 5, 'When an attempt comes to wait'; §2.3,
  'The first request, and the next at once'; `TesseraFurtherWaitTest`): a key at A declares X, an
  OID of B under which nothing is published, and an object of a third home C that holds a leaf of
  B, which B's replica on the stager's machine lags, and C's object's fetches are held back. The key
  awaits B and is named with X alone while C is held, and the answer comes before C is released;
  once C's object arrives and the leaf's fetch finds nothing published, the key begins a further
  wait, and the next request names it with the leaf alone. The leaf is fetched first and again from
  the lagging replica, which declines the second, then from another, and the key commits. The
  lagging replica stands in for L2312's collected member: deletion is disabled at the gate.
- **An attempt ahead that begins to wait later is named first** (§7.2 L2314; §2.3, 'What a request
  names', 'Rounds are bounded'): of three attempts that each await one unpublished OID of B, the
  one ahead whose fetch is answered last, after the one behind it began to wait, is named before
  it in the next request, and the one behind is named in its first round against a bound of 2.
  All three are decided `Rejected(NotYetPublished)`.
- **An answer from before the commit decides no later key** (§7.2 L2319; §1.2 rule 5, 'One request
  may serve every attempt that began staging before it was sent'): a first key is recorded
  `Rejected(NotYetPublished)` for X; B then commits a catalogue under X, and a further key whose
  fetch of X goes to the replica that lags the commit awaits B again, in a second request, and
  commits, its fetch made again declined by the lagging replica and answered by another.
- **A chain behind a lagging replica** (§7.2 L2316; §1.2 rule 5, 'After an answer shows an OID
  published', 'Not a fetch, and not bounded by the deadline';
  `TesseraChainBehindALaggingReplicaTest`): B and C publish a deeply immutable chain M_1 → C_1 → … →
  M_8 that B's lagging replica lags, and B's entries are slower than A's deadline of 1 s. A key at A
  that declares M_1 alone and sums the labels along the chain awaits B once, in one request: at its
  deadline it gives up its place, keeping no revision and the one OID it awaits, and once the answer
  shows M_1 published every one of the 16 fetches of B's 8 members names the answer's revision, is
  declined by the lagging replica and answered by another. The key commits 120.
- **A parked staging fetches an answered OID once** (§1.2 rule 5, 'After an answer shows an OID
  published'): an answer that showed an OID published to a staging that had given up its place put
  the OID back into its work, and the pass it took next started again from what its binding
  declares, so that the OID was fetched twice at once; both fetches went to the lagging supplier,
  and each decline moved the next fetch on by one supplier. `TesseraStaging published:home:revision:
  record:` now leaves a parked staging's work alone, as a lookup's answer did already.
- **The fetch log names each fetch's least revision** (`TesseraWorld fetchLog`): `{ time. #fetch.
  delivery. supplier. root. limit. leastRevision }`, and the same for a fetch lost, 0 for a fetch
  that names none. A home answers `parkedMemory`, for each attempt that gave up its place to await
  publication `{ key digest. homes with a revision. OIDs awaited. answers kept }`
  (`TesseraAttemptQueue parkedMemory`, `TesseraStaging keptWhileParked`), and the world
  `waitsForProposal:`, whether a replica's turn waits for its proposal, while which a question to it
  waits behind that turn until the world runs.
- `TesseraLaggingReplicaCase` is the ground of the cases with a lagging replica of B
  (`cutOffTheStagersSupplier`, `publishAtB:with:reading:token:`, `publishAtC:with:reading:token:`,
  `parkedMemoryAtA` and the helpers of `TesseraMoreThanARequestTest`, which stands on it);
  `TesseraShopFixture publishLink:holding:` publishes a link of a chain that alternates between two
  homes.
- L2313 is not run here: its first part needs a member collected after a supplier applied the
  answer's revision, which a lagging replica cannot stand in for, and its repeat is a rise of the
  floor, slice 5g's (ADR-T01, finding 8).

### The cache (slice 5f)

- **The leader's optional cache** (§1.2 rule 8, 'An optional cache'; decision T51;
  `TesseraStagingCache`): a home's leader may keep the members and flag facts its stagings
  verified, each with the record it was verified under, within its configuration's `cacheBytes`
  (0 for none, the default; the profile allows 12 MiB, `TesseraProfile stagingCacheBytes`), each
  counted as staging counts it, a member its size and the fact charge, a fact one charge. An entry
  serves only where rule 4 holds: its record's lineage is the home's and its timeline the
  configuration's. It keeps no answer of an observation or a lookup, no reply that found nothing
  published and no decline. The entry used least recently is evicted, and one larger than the
  cache is not kept.
- **Staging from the cache** (`TesseraHome stagedFromCache:in:`): the item of work a staging takes
  next is staged from the cache where it holds it, in place of a fetch: a cached fact for testing
  or reading, a cached member for testing as `{ #immutable. size }` at one charge, and a cached
  member for reading where its size and the charge fit what the bound has left less the fetches
  on their way, its references then wanted as a fetched member's are. Otherwise the fetch is made
  as before, so that `LimitExceeded(stagedBytes)` still rests on a live supplier's statement of a
  size and a silent supplier still gives `UnstagedDependency`. The bytes counted are the same
  either way. The cache is asked per item taken, so that a staging's turn after a reply still
  costs as many steps as its homes (L2317).
- **Early shedding spares what the cache holds** (§1.2 rule 8, 'Early shedding': 'Not from a
  cache'; `TesseraHome mayStageFromCache:home:`): an attempt waiting for a place is not shed for a
  home whose declared objects the cache holds within what the bound has left. Probes are sent as
  before.
- **Floor drops and leadership** (§1.2 rule 5, 'Verification records'; rule 8): a rise of the
  floor drops every entry whose record it refuses, and a replica forgets its cache when it stops
  leading or leads in a new term.
- **A cache changes nothing** (§7.2 L2328; `TesseraCacheTest`): a key that sums the labels along
  a chain of three shelves runs with no cache, with a cold cache, with the cache it warmed, and
  with one evicted every ten ticks while it stages: each commits with the same result, the same
  three members and the same count toward the bound, and the warm run fetches nothing for reading.
  A closure that does not fit is refused `LimitExceeded(stagedBytes)` cold and warm, and ends
  `UnstagedDependency` with the supplier silent and the cache warm (L2226, L2227). With a home
  silent, the four keys waiting for a place are shed while a key whose declaration the cache holds
  takes a place, is staged from it and commits (L2273). A slow chain's retry stages its first two
  members from the cache, fetches the third and commits; the run reports it (L2252). A rise of the
  floor drops what the cache keeps, and the next key fetches again under the renewed credential.
  `TesseraStagingCacheTest` covers the cache alone.
- **The count toward the bound** is in each hold's record: `TesseraStaging holdReleasedAt:`
  answers `{ pass. queued. taken. ended. released. outcome. members. bytes }` and a home's
  `placeHolds` `{ … outcome. members. key. bytes }`. A home answers `cacheReport`, `{ entries.
  bytes. hits. kept. evicted. dropped }`, and evicts every entry on `evictCache`.
- L2290's cache of ranges is not built: each attempt looks up afresh an OID that no home holds
  (5e4a), so that no answer kept from before a reservation can decide a key, as
  `TesseraLookupTest`'s new key after the reservation shows.

### A rise of the floor (slice 5g)

- **An answer the floor drops is asked for again by name** (§7.2 L2313, its repeat; §1.2 rule 5,
  'When the floor refuses one'; `TesseraFurtherWaitTest`): a key awaits B for an OID X that a
  lagging replica found unpublished; the answer shows X published, and before the fetch that
  follows is answered, the floor rises past the credential the answer came under. The answer is
  dropped, the attempt gives up its place (`#answerDropped`), the next request names X again
  although the first named it, and the key commits on the new answer. L2313's first part needs a
  member collected after the answer and is not run: deletion is disabled at the gate (ADR-T01,
  finding 8).
- With it the rise of the floor is complete for 0b's staging: what was staged under a refused
  credential ends the attempt before its evaluation and its retry stages again (5e4b, L2324 to
  L2327), a kept answer of an observation or a lookup is dropped and asked for again, in a place
  or parked (5e4b, L2294), and the cache drops its refused entries (5f). §7.8's case of a rise
  (L2827) is the staging model's.

### Strict queries with declared dependencies (slice 5h1)

- **A strict query declares its cross-home dependencies as a request does, and they are staged
  in the same way** (§2.3, 'Queries that read across homes'; §1.1.4; §7.2 L2329–L2333;
  `TesseraDeclaredQueryTest`). A home accepts QUERY's `declared` with BIND's checks, gives the
  query key's attempt a staging at its position, and evaluates the query on what was staged, in a
  turn of its own: a declared read reads the staged copy, a flag test is answered from the fact.
  The query fails, once a `NoOp` has committed in the observation's place, with
  `UndeclaredRead`, `CrossHomeQuery` (R7's reason 3, as a turn's `CrossHomeTransaction`),
  `NotYetPublished` or `ObjectGone` where a turn would be recorded so, and stops with
  `MutationRequiresRequest` where it would store, into a staged copy too. Where its dependencies
  cannot be staged or do not fit it is answered `Unavailable(UnstagedDependency)` or
  `Unavailable(LimitExceeded(stagedBytes))` at once and logs nothing; one that gives way on a full
  queue is answered `Unavailable(QueueFull)`. A query served at once outside the queue (one home in
  one image) stages nothing, so one that declares another home's object is answered
  `Unavailable(UnstagedDependency)`; a stale read that declares dependencies is malformed (§2.3,
  'Only its home'). Which joined deliveries one evaluation serves is slice 5h2.

### Which joined deliveries an evaluation of a query serves (slice 5h2)

- **An evaluation of a query key serves a member only where every fact it relied on that could
  have changed was requested after the member arrived** (§6.2, 'What an evaluation of a query
  serves', 'What remains of a group'; §7.2 L2346–L2358; `TesseraJoinedQueryTest`). Each member of
  a query key's group keeps a token of its arrival, and each staged fact that nothing is yet
  published under an OID — an observation's `#unpublished`, a lookup's `#noRange` — the token of
  the request that obtained it. The attempt relies on such a fact where its evaluation used it
  (the object a `NotYetPublished` failure names; every one where `MutationRequiresRequest`
  stopped it) and where the OID is declared for reading, since the fact decided whether the
  binding fits; a fact about an object declared for testing alone does not count for admission.
  The members the evaluation cannot serve stay: the earliest becomes the key's next attempt, on
  the query kept, at a position of its own, staged afresh, and the others join it. An attempt that
  ends unevaluated (`Unavailable`) still answers every member alike. So a query that joins after
  the object it tests was published returns `true` from the next attempt where the first failed
  `NotYetPublished`, and one that joins after the object grew past the bound is answered
  `Unavailable(LimitExceeded(stagedBytes))`, although the first attempt's evaluation never
  consulted it. A mutating member is answered from the completion, as before.

### The remaining query and staging cases of §7.2 (slice 5h3)

- **§7.2's last query and staging cases run, on what 5b to 5h2 built** (L2334–L2340, L2361).
  A deposed leader, cut off while a new leader commits, answers `Unavailable` once its `NoOp`
  cannot commit, where its own state would give `NotYetPublished` (a query to an object the new
  leader published), `UndeclaredRead` or `MutationRequiresRequest` (through a field the new leader
  changed), and logs nothing for them (`TesseraDeposedLeaderQueryTest`). A leader replaced while
  an attempt stages leaves its retry to the next leader, which stages it again and commits; a
  status lookup of a key whose attempt stages is answered `Unrecorded` by an observation of its
  own while the attempt still stages (`TesseraStagingLeaderTest`). A supplier whose answers
  state another recovery lineage or timeline, signed as its machine signs every answer, is
  refused: the attempt ends `NotAdmitted(UnstagedDependency)` (`TesseraMisstatedSupplierTest`,
  on `TesseraMisstatingWorld`). L2340's position beyond a checkout cut does not arise in Phase 0,
  which has no checkouts.

### Several homes of one group on a node (slice 5i1)

- **A node process runs a replica of each of its group's homes** (T52; the first part of the run
  across processes). The identity authority's process makes the deployment's homes at its first
  start (`runAuthority:…homes:`, `TesseraAuthority ensureGenesisHomes:`), and its facts name the
  further homes and their first reservations in a twelfth field (`deploymentFactsOf:`), which a
  one-home deployment and its cached facts do without. A node builds each home's configuration
  from the facts (`TesseraNodeMain runNode:…homes:scaled:`), its replicas reaching the one loop
  through addresses that name their homes (`TesseraNodeAddress forHome:`). The loop keeps a
  waiting proposal per home (§1.2, one unresolved entry per home), so that a proposal of one home
  no longer answers another's `#lost`; it tells every replica what commits and that it leads,
  wakes the replica a wake names, and hands a further range to the home the authority's answer
  now names. One server per node answers callers for each home: a delivery may name its home as
  a fourth element (`TesseraWire delivery:toHome:`, `TesseraNodeClient home:`), and one that
  names none goes to the first home, so TM3's and TM4's callers are unchanged.
  `TesseraSeveralHomesNodeLoopTest` runs three loops of two homes in one image.

### Staging across the homes of a node (slice 5i2)

- **A node stages declared dependencies across the homes of its group** (T52). A node's replicas
  take their turns as a simulated group's do (`TesseraHome worldServe:`, `worldFetched:token:`,
  `worldObserved:token:`, `worldLookedUp:token:`, `worldWake:`), the node's port answering the
  world's baton with a request for the replica's next turn (`TesseraNodeLogPort yieldServing:`).
  A stager's fetch and its request for an observation of publication go through the loop to the
  node's own replica of the other home (`TesseraNodeLoop fetch:`, `observe:`), which is a replica
  of the group; its port signs the answer with the node's machine credential, built from the
  deployment's facts (`TesseraNodeMain machineCredentialFrom:node:`), and sends it to the
  stager. A lookup goes to the identity authority's process in a new frame of the authority's
  wire (`TesseraAuthorityWire lookUpRequest:`, answered by `TesseraAuthorityLoop` under the
  authority's credential), kept by the loop and sent again on each new connection until it is
  answered. The node's server hands a request, a status lookup and a query without references
  to the home's queue with a reply cell (`TesseraNodeServer strict:operation:at:`), so that an
  answer that comes after a staging, in a later turn, reaches the caller; a home on a local log is
  served at once as before. `TesseraSeveralHomesNodeLoopTest` stages a read of a published
  catalogue and an observation of an unpublished OID across homes, and
  `TesseraLeasedSeveralHomesNodeLoopTest` runs them again under leases with a lookup at the
  authority's process.

### TM5's close-out (slice 5z)

- **Phase 0b's staging half is claimed** in a conformance report,
  [docs/conformance-0b.md](docs/conformance-0b.md), under the port's profile **MT-P0-1 version 2**
  ([docs/profile.md](docs/profile.md)). Version 2 enables Phase 0b's staging values at Appendix
  A's values, changes no value of version 1, and adds differences 25 to 27: the trust layer's half
  of 0b not built (TM7), every home of a deployment in one group across processes (T52), and a
  lookup across processes on the node's connection to the authority.
- The oracle written apart accepts every history of Phase 0a's 77 simulated cases and 10 of
  TM5's 74; the other 64 use the staging cases' operations, which no operation specification of
  the format defines yet, or are worlds of two groups, which the format's version 3 cannot hold.
  No finding in them points at the implementation; the report says so, and the ROADMAP names the
  checker's next work.

### Staging across processes (slice 5i3)

- **Staging across the homes of a group, across processes** (T52; `staging_across_homes` in
  `crates/manytalk/tests/tessera_nodes.rs`). The identity authority's process makes a deployment
  of two homes in one group, and three node processes run a replica of each. A caller in a fifth
  process (`TesseraNodeCaller stagingCaseWithPorts:authorityPort:deployment:homes:`) publishes an
  item deeply immutable at the first home, then sends the second home three requests that each
  declare for reading an object of another home: the item, staged from the leader's own replica
  of the first home; an OID of the first home under which nothing is published, observed there;
  an OID of a home the authority never issued, looked up at the authority's process. None sends to
  what it declares, so each commits (§1.1.1). A fourth request's reply is lost and the harness
  kills the leader at once; the retry commits once. The checker accepts the run's history, which
  the caller writes in the format's version 3.
- `TesseraNodeCaller` names the home of each delivery (`atHome:`, its facts kept by home) and of
  each invocation it records, declares reads (`submit:with:reading:token:as:within:` and the lost
  reply's form; `TesseraNodeClient attemptFor:send:with:reading:caller:statement:token:attempt:`),
  reads with arguments (`query:with:within:`) and writes version 3
  (`writeHistory:configurations:entries:`). The harness starts nodes of several homes
  (`Start`'s `homes`) and an authority of several (`start_authority_of`).

### §7.8's staging model

- **The executable model of §7.8's staging progress** (L2821–L2842; decision T27;
  `crates/mt-conformance/tests/tessera_staging_model.rs`, on `stateright`), written from the
  specification alone beside the 0a model: a staging home with its attempt queue, places and slot,
  two supplier homes with a lagging follower, observations of publication and lookups, and the
  deadline, rises of the floor, probes, a cache, a session's closure, a change of leader and
  retries as events. Seventeen properties hold in every reachable state and progress holds per
  key; 36 staging faults of §7.8's list and two failing dependencies each yield a counterexample.
  Nineteen tests run in about 15 s (`cargo test -p mt-conformance --test tessera_staging_model`);
  [docs/checker.md](docs/checker.md) describes it. Queries with declared dependencies come with
  slice 5h. Five questions on the text for the administrator are ADR-T01's findings 11 to 15.
- **The executable model of §7.8's queries with declared dependencies** (L2839, L2840; T27;
  `crates/mt-conformance/tests/tessera_query_model.rs`), the cases the staging model left to
  slice 5h, written from the specification alone: one staging home serving one query key, two or
  three deliveries arriving at any point, a query that declares an object of another home or of
  its own for reading or for testing alone beside a supplier held back, observations of
  publication, the evaluation and the entry it proposes (a result's observation, a failure's
  `NoOp`), the next attempt staged afresh, a publication, the caller's learning of it and a
  deposed leader. Eleven properties hold in every reachable state and progress holds under weak
  fairness; a sweep checks all 208 configurations (823,846 states), and the faults of L2913's
  query half, L2914, L2915, §7.2 L2338, L2872, L2897, L2898 and L2926, two seeded defects of
  L2840 and a failing dependency each yield a counterexample. Ten tests run in about 15 s. Four
  questions on the text are ADR-T01's findings 16 to 19.

### Under the hood

- **One process per data directory** (ADR-T01 F row H5; slice tessera-hood-datalock; the
  administrator's decision T48, proposed in TM3): `manytalk run --data-dir <dir>` takes the
  directory's exclusive lock before the image is built or loaded and holds it for the process's
  life, and a second `run` over the same directory, by whatever path, exits 1 with
  `--data-dir <dir>: in use by another process`. Two processes over one voter's state could vote
  twice in a term (§2.1). The lock is std's `File::try_lock` on `.manytalk+lock` in the
  directory — `flock` on Linux and macOS, `LockFileEx` on Windows —, a name outside the image's
  data paths, so `SystemData list:` leaves it out and the image can never delete it; the
  operating system releases it however the process ends, so a killed node restarts with nothing
  to clean up. No `unsafe` and no dependency. Tested on macOS, Linux and Windows. The second TM3
  proposal, opening the directory's files without following a link, goes to TM7.

## TM4 — Phase 0a complete (2026-12-04)

Phase 0a, claimed under the port's profile MT-P0-1 with the two differences it states (T38),
in the conformance report [docs/conformance-0a.md](docs/conformance-0a.md).

- **Modelling an application** ([docs/modelling.md](docs/modelling.md), and the plugin's skill
  `modelling` with the page as its reference): what a home may hold — residents, exactly the
  kernel's five collections, values — and why every class it keeps subclasses `TesseraObject`;
  stand-ins at the edge of a home; which values cross, and tuples where no form exists yet;
  deep immutability; the hashed order of a `Set` or `Dictionary`, which differs per replica and
  leader; what a turn is charged toward the transition bound, a store into a collection charging
  the whole collection; and how to keep turns small. The skill's two examples are checked in the
  project's image. The guide's model says that a home keeps nothing else.
- **The ledger of elapsed time** (TM4's slice 4a; §1.5): a home's log gains ticks
  (`TCK`, entry type `tick`), each carrying the highest position its leader knew committed and
  then its timer's reading. Every replica credits the readings of one term, divided by the
  timer's rate bound (1.01) and rounded down, to the home's credited time; the first tick of a
  term adds nothing. A leader where something waits on elapsed time has its voter commit ticks
  at offsets that double from the moment waiting begins, up to the tick interval (60 seconds,
  scaled by gate runs). On a simulated group each voter has a timer whose rate a test sets, and
  `TesseraLedgerTest` covers the offsets, equal credit on every replica, a new term, a deposed
  leader's ticks and a slow timer. On a node process the loop's voter takes the loop's monotonic
  clock, and the loop wakes the home when a wake is due; three real loops in one image show the
  same. Nothing waits yet: retirement (4c) is the first to.
- **Full checkpoints** (TM4's slice 4b, first part; §5.1, §1.5): a leader's `CPT` has every
  replica capture the home's state as of the entry before it (`CKC`, the port's own record, in
  canonical order) and its voter's store keep it, verified (memory, and `raft/checkpoint` in a
  node's files); voters report their verified copies in their answers to appends; once two
  voters hold one, the leader commits the inclusion record `INC`, which carries a tick. A replica
  that has applied nothing starts from its voter's copy and applies only the entries after it.
  `TesseraCheckpointTest` covers qualification, storage withheld on two of three voters
  (§7.3), and a restart from a copy; `TesseraHomeTest` the content's round trip.
- **Prefix drops and snapshot transfer** (TM4's slice 4b, second part; §2.4, §5.1): once a
  checkpoint qualifies, each voter whose store holds its verified copy drops its log's prefix
  through the cut, and no further; the stores keep a base and its term (a node's files in
  `raft/base`, written before any segment goes), and an entry below the base is gone
  (`TesseraLogCompacted`). A follower that lacks entries no log holds gets the leader's
  checkpoint (Raft's InstallSnapshot, wire code 5), checked against its C, and its replica
  starts again from it. A compacted voter whose copy fails its checksum stops until rebuilt. The
  file store's checkpoint file is now a whole record, its checksum covering the home and the cut.
  `TesseraCheckpointTest` covers compaction, a follower that catches up by snapshot, each voter
  removed in turn (§7.3 L2499), a damaged copy after compaction, and storage withheld then given
  back (L2559, L2562); the Raft, file store and wire tests cover the parts.
- **Retirement** (TM4's slice 4c; §1.5, §1.4 rule 2): a completion's record is retired once a
  qualifying checkpoint includes it and `T_retire` has been credited on the ledger since that
  inclusion's anchor: the leader commits the retirement transition `RET`, and the key keeps only
  its disposition. Every delivery of a retired key, whatever its binding, is answered
  `RetiredRequest` with `WasCommitted` or `WasRejected` (`#retiredRequest`; the façade signals
  `TesseraRequestRetired`), carried by a status observation's answers 8 and 9 of the port's own
  edition (T40, vectors OBS-MT-01 and OBS-MT-02), and never runs again. A leader cuts a
  checkpoint within half the inclusion lag bound of a completion, and the simulated world
  measures the lag. The configuration carries `T_retire` and the bound
  (`withRetirementAfter:inclusionLag:`). `TesseraRetirementTest` covers retirement and its
  answers, rejections, withheld storage, lookups across the retirement (L2156–2157, L2189), a
  change of leader and a restart from a copy.
- **Closing a session** (TM4's slice 4d, first part; §1.5, §1.4 rule 4): a request to close a
  session (`TesseraSessionClose`; `Tessera closeSession:at:` for a caller) commits `SessionClose`
  (`SCL`, the port's record 75) only on evidence: the identity authority's certification that the
  session is closed there, whoever presents it, or the request of the caller that the home's
  session record or a verified statement of issuance names; another caller is unauthorized, and
  a request with neither is `NotAdmitted(SessionUnverified)` and records nothing. A key of a
  closed session that never ran answers `ClosedSession` (`#closedSession`; the façade signals
  `TesseraSessionClosed`) to a lookup and an attempt, and never runs; completed keys keep their
  results. The authority issues sessions with `T_session` on its own clock (`sessionLifetime:`,
  `closeExpiredAt:`) and certifies each closure (`certificationOf:`); the home runs no timer of
  its own. `TesseraSessionCloseTest` covers the cases of L2412–2416, `TesseraSessionLifetimeTest`
  expiry, §7.3 step 2, a change of leader and a restart from a copy.
- **Compacting a closed session** (TM4's slice 4d, second part; §1.5, §1.4 rule 1): a closure
  is included like a completion, and once `T_retire` has been credited since its inclusion and
  every completion of the session has retired, the leader commits `SessionHorizonCompact`
  (`SRT`, the port's record 76): the session's per-key evidence and record go, a
  `SessionRetired` marker stays, and a record of its disposition — `NoAdmissions` or
  `HadAdmissions` — is kept for the disposition period from its anchor, within the disposition
  bound, oldest dropped first (`withDispositionsFor:bound:`). Every token of a retired session
  answers `SessionRetired` with its disposition, or none once the record is dropped
  (`#sessionRetired`; the façade signals `TesseraSessionRetired`). `TesseraSessionCompactionTest`
  covers §7.3 steps 1 to 5 and 12 for sessions compacted one by one, a change of leader, the
  bound and a restart from a copy.
- **The outbox quota and `maxBatch`** (TM4's slice 4e, first part; §2.4, §1.5): a transition
  with effects is admitted only while the bytes of the pending outbox items and of its own items
  stay within the home's outbox quota (32 MiB, scaled by gate runs: `withOutboxQuota:`); each
  item is charged at admission at a safe upper bound of its self-contained size, its term, index
  and revision taken at their largest. Otherwise the request is `NotAdmitted(OutboxBacklogExceeded)`
  and records nothing; mutations without effects, reads, lookups and control transitions go on.
  In Phase 0a no item leaves the outbox, so a full outbox refuses effects until 0c's dispatch.
  The configuration also carries `maxBatch` (1; another value is refused, home batches are not
  built), each copy now made by one method that carries every field. `TesseraHomeTest` covers
  the charge at its boundary, a full outbox and what goes on beside it.
- **Storage classes and the control-record bound** (TM4's slice 4e, second part; §2.4): a voter,
  as leader, appends an entry only within its storage class's own share of its store's quota:
  requests and observations up to the per-home quota (an eighth of Q, scaled with it),
  reclamation control (retirement, session control, checkpoints) 10%, readiness (allocation
  blocks, ticks) 5%; what is left holds the checkpoint copy. Past its share a write is
  `NotAdmitted(ResourceExhausted)` and a read `Unavailable(resourceExhausted)`, nothing
  recorded; a control transition waits for its next turn, and no evidence is dropped. The voter
  counts its store's entries by class, again after a compaction, a snapshot or a truncation; a
  simulated world's stores take a quota (`startWithQuota:`). Every control entry stays within
  the control record bound (64 KiB). `TesseraStorageClassTest` covers a full normal share with
  checkpoint storage withheld, a closure and a new leader's block committing from their own
  shares, admission resuming once the storage is given back, the shares and the bound.
- **The identity authority's journal and its leases** (TM4's slice 4f, first part; §1.1.1,
  §6.4.3): every act of the Phase 0 authority — a home, an incarnation, a range, a session issued
  or closed, a scaled `T_session`, a transition of lease grants — is a record of its journal,
  made durable before the act is answered, and a restarted authority is what replaying it
  rebuilds; its clock goes on from the largest reading recorded. The journal lives in a voter's
  store: in memory, or in files under the prefix `authority`, where a torn last record is cut on
  opening. The authority grants the leases of fencing mechanism 3 to its group's voters: requests
  wait in one queue, a transition grants at most three, one per voter, a crash between proposal
  and commit gives nothing, a repeated request is answered with its recorded grant until
  Δ_guard has passed, and each grant is one signed statement of type 13. The profile gains the
  lease values of Appendix A (60 minutes, a margin of 30, ε = 0.01, Δ_guard 62 minutes, three
  grants a transition). `TesseraAuthorityTest` covers the grants, the queue, the crash, the
  repeat, the statement, the refusals, a replay of every act, the clock, another deployment's
  journal and a torn file journal. Nothing asks for a lease yet: the voters do from 4f2.
- **A voter's durable state for fencing mechanism 3** (TM4's slice 4f, second part, first step;
  §6.4.3): both stores keep with every entry the term of the leader it was accepted from, and a
  record of how far the voter's log, term and vote are eligible, which a truncation lowers
  first and a rebuild drops; in a node's files, `raft/eligible`. The file store's log records
  change: a data directory written before this is refused. `TesseraFileStoreTest` and
  `TesseraSimulationTest` cover both. Nothing validates yet: the voters do in the next step.
- **Lease holders and the voter's fence check** (TM4's slice 4f, second part; §6.4.3): a
  voter's lease holder asks the authority for leases, measures each from its request's first
  sending on a timer that counts through sleep, renews at the margin and verifies every grant.
  A voter without a live lease writes nothing and reports nothing, and a leader without one
  steps down; with one, the voter validates the fence after each durable write and before each
  report, records what is eligible after the validation, and reports no more than that — an
  acknowledgment, a vote, a leader's own count toward a quorum. `TesseraLeaseHolderTest` and
  `TesseraLeasedRaftNodeTest` cover both. The simulated group and the node processes do not
  run under leases yet (4f3, 4f4).
- **Fixed: a new leader's block lies above every block in its voter's log** (§1.1.1; found by
  TESSERA's full check on 2026-12-03, in `tessera_nodes.rs`). A new leader took its allocation
  block above the blocks its replica had applied. Its log could still hold an earlier term's
  block that it did not know to be committed, which then committed together with its own: two
  blocks of one range. A new leader now first applies what its voter knows committed. It then
  takes its block above every block of the home in the voter's log, committed or not, through a
  new question of every log port, `blocksOf:after:`. `TesseraGroupAllocationTest` forces that
  order on a simulated group.
- **An identity authority that stops and starts again** (TM4's slice 4f3, first step; §7.2
  L2402, §7.6 L2726): the authority can be stopped in place and restarted on its journal, as the
  simulated group's outages of the authority will need. While it is down, every act is refused
  with `TesseraAuthorityUnavailable` and nothing is recorded; after its restart it knows every act
  it recorded, has forgotten the requests that waited and a transition that was proposed but not
  committed, and never reuses a transition's token. `leaseFacts` answers the group, the serving
  epoch, the voters, the lease and Δ_guard. `TesseraAuthorityTest` covers the refusals, the
  replay, the tokens and the actor's restart.
- **A voter's validations, told and stalled** (TM4's slice 4f3, second step; §6.4.3 L1695–L1697,
  L2710–L2712): a voter tells its lease holder of every validation and what it made eligible,
  for the simulated group's oracle; a world can stall a voter's validation, which then writes
  on but reports nothing beyond what was eligible before; a truncation lowers what is eligible.
  A lease holder replaces a request unanswered for a whole lease and says when it next needs to
  be woken. `TesseraLeasedRaftNodeTest` and `TesseraLeaseHolderTest` cover them.
- **The simulated group holds leases** (TM4's slice 4f3, third step; §6.4.3, Appendix A L3366):
  a simulated world can hold its voters' leases from an identity authority, each voter fenced by
  its own lease holder from its boot, the authority's requests, transitions and grants carried
  as events of the world, and a run's oracle checking that every validation falls under a
  committed grant and before its guard ends. `TesseraLeaseTest` runs the group with the
  profile's 60-minute leases and Raft timing × 100: every voter is leased before it writes, one
  transition grants all three at boot, and leases are renewed at the margin with no voter ever
  unleased; a simulated hour costs about 5,000 events.
- **Every simulated group case runs under leases** (TM4's slice 4f3, fourth step; L2566): the
  tests of a home on the simulated group run under fencing mechanism 3 from the first entry,
  with the authority answering at once, so that their schedules are the ones they had; all of
  them pass unchanged.
- **The run's oracle under leases** (TM4's slice 4f3, fifth step; §7.6 L2726, L2730, §7.3
  L2539): every simulated group case now ends by asserting that the oracle found no fence
  violation — no validation outside a committed grant's guard or under a lease of an earlier
  incarnation, no grant added to a transition after its proposal, no report beyond what the
  voter validated — and the run records when a majority first holds an index eligible beside
  the leader's commit. `TesseraLeaseTest` shows the oracle catching an authority that adds a
  late request to an outstanding transition, and the correct authority making it wait.
- **Outages of the identity authority** (TM4's slice 4f3, sixth step; §7.2 L2400–L2402, §7.6
  L2722–L2726, L2729): a simulated group's authority can be stopped and started again, its
  clock run fast, and one voter's grants withheld. With 60-minute leases, an outage shorter
  than the margin stops nothing; a longer one stops every voter at its lease's end and the group
  commits again soon after the authority returns; a leader replaced while it is away is followed
  by a leased voter; a group restarted while it is away writes nothing until it returns; new
  sessions and ranges are refused meanwhile; a stop in the middle of a transition gives nothing
  out of it; and a voter whose grants are withheld stops while the others go on.
- **Suspended machines, stalled validations and broken lease holders** (TM4's slice 4f3, seventh
  step; §7.6 L2723, L2728, L2730, §7.2 L2401): a simulated voter's machine can be suspended
  (its timer counting on), its validation stalled, and its lease holder made to refuse the
  authority's key; two broken holders — one keeping its lease across a restart, one measuring a
  lease from its request's last sending — are caught by the run's oracle, while the holder as it
  is passes the same schedules.
- **The identity authority as a process of its own** (TM4's slice 4f4, first steps; §6.4.1,
  §6.4.3; T41): `TesseraAuthorityMain` runs Phase 0's authority in a `manytalk run` process over
  its journal in the process's data directory, its clock the replayed reading plus the clock
  that counts through sleep; at its first start it makes the deployment's home and first
  reservations, completing a genesis a kill interrupted. `TesseraAuthorityLoop` answers the
  deployment's facts, sessions and lease requests on many connections without waiting, and
  grants each transition in the pass it proposes it (`TesseraAuthorityWire`,
  `TesseraAuthorityClient`). A node (`runNode:…authorityPort:…`) builds its home's configuration
  from the facts, keeps them in its data directory so that it starts again while the authority
  is down, holds its voter's lease from the authority (`TesseraNodeLoop lease:authorityPort:`,
  the holder reading its timer afresh), and relays its callers' sessions, refused as unavailable
  while the authority is down. In one image three leased node loops elect, commit and tick; an
  outage shorter than the margin stops no commit, and a longer one stops commits until grants
  resume (§7.2 L2398, L2402). TM3's gate runs under the authority's 20-second leases, and a
  third harness case takes the authority away across processes: for 5 s no commit stops, for
  30 s commits stop once every lease has ended and resume soon after its return, and a group
  whose nodes all start again while it is away commits once it is back. A node's elections now
  wait 2 to 4 s: under leases each durable write is followed by a synced record of eligibility,
  and a group starting again at once spent passes of more than a second catching up.
- **Further ranges of a home's reservations** (TM4's slice 4f5; §1.1.1, Appendix A, Identity
  reservations; §7.2 L2427–L2437): a leader whose unused OIDs or effect IDs fall below four
  blocks asks the identity authority for the kind's next range by its number, outside the slot,
  and commits the answer as an RSV entry; the home's blocks then come from every range it holds.
  The authority answers each number with one range, recorded, so a lost answer or a second
  leader never reserves another. On a simulated group the request travels with the leases'
  traffic, across processes on the node's connection to the authority. While the authority
  cannot be reached a home allocates from what is left, then refuses only work that allocates,
  with `AllocationExhausted`, until the authority answers again; a gate run may shrink the
  ranges (`TesseraAuthority rangeSizes:`) and reports them.
- **The profile MT-P0-1 published** (TM4's slice 4g, first part; §1.3, Appendix A.1):
  [docs/profile.md](docs/profile.md) gives every item §1.3 asks of a profile with the port's
  value, the reproducibility part — edition 16's three artifacts under Appendix A.1's hashes,
  without `TIS-1`, and the port's edition MT-1 ([docs/edition.md](docs/edition.md): the float
  type, a retired request's dispositions, a block's code identity and the port's own records) —
  and the 23 differences from TESSERA as written.
- **Retirement across node processes** (TM4's slice 4g, second part; §1.5, §1.4 rule 2): a
  node started with a gate run's scaled intervals (`TesseraNodeMain runNode:…scaled:`) cuts a
  checkpoint after a completion, its voters report their copies, the leader commits the
  inclusion record, and once T_retire is credited the key is retired: a retry is answered
  `retiredRequest` with the completion's disposition and does not run again. Three real loops in
  one image show it (`TesseraLeasedNodeLoopTest`), and so does a gate run across three node
  processes and the identity authority's (`a_key_retires_across_processes`, T_retire 60 s, the
  inclusion lag bound 12.8 s). Its caller keeps the committed log as the run goes
  (`TesseraNodeCaller collectEntriesFrom:`), merged by index, so that the history holds the
  entries the nodes' compactions drop, and writes it in the history format's version 2.
- **Fixed: a voter's copy read from a peer could not cross to the home** (found by 4g's first
  run across loops): an append's answer carries the peer's verified checkpoint, and the copy the
  wire decoded was a mutable array; the leader's list of holders, put in the home's reply cell,
  then ended every loop of the process with a `BoundaryViolation`. `TesseraPeerWire` now answers
  the copy read-only, as the voter's own is (`TesseraPeerWireTest`). Until 4g no node had cut a
  checkpoint: the profile's intervals put the first one half an hour after a completion.
- **The conformance report for Phase 0a, a draft** (TM4's slice 4g; §7):
  [docs/conformance-0a.md](docs/conformance-0a.md) states the claim, the profile and its hashes,
  the fault budget and each trusted dependency with its own, the clock-rate and fencing
  assumptions, the models and checkers, what was tested, what is disabled and the limitations.
  The inclusion lag is measured: 6.8 s on the simulated group against a scaled bound of 12.8 s,
  and with checkpoint storage withheld, inclusion within the bound of its return, which
  `TesseraRetirementTest` now asserts (§7.3, "Checkpoints withheld"); the remaining values come
  with 4g's last gate runs.
- **The history format's version 2, and the checker that judges it** (TM4's slice 4g; §7.1,
  T27): [docs/history-format.md](docs/history-format.md) gains, in its version 2, the home's
  first reservations and the scaled intervals in the header, the answers `closedSession`,
  `retiredRequest` and `sessionRetired`, and the entries `retirement` (each key by its digest
  `H(TCE(KEY))`, and by itself where the log holds its completion), `sessionControl`, `tick`,
  `checkpointControl` and `rangeReservation`; the log is whole from its first entry. The checker
  written apart reads both versions and checks, from the specification's text: a retirement
  after the completion, its verified inclusion in a qualifying manifest and `T_retire` credited
  by the ledger (§1.5's four conditions), with the completion's disposition, and a retired key
  never run again; a compaction's conditions 1, 2 and 4; ticks (committed below their index,
  one term's readings never running back, nothing credited across terms); inclusions (a cut
  before them, at least two distinct voters); the home's reservations (§1.1.1: numbered in
  order, disjoint, every block inside them); `T_retire` scaled to no less than 60 s (Appendix A)
  ([docs/checker.md](docs/checker.md)). A second pass gives it the shop's operations
  (`shop-1`, which the header now names for a home rooted in the shop, where it said `stock-1`
  for every run), a session's close and its answer `closed` (§1.4 rule 4, §1.5: the requester,
  the certification, nothing of the session run after the close) and stale reads (§2.3: the
  state at the revision answered, never below a minimum given), and the format describes every
  response kind the runs give (80 fixtures). The writer writes version 2 by default, for the
  simulated runs and the runs across processes; both gate runs across processes have their
  histories judged, and `export_histories.py --every` writes the history of each of the 77
  simulated group cases, each in a process of its own, all of which the checker accepts.
- **Fixed: a status lookup refused for storage is `OutcomeUnknown`** (found by the checker
  written apart; §1.4 rule 5, L773): past the normal share a lookup was answered
  `Unavailable(resourceExhausted)`, as a query is; a lookup belongs to an identified request,
  and the home that cannot give its authoritative status answers `OutcomeUnknown`. So does a
  mutating retry of a recorded key, which a lookup's observation answers; the storage-class test
  asserts it too. A query keeps `Unavailable(resourceExhausted)` (§2.4, L1036). The administrator
  confirmed the reading on 2026-12-04 (ADR-T01's notes of TM4).
- **Fixed: the retirement run across processes lost log entries on a loaded machine**: its caller
  fetched the committed log only at its retries, every 2 s, and the nodes once compacted the
  prefix an inclusion record covers in between, so the history held no retirement (the full
  check of 2026-12-04 04:30). The caller fetches the log every 100 ms between the retries, and
  reports a log kept short of the final read's revision as a gap.
- **Fixed: a large value's history was written in quadratic time**: the history writer, and
  `TesseraTce hexOf:`, built their text one concatenation a character, so the history of the
  largest receipt (a result at the bound) did not finish; with a `StringBuilder` it takes 12 s.
- **The turn's work bound** (Appendix A, Turn work; edition 16 §1.3, R5.5; G item 3; T47): a
  request's preconditions and operation, and a query's evaluation, run under the profile's
  1,000,000 steps; a turn that goes past them is `NotAdmitted(LimitExceeded(turnWork))` (a query
  `Unavailable`), recorded nowhere, and no handler or cleanup inside it outlives the bound. The
  home's own work for `publishDeeplyImmutable`, `deeplyImmutableCopy` and `enqueue:` is charged
  by edition 16's column — one step per object frozen or copied, an instruction's encoded bytes /
  64 — instead of its own steps, so §7.2's 2,000-object price list fits the bound. A class of a
  home may not define `identityHash`, `==`, `isRemote`, `instVarAt:`, `instVarAt:put:` or a
  class-side `basicNew`, which the home sends to a turn's objects with the bound paused; a home
  whose class does is refused when it opens.
- **Decided:** T38 (the claim's two differences), T39 (the leases' length), T40 (a retired
  request's disposition in the port's own edition), T41 (the authority as a process of its own),
  T42 (bytes eligible under a later lease), T43 and T46 (a clock that counts through sleep, H13),
  T44 (restoration after TM7), T45 (the lease cases as Phase 0a runs them), T47 (the home's work
  counted by edition 16's column, through a pause and a charge of the step limit).

### Under the hood

- **`Transaction stepLimit: aCount during: aBlock`, a step limit inside a transaction** (ADR-T01 F
  row H3; slice tessera-hood-steplimit; ADR-019 B.3, B.12, L.6, L.7 and O amended), in
  Kernel-Transactions over the primitive `transactionStepLimit`: `aBlock` runs with at most
  `aCount` further interpreter steps of the process. At the limit the whole transaction ends at
  once — no retry, no `ensure:` or `ifCurtailed:` block inside run, everything rolled back, its
  `afterCommit:` blocks dropped — and the handlers outside `atomic:` receive the reserved
  `TransactionFailure` with the reason `#stepLimit` (`isStepLimit`; a new minimal-failure reason,
  `mt_ledger::Reason::StepLimit`, code 7), the tag `#StepLimitExceeded`; handlers inside never see
  it. The scheduler's dispatch clamps the steps it gives a transaction to the steps left, so the
  abort comes exactly at the limit and a limit not reached never moves a quantum boundary. An
  inner limit only lowers an outer one; a cancellation already unwinding wins. Refused with
  `TransactionEffectError`: the message outside a transaction and inside a member of a
  transaction-compatible collection, and `parallelCollect:`, `parallelDo:`,
  `parallelReduce:initial:` and `parallelReduceFixed:initial:` inside a limit, whose members' steps
  it would not count.
- **A key, a pause and a charge on a step limit** (ADR-T01 F row H3, second part; the branch's
  decision T47; slice tessera-hood-stepcharge; ADR-019 B.3, B.12 and O amended again), in
  Kernel-Transactions: `Transaction stepLimit: aCount key: aKey during: aBlock` opens a limit that
  only the holder of `aKey`, a fresh object, can pause or charge (a key anyone can name — `nil`, a
  number, a Symbol, a String, a literal, a class — is refused with `InvalidArgument`);
  `uncounted: aBlock key: aKey` runs `aBlock` while the limits carrying the key count none of its
  steps, and they count again from where they stood when it ends — by a return, a non-local return,
  an unwinding, or a handler search that leaves the block, so no handler outside runs uncounted —;
  `chargeSteps: aCount key: aKey` counts `aCount` further steps against them and ends the
  transaction as at the limit when that reaches one. So the owner of a turn's limit counts its own
  work by a table of its own, as edition 16's R5.5 counts a primitive by its extra work. Limits
  without the key count throughout; collections stay refused under a paused limit; the dispatch's
  clamp stays one compare (each meter keeps the least limit below it). Code inside the limit cannot
  lift it without a reference to the key; reflection on its owner's activations can find one, a
  recorded limit, and inside the pause the owner runs nothing an application class can override.
- **`SystemClock class >> continuousMicros`, a clock that keeps counting while the machine
  sleeps** (ADR-T01 F row H13; the branch's decisions T43 and T46; slice tessera-hood-clock), in
  Web-Server over the primitive `clockContinuousMicros`: microseconds since the machine's boot,
  never decreasing, the same clock for every process of the machine, so that a lease holder's
  timer counts the time its machine spent suspended (TESSERA's Appendix A) and a process's
  successor compares its readings. The monotonic clock, Rust's `Instant`, stops while a Mac or a
  Linux machine sleeps and counts from the process's first reading. `mt-platform` gains the
  foreign functions, in a module of their own (ADR-007 amended): `clock_gettime` with
  `CLOCK_MONOTONIC` on macOS, with `CLOCK_BOOTTIME` on Linux, `QueryInterruptTime` on Windows
  (which moves at each clock tick, at most 15.625 ms); where there is none the primitive fails.
  `mt-net` depends on `mt-platform` on every platform.
- **Stand-ins and the JIT's compiled sends** (ADR-T01 D.2; ADR-036's notes of slice WS-J1b
  amended; the merge of main's batch AB): the stand-in's check lives in `send_prelude`, which the
  interpreter's send and the JIT's send helper both go through, so a stand-in's miss forwards on
  either path; and `Header0::SEND_PRELUDE_MASK` is the stand-in's bit `REMOTE`, so that no
  compiled inline cache a resident filled serves a stand-in of its class, nor one a stand-in
  passed through a resident (`mt-interp`'s `a_stand_in_never_takes_a_compiled_inline_cache_hit`).

## TM3 — three processes on one machine (2026-12-02)

- **Two processes exchange a request** (TM3's first slice; decisions T21, T30, T33): the package
  `Tessera-Net` frames a payload with its length and its checksum C, refused on read when damaged
  (§7.3), encodes a caller's deliveries and a home's answers, and serves a home to callers in
  other processes (`TesseraNodeServer`, `TesseraNodeClient`); `TesseraNodeExample` is §1.2's
  example as a node and its caller. `crates/manytalk/tests/tessera_nodes.rs` starts both as TM3
  starts its nodes: the request commits once, its retry is answered with the same receipt (§1.4),
  the read follows it (§2.3); the server stops on `SIGTERM`.
- **A voter's state in files** (TM3's second slice, first part): the package `Tessera-Store` and
  its `TesseraFileStore`, the memory store's protocol over a disk — `SystemData`'s data
  directory, or any object with its protocol. The log is kept as segments of checksummed records,
  each synced before it is acknowledged, and the term and vote in two copies, each replaced
  atomically. Every record is verified when read; on open, a torn tail (a short record at the end
  of the log) is cut, and any other damage stops the voter until it is rebuilt from its peers
  (§2.1, §7.3). Its tests run over a disk in memory with injected faults and again over real
  files in `manytalk test`'s scratch directory, and Raft's tests run over it too.
- **A node in a process** (TM3's third slice): the package `Tessera-Node`. One loop per node
  (`TesseraNodeLoop`) owns its voter over its file store, the listener its peers connect to, its
  connections to them and its deadlines, and polls without waiting. Raft's messages travel as
  checksummed frames (`TesseraPeerWire`), each taken only once it has arrived whole
  (`TesseraFrameReader`). The home's replica reaches its loop through a queue
  (`TesseraNodeLogPort`) and never waits on a loop that has stopped. `TesseraNodeMain` starts a
  node under `manytalk run --data-dir --connect`; the home opens on whichever node leads
  (`TesseraHome openIfLeading`). Fixed on the way: a new leader no longer publishes a second root
  after applying an earlier leader's opening, and a redirect's leader now crosses the wire.
  Three loops in one image elect, commit and apply on every replica over real loopback
  connections.
- **The histories of processes** (TM3's slice 3e; decision T27): the gate's caller,
  `TesseraNodeCaller`, keeps every delivery it makes and every reply it gets, and asks a node for
  the group's committed log (the wire's new delivery `entries`, `TesseraNodeClient
  entriesFrom:`). It writes them as a history in the checker's format, and the gate fails unless
  the checker written apart accepts it. Each delivery is now a fresh attempt under the same key.
- **The decisive test across processes** (TM3's slice 3f, its gate): §8's case runs across three
  node processes, in one caller process and two phases. A request commits, its leader is killed,
  the retry is answered from the record with the same receipt, and the killed node restarts over
  its files. Then a sale's reply is lost (`TesseraNodeClient send:`,
  `TesseraNodeCaller submitWithoutReply:with:token:as:`) and the leader that took it is killed at
  once, wherever the sale stands there; the retry sells once, a second buyer takes the last item
  and a third is told it is sold out. The checker written apart accepts the whole run's history,
  which now records the lost reply and the restarted node.
- **TESSERA for application developers** (the branch's decisions T34 to T36): the pages
  [`docs/guide.md`](docs/guide.md) (programming with TESSERA) and
  [`docs/answers.md`](docs/answers.md) (every answer and the caller's next step), and the Claude
  Code plugin `tessera` in a marketplace of its own,
  `tessera/claude-code`, beside ManyTalk's `manytalk` plugin, which it needs: its skill `requests`
  and a first graded case, a checkout that retries under the same request ID. With TM3 come the
  pages [`docs/testing.md`](docs/testing.md) and [`docs/deploying.md`](docs/deploying.md) and the
  skills `testing` and `operating`. The plugin is checked by `tessera/tools/plugin_check.py` in
  `scripts/check.sh`: its manifests, its references as renderings of the pages, every class it
  names a class of the project, and every example it marks evaluated in the project's image.
- **Decided:** T28 (`run`'s two options), T29 (main's areas stay on `TESSERA` until the merge), T30
  (a Rust harness), T31 (§7.2 L2200's interpreter written apart dismissed), T32 (`netConnect`
  needs a grant), T33 (the first push), T34 to T36 (the pages and the plugin).

### Under the hood

- **`NetSocket class >> connectToPort:timeoutMillis:`, an outgoing connection to a port of
  `127.0.0.1`** (ADR-T01 F row H4; slice tessera-hood-connect), in Web-Server over the primitive
  `netConnect`, submitted to the blocking pool as `netAccept` is: the port is the only address the
  image names, every other address refused (`RemoteBindingRefused`, ADR-008's amendment), and the
  socket is an accepted connection's twin, held by the connecting process. A refused connection,
  or one not made within the time limit (`nil`: the operating system's own), answers `nil`; any
  other failure signals `NetError`. Fixed on the way: on macOS a read of a connection whose both
  directions are shut failed with `Invalid argument` instead of answering its last bytes and the
  end of its input; and on Windows, where a refusal comes only after the system's own retries of
  the attempt, a connect with a time limit is one attempt for the whole time, so that a refused
  connection is answered `nil` as soon as Windows refuses it, not at the limit.
- **`manytalk run` for long-running processes** (ADR-T01 F row H12; the branch's decision T28;
  slice tessera-hood-run), so that a node of TM3 is `run --project … --eval …`:
  `--no-step-limit` runs the evaluation without the budget of 200 million steps of its own, until
  it answers or the process is stopped, keeping no copy of its Transcript in memory (the echo on
  standard output unchanged); `--build-dir <dir>`, with `--project` alone, builds the project's
  image into `<dir>/<name>.mtimage` instead of `<project>/build/`, so that processes started
  together on one project each write and load their own and nothing lands in the project's
  `build/`. `run` installs no signal handler: `SIGTERM` or `SIGINT` stops such a process with its
  default action, and nothing is left to clean up
  ([docs/use/cli.md](../docs/use/cli.md#a-long-running-process)).
- **`netConnect` needs a grant: `manytalk run --connect <port>`** (the branch's decision T32;
  slice tessera-hood-grant): a process connects to the ports its own open listeners are bound to
  — whichever of its processes bound them; a listener closed since no longer counts — and to the
  ports `--connect` names, repeatable, 1 to 65535 (a node's peers, a caller's server). Every other
  port, another local service's included, signals `NetError` naming the rule before any attempt,
  never `nil`; `test`, `serve`, `mcp` and the other commands grant none. TM3's caller is started
  with `--connect <the node's port>` ([docs/use/cli.md](../docs/use/cli.md#connecting-out); ADR-008's
  amendment, SECURITY.md).
- **A data directory for a process: `manytalk run --data-dir <dir>`** (ADR-T01 F row H5; slice
  tessera-hood-data), for TESSERA's file store. The directory is made when it is missing and its
  canonical path fixed at the start; `manytalk test` grants every run a scratch directory of its
  own, removed with its files when the run ends; no other command grants one. `SystemData`'s class
  side in Web-Server, over seven new primitives run on the blocking pool: `append:bytes:sync:`
  (with `sync_data` when asked, answering the new size), `read:from:count:` (at most 16 MiB a
  call), `sizeOf:` (`nil` for no file), `list:` (names and whether each is a directory, sorted
  bytewise), `delete:`, `replace:bytes:` (atomic: a temporary file, `sync_all`, a rename, the
  directory synced) and `truncate:to:` (a torn tail, §7.3). A path is relative, at most four names
  of ASCII letters, digits, `.`, `_` and `-`, never `.` or `..`, refused with `SystemDataError`
  before any I/O, and no symbolic link on it is followed
  ([docs/use/cli.md](../docs/use/cli.md#a-data-directory); SECURITY.md, ADR-021 D.6's amendment).

## TM2 — three replicas, simulated (2026-12-01)

- **Allocation by term** (§1.1.1): a home allocates OIDs and effect IDs only from blocks it commits
  in its own term, the first its readiness entry; an OID under which nothing is published is spent
  when it lies in a block of an earlier term.
- **A group of three simulated in one image** (`Tessera-Simulation`): Raft's voters over
  checksummed stores, and a world actor that owns time, the network and the faults and hands the
  home replicas the baton one at a time, so that a run replays from its script and seed under both
  executors.
- **§8's decisive test passes** — reserve the last item, lose the reply, crash during application,
  replace the leader, retry —, with §7.2's receipt, coalescing, allocation and leader-change cases
  and §7.3's crash and corruption cases.
- **§6.2's attempt queue**: waiting groups by key, every member answered by the digest of its
  binding, a retry of a recorded key answered by one logged observation for all the deliveries that
  wait together, `BindingNotRetained` and `QueueFull`.
- **Stale reads** (§2.3, T25); a failed strict query ordered by a `NoOp`; a deposed leader's strict
  query answered `Unavailable`, never its failure, result or `OutcomeUnknown` (§7.2).
- **Expected versions in transitions**: a replica whose applied version differs from the one a
  committed transition expects is quarantined until it is rebuilt (§2.1).
- **Histories**: each gate run's history exported for the checker written apart (T27), which
  accepts all six.
- **Faster turns**: a turn traces and encodes only the published objects it wrote — a store into
  the array that holds a kernel collection's elements counting as a store into the collection —
  and what it publishes, and the object table keeps its OIDs in order: in a home of about 2,000
  objects a small turn takes about 3.5 ms where it took about 0.5 s.
- **Moved or dismissed, by name:** §7.2's allocation cases with the authority away go to TM4 with
  fencing (T26); §7.2 L2200's run against an interpreter written apart is dismissed (T31).

### Under the hood

- **A checker of TESSERA's gate histories, written apart from the implementation** (the branch's
  decision T27; TESSERA §7.1, §7.2, §7.8; slice tessera-checker): in `crates/mt-conformance`, from
  the specification and `tessera/docs/history-format.md` alone, the oracle of §7.2 for one home and
  `stock-1` — every outcome, read, status and receipt computed again, never taken from the log; one
  serial history in real time; §1.4's status order; spent decided from the committed prefix — on
  51 generated fixtures (`tessera_oracle`, with `TESSERA_HISTORIES` for a directory of gate
  histories), and the executable model of §7.8 for Phase 0a on `stateright` with its seeded
  defects and a progress check under a published fairness assumption (`tessera_model`).
  [tessera/docs/checker.md](docs/checker.md) says what it checks and assumes.

## TM1 — one home in one image (2026-11-27)

- **The project `tessera/`** (ADR-T01), each package with its tests, against edition 16's vectors
  where it has them: the canonical encoding `TCE-1` with a float type of the port's own (T6, T12),
  the values and records of R2 and R6 to R8; the trust seam with its open stub suite; the Phase 0
  identity authority as an actor; a one-replica log; the object codec of R3 with a home's object
  table.
- **A home as an actor** whose keyed requests run once, as turns that evaluate in a transaction
  they abandon and apply the committed transition, its effects kept as self-contained outbox
  items; a home refuses, as `NotAdmitted` and recording nothing, an evaluation that passes a bound
  of the profile P0-default-22.
- **The caller's side**: stand-ins of remote objects whose messages go to their home as strict
  queries, and keyed requests through the façade `Tessera`, in §1.2's block form —
  `Tessera atomicOn: stock requestId: id do: [ … ]`, a clean block shipped by its code identity
  (T22) — or edition 16's send form.
- **Deep immutability in one home** (§1.1.3, T23): the three primitives, the immutable flag in the
  object versions, the rejections of what breaks them, found at the commit.
- **TESSERA §1.2's example** with §7.2's one-home cases (`Tessera-Examples`).

### Under the hood

- The third root `RemoteObject` and its stand-in (ADR-T01 B.1, D.1–D.4, F row H1; the branch's
  decision T10; slice tessera-hood-standin): `Object`'s roots are `ValueObject`, `IdentityObject`
  and `RemoteObject`, abstract, whose residents are identity objects of their home and which
  answers `isValue`, `isRemote` (false) and `copy` itself. Outside its home a remote object is a
  stand-in: an object of its own class with H0 bit 6, `REMOTE`, its body the OID (16 bytes) and the
  timeline (8), tag 1, its identity hash the OID's last four bytes modulo 2^30, made by
  `RemoteStandIn for:oid:timeline:` alone (primitives `standInNew`, `standInOid`,
  `standInTimeline`). A send to it is looked up in `RemoteStandIn`'s own method dictionary — `==`,
  `hash`, `class`, `isKindOf:`, `respondsTo:`, `isNil` and its kin, a local `printString`, `oid`,
  `timeline`, `isRemote` — without a superclass walk, and any other message goes to its class as
  `remoteForward:arguments:to:` (by default `RemoteRouteMissing`), with no `Message` and no
  `doesNotUnderstand:`; a send to any other receiver pays one bit test on the header word it
  reads already. Two stand-ins with equal bodies are `==`; the boundary engine admits one as it
  admits an `ActorReference`; the image loader refuses the bit on any other shape. Runtime layout
  version 11 (well-known classes 76–77 `RemoteObject`, `RemoteStandIn`): rebuild images. Both
  compilers count a resident's `self` as owned and `RemoteStandIn`'s as shareable; R-1-01 asserts
  the three roots.
- `Transaction writtenObjects` (ADR-T01 F row H2; the branch's decision T11; slice
  tessera-hood-tx-float): inside a transaction a fresh Array of the distinct objects the running
  attempt has written, read from its undo log and redo buffer — owned objects in the order of their
  first write, then shared ones, each once —, without Contexts, shared cells' storage, classes,
  `var` bindings or the attempt's own allocations; empty outside a transaction. Primitive
  `transactionWrittenObjects`, process state, transactional; no barrier or hot path changes.
- `Float >> ieeeBytes` and `Float class >> fromIeeeBytes:` (ADR-T01 E.2, F row H9; the branch's
  decision T12; slice tessera-hood-tx-float): a Float's eight IEEE 754 binary64 bytes, most
  significant first, as a ByteArray, and the Float of eight such bytes — TESSERA's float item,
  CBOR's binary64. Every NaN is the canonical one both ways (bytes `7ff8000000000000`); anything
  but a ByteArray of eight bytes signals `InvalidArgument`. Primitives `floatIeeeBytes` and
  `floatFromIeeeBytes`, pure, admitted in Level 0's speculative attempts.
- A clean block described and rebuilt (ADR-T01 F row H10; the branch's decision T18; slice
  tessera-hood-blocks), for the block form of a TESSERA request: `BlockClosure >> cleanParts`
  answers a clean closure — no `self`, `super`, instance or class-side variable, no
  `thisContext`, no captured `var` cell of an outer scope, no `^`, in it or a nested block — as
  the read-only `{ homeMethod. blockIndex. copiedValues }`, its block counted from 1 depth first
  in literal order (`CompiledMethod >> blocks`, `blockCount`, `isCleanBlockAt:`), its values in
  its manifest's order; `CompiledMethod >> cleanBlockAt:copying:` makes an equal closure from
  them, also in another actor. `cleanRefusal` and `isClean` say why not; a refusal is a
  `CleanBlockError` naming its reason. Primitives `blockCleanRefusal`, `blockCleanParts`
  (immutable reads) and `methodCleanBlockAtCopying` (managed write), transactional, guards in
  Level 0's speculative attempts; no compiler, bytecode or layout change.
- `Sha384 class >> digest:` and `hexDigest:` (ADR-T01 F row H6; slice tessera-hood-sha384), in
  Kernel-Text: the SHA-384 digest of FIPS 180-4 over a ByteArray, TESSERA's digest `H`, as a fresh
  ByteArray of 48 bytes or as 96 lowercase hexadecimal digits; anything but a ByteArray signals
  `InvalidArgument`. Primitive `sha384Digest`, written std only (ADR-007), pure: transactional and
  admitted in Level 0's speculative attempts; one call hashes a whole message, a 1 MiB entry in
  about 1.7 ms in a release build. A digest, not a cryptographic facility: no HMAC, no streaming.
- Bulk byte copies (ADR-T01 F row H11; slice tessera-hood-bytes): `ByteBuffer >>
  replaceFrom:to:with:startingAt:` copies from a ByteArray, another ByteBuffer or the buffer itself
  in one primitive, and `ByteArray >> copyFrom:to:` answers a fresh ByteArray of a range in one;
  each result is the inherited loop's for every input — an overlapping range of one buffer is
  copied forward, index by index, as the loop copies it —, and whatever the primitive refuses runs
  the loop, whose errors stay. Through them a ByteBuffer's `copyFrom:to:` and `,`, `ByteArray >>
  asByteBuffer` and a WriteStream's growth copy in one primitive too. Primitives
  `byteBufferReplaceFrom` (managed write: inside a transaction each 64-bit unit of the range is
  undo-logged once before the first store, `mt_authority::write_owned_bytes_trusted`) and
  `byteArrayCopyFrom` (pure), transactional and admitted in Level 0's speculative attempts. In a
  release build a replace of 1 MiB takes about 0.55 ms where the loop took 0.50 s, and a copy of
  1 MiB about 0.85 ms where the inherited method took 2.24 s.

## TM0 — foundations and the design record (2026-11-24)

- TESSERA's specification committed unedited under `spec/`; the project skeleton `tessera/`; three
  spikes in the running image (a turn in a transaction it abandons, stand-ins and routing, `TCE-1`
  against the first vectors; `Tessera-Spikes`); the design record ADR-T01, accepted by the
  administrator (T13), with the decisions T1 to T12.
