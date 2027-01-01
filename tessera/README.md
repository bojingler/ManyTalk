# TESSERA

TESSERA is an extension of ManyTalk for objects that several machines keep together. You program them as
ordinary objects, and TESSERA takes care of the rest:

- **Nothing is lost with one machine.** A group of three machines keeps every change. Two of them are enough
  to go on.
- **A change happens at most once.** Each request has a key of your choice, an order number for example. If an
  answer gets lost, send the request again under the same key: it does not run a second time.
- **An answer says what is known.** Done, refused, or not known yet: TESSERA never claims more than that.
- **Machines prove who they are,** and everything between them is encrypted.

The objects live in **homes**. All changes of a home happen one after the other, in the same order on every
machine. The specification behind it is in
[`spec/TESSERA_foundation_specification.md`](../spec/TESSERA_foundation_specification.md).

## State and limits

**TESSERA is an experiment.** It is new and has run in tests only, on macOS, Linux and Windows. Keep nothing in
it that you have nowhere else.

- It is not in ManyTalk's download. You get its sources from the repository, as below.
- A home holds up to 8 MiB on a machine, and all homes together about 45 MiB.
- A deployment has one group of machines, and its members do not change.
- One part of a deployment, the identity authority, runs once. While it is away, the group goes on only for as
  long as you have allowed it to (an hour in the guide's example), and then waits for it.
- To change an application's methods, stop all nodes and start them with the new code. The instance variables of
  classes whose objects are stored have to stay as they are.
- Effects on the outside world (a shipment, a payment) are recorded, but the part that carries them out is a
  stand-in for tests.
- There is no way back from a backup yet: it works in tests alone ([docs/restoring.md](docs/restoring.md)). Where a majority of the machines has
  lost its data, the group's data are lost.
- How much memory one request takes is not bounded. One that takes all of it ends, its caller hears that the
  outcome is unknown, and the other homes of that machine were short of memory meanwhile.

More on this is in [docs/deploying.md](docs/deploying.md#limits); what comes next is in
[ROADMAP.md](ROADMAP.md).

## Install

TESSERA's sources are in ManyTalk's repository. You run them with the download of ManyTalk, from 0.11 on, or build
ManyTalk yourself.

### With the download

For macOS on Apple Silicon and Windows 11 on x86-64, and from 0.12 on for Linux on x86-64. You need no Rust.

1. Unpack the [download](https://github.com/bojingler/ManyTalk/releases) and go into its folder
   ([Installing](../docs/use/installing.md)).
2. Get the sources of the same version, here 0.11.0, and put their directory `tessera` into that folder:

   ```sh
   git clone --depth 1 --branch v0.11.0 https://github.com/bojingler/ManyTalk.git sources
   cp -R sources/tessera .
   ```

3. Build the image that holds ManyTalk's kernel and TESSERA:

   ```sh
   ./manytalk build --project tessera --kernel corpus
   ```

Then go on with "See that it works" below. **Wherever a command on this page says `target/release/manytalk`, write
`./manytalk`**, on Windows in Git Bash too.

### From the repository

For Linux, and for whoever wants to change ManyTalk as well. You need:

- Git
- Rust, from [rustup.rs](https://rustup.rs), the stable channel (1.99 or newer)
- a linker: on macOS the Xcode Command Line Tools (`xcode-select --install`), on Linux a C compiler such as
  `gcc`, on Windows Visual Studio's C++ build tools
- a connection to the internet for the first build, which fetches the Rust libraries that TESSERA's encryption
  uses

On Windows, type the commands in Git Bash.

1. Get the sources. The address is the one that the repository's page shows under "Code":

   ```sh
   git clone <address of the repository> ManyTalk
   cd ManyTalk
   ```

2. Build ManyTalk. The first time takes a few minutes:

   ```sh
   cargo build --release -p manytalk
   ```

3. Build the image that holds ManyTalk's kernel and TESSERA:

   ```sh
   target/release/manytalk build --project tessera --kernel corpus
   ```

   It takes a few seconds and ends with a line like `corpus hash 5f0c…; built in 1.0 s`. The image is
   `tessera/build/Tessera.mtimage`.

4. See that it works:

   ```sh
   target/release/manytalk run --image tessera/build/Tessera.mtimage \
       --eval "(TesseraExampleDeployment withStock: 3) stock count"
   ```

   It prints `3`. This small program has started a home with a stock of three items and asked it for its count.

If you want to be sure that everything works on your machine, run TESSERA's own tests, one to two minutes:

```sh
target/release/manytalk test --image tessera/build/Tessera.mtimage --filter Tessera- --jobs 4
```

TESSERA runs on Windows as on macOS and Linux. Only some of its developers' tests don't
([docs/development.md](docs/development.md#the-second-peer)).

## First steps

**1. Watch the example.** Two buyers want the last item of a stock at the same moment:

```sh
target/release/manytalk run --image tessera/build/Tessera.mtimage --eval "TesseraExampleDeployment walk"
```

It prints seven steps, here shortened, and at the end a checksum of the home's state:

```text
1. Deployed: an identity authority, a log and a home whose root is a TesseraStock with 1 item. …
2. Alice and Bob race for the last item, their requests sent side by side. Alice: committed, answer 0.
   Bob: rejected, #(#signal #TesseraSoldOut 'sold out'). …
3. After a restock of 5, both retry under their keys (same session, same token). Alice: committed, answer 0,
   the same receipt: true. Bob: rejected, #(#signal #TesseraSoldOut 'sold out') — a recorded outcome is
   permanent. …
…
6. A second replica replays the log to revision 11 (the home's: 11); the same state digest: true.
7. Closed: 1 route dropped; the next collection reclaims the deployment's actors.
```

Step 3 is the point: both buyers ask again after new items have come, and both get their first answer again.
Nobody buys twice, and a refusal stays a refusal for that order.

**2. Send a request yourself.** Start the browser tools and open the address that the command prints:

```sh
target/release/manytalk serve --image tessera/build/Tessera.mtimage
```

Choose **Workspace**, type this, select it all and press **Print it**:

```smalltalk
| d alice |
d := TesseraExampleDeployment withStock: 1.
alice := d sessionFor: 'alice'.
d sell: 'order-1' for: alice.
d sell: 'order-1' for: alice.
d stock count
```

The answer is `0`: the second `sell:for:` has the same order number, so it gets the first answer again and sells
nothing. With `'order-2'` in the second one you get the error `TesseraRejected`,
since the stock is sold out.
[docs/guide.md](docs/guide.md) explains what happens there, and how to write your own objects and requests.

**3. Write your own classes.** A project of your own can't build on TESSERA yet: ManyTalk's `--project` knows the
kernel and one project. Until that changes there are two ways:

- **Beside TESSERA's packages**, in `tessera/src`, on a branch of your own. Then every command works with
  `--project tessera`, and what you change in the browser or with Claude Code is saved to the files.
- **In a directory of your own** with packages as in [`examples/shapes/src`](../examples/shapes/src). You build one
  image from all three and give it to `run`, `test` and `serve` with `--image my.mtimage`. Changes in the running image
  are not saved to the files.

  ```sh
  target/release/manytalk build corpus tessera/src <your directory> -o my.mtimage
  ```

`TesseraStock` and `TesseraExampleDeployment` in `tessera/src/Tessera-Examples` are a model for a first class and its
home.

**4. Go to several processes, then to several machines.** So far everything ran in one process, without a second
copy. [docs/deploying.md](docs/deploying.md) shows how to start three nodes, first on one machine and then on three,
and how to give them their keys.

## Guides

- [docs/guide.md](docs/guide.md): programming with TESSERA: homes, objects, requests, keys and retries, the limits
- [docs/answers.md](docs/answers.md): every answer, and what to do next
- [docs/modelling.md](docs/modelling.md): designing your objects: what a home may hold, and what a request costs
- [docs/testing.md](docs/testing.md): testing your application when messages get lost and machines fail
- [docs/deploying.md](docs/deploying.md): running nodes on one or several machines, with their keys, and what
  survives a crash
- [docs/restoring.md](docs/restoring.md): what bringing a group back from a backup will need; not possible in a real
  deployment yet
- [claude-code/](claude-code/README.md): a plugin that teaches Claude Code to develop with TESSERA

For people who work on TESSERA itself: [docs/development.md](docs/development.md) with its packages, its claims and
its tests, the [design record](../docs/maintain/adr/ADR-T01-tessera-remote-objects.md), and the
[changelog](CHANGELOG.md).
