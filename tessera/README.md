# TESSERA on ManyTalk

An extension of ManyTalk with **remote objects**: persistent objects grouped into *homes*, each
home with one serial history kept by a replicated log, requests that run at most once per key, and
honest answers under failure. Its contract is the TESSERA specification,
[`spec/TESSERA_foundation_specification.md`](../spec/TESSERA_foundation_specification.md) (version
1.5), with its reproducibility part, edition 16
([`spec/TESSERA-A1-edition-16.md`](../spec/TESSERA-A1-edition-16.md), the vectors and the reference
program beside it).

TESSERA was specified as a system of its own. Here it becomes part of ManyTalk: `RemoteObject`, a
third hierarchy under `Object`, written in ManyTalk on its actors, transactions and structured
concurrency, with the changes it needs in the kernel and the VM kept small and listed. The work is
done on branch `TESSERA`, whose outcome is its merge into `main`.

## Status

Design round (milestone TM0). The design record is
[ADR-T01](../docs/adr/ADR-T01-tessera-remote-objects.md), Proposed; its load-bearing assumptions
are tested by the spikes of `src/Tessera-Spikes` (a request as one turn that evaluates in a
transaction it abandons and hands its change out; a reference value that forwards to its home;
TESSERA's canonical encoding against edition 16's vectors). The extension itself is not built yet.

| Milestone | What it brings |
|---|---|
| TM0 | the design record, and spikes in the running image that test its load-bearing assumptions |
| TM1 | one home in one image: the object model and the request contract (TESSERA §1), the first outcome |
| TM2 | three replicas in one image, simulated: the decisive test of TESSERA §8 |
| TM3 | three processes on one machine |
| TM4 to TM6 | TESSERA's Phase 0, steps 0a to 0c |
| TM7 | the security layer (TESSERA §6.5) |
| TM8 | the merge into `main` |

## Working on it

The project is an application project (ADR-035 B): this directory's `project.st`, its packages
under `src/`, built over the kernel's corpus.

```sh
manytalk build --project tessera --kernel corpus     # the image, tessera/build/Tessera.mtimage
manytalk test --project tessera --kernel corpus      # the project's tests, reference executor
manytalk test --project tessera --kernel corpus --parallel
manytalk mcp --project tessera --kernel corpus       # the image's MCP endpoint over stdio
```

Code is changed in the running image through the endpoint's code tools, which write it back to
the Tonel files under `src/` ([docs/claude-code.md](../docs/claude-code.md)); the files are the
truth, and every start rebuilds the image from them. Changes to the kernel, the crates or the
specifications are made apart from the project, each with its ADR amendment.
