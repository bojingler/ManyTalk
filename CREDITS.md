# Credits

ManyTalk stands on other people's work. This page names what it is built on, what inspired it, and earlier work that
did something comparable before. Where a design record says how an idea was used or changed, it is linked.

Something is missing or wrong? Please [open an issue](https://github.com/bojingler/ManyTalk/issues).

## Built on

### Methods from research that ManyTalk implements

| Work | What ManyTalk does with it |
|---|---|
| Dave Dice, Ori Shalev, Nir Shavit: "Transactional Locking II". DISC 2006, pp. 194–208. [doi](https://doi.org/10.1007/11864219_14) | Transactions: one version clock for all, versioned records beside the data, the check when a transaction ends. ManyTalk moves a transaction's view forward where it can, and lets it wait for another one that is being published ([ADR-006](docs/maintain/adr/ADR-006-transactions-and-level0-hooks.md), [ADR-019](docs/maintain/adr/ADR-019-m5-transactions-runtime-interfaces.md)) |
| Haim Kermany, Erez Petrank: "The Compressor: Concurrent, Incremental, and Parallel Compaction". PLDI 2006, pp. 354–363. [doi](https://doi.org/10.1145/1133981.1134023) | Compacting the heap in place: new addresses follow from mark bits and a table of offsets. The count kept for each region is as in the parallel old-generation collector of HotSpot, OpenJDK's virtual machine ([ADR-034](docs/maintain/adr/ADR-034-sliding-compaction.md)) |
| C. J. Cheney: "A Nonrecursive List Compacting Algorithm". Communications of the ACM 13(11), 1970, pp. 677–678. [doi](https://doi.org/10.1145/362790.362798) | The copying collector finds what is left to do by a scan pointer in the copied objects themselves, here one in each chunk ([ADR-032](docs/maintain/adr/ADR-032-parallel-copying.md)) |
| Barry Hayes: "Ephemerons: A New Finalization Mechanism". OOPSLA 1997, pp. 176–183. [doi](https://doi.org/10.1145/263698.263733) The paper credits George Bosworth with the invention | Weak dictionaries whose values may refer to their own keys ([ADR-023](docs/maintain/adr/ADR-023-weak-references.md)) |
| L. Peter Deutsch, Allan M. Schiffman: "Efficient Implementation of the Smalltalk-80 System". POPL 1984, pp. 297–302. [doi](https://doi.org/10.1145/800017.800542) | Machine code made for a method when it is first needed, and a send that remembers the class it met last ([ADR-036](docs/maintain/adr/ADR-036-jit.md)) |
| Raimund Seidel, Cecilia R. Aragon: "Randomized Search Trees". Algorithmica 16, 1996, pp. 464–497. [doi](https://doi.org/10.1007/BF01940876) | The index of lent ranges is such a tree, a treap |
| David Blackman, Sebastiano Vigna: "Scrambled Linear Pseudorandom Number Generators". ACM Transactions on Mathematical Software 47(4), 2021. [doi](https://doi.org/10.1145/3460772) | `Random` is xoshiro128** |
| Guy L. Steele Jr., Doug Lea, Christine H. Flood: "Fast Splittable Pseudorandom Number Generators". OOPSLA 2014, pp. 453–472. [doi](https://doi.org/10.1145/2660193.2660195) | SplitMix64 makes seeds and priorities, in TESSERA's simulation too |
| George Marsaglia: "Xorshift RNGs". Journal of Statistical Software 8(14), 2003. [doi](https://doi.org/10.18637/jss.v008.i14) Sebastiano Vigna: "An Experimental Exploration of Marsaglia's xorshift Generators, Scrambled". ACM Transactions on Mathematical Software 42(4), 2016. [doi](https://doi.org/10.1145/2845077) | xorshift64* chooses in the tests |
| Austin Appleby's MurmurHash3; Donald E. Knuth: The Art of Computer Programming, volume 3, section 6.4 (multiplicative hashing); the FNV hash of Glenn Fowler, Landon Curt Noll and Kiem-Phong Vo | Mixing hash values |
| Diego Ongaro, John Ousterhout: "In Search of an Understandable Consensus Algorithm". USENIX ATC 2014, pp. 305–319. [Page](https://www.usenix.org/conference/atc14/technical-sessions/presentation/ongaro) Diego Ongaro: "Consensus: Bridging Theory and Practice". Dissertation, Stanford University, 2014. [Page](http://purl.stanford.edu/qr033xr6097) | Raft keeps the three copies of a [TESSERA](https://github.com/bojingler/ManyTalk/tree/main/tessera) home the same; the vote before the vote is from the dissertation ([ADR-T01](docs/maintain/adr/ADR-T01-tessera-remote-objects.md)) |
| Robert Tarjan: "Depth-First Search and Linear Graph Algorithms". SIAM Journal on Computing 1(2), 1972, pp. 146–160. [doi](https://doi.org/10.1137/0201010) | Models of TESSERA find runs that never end |

### Cryptography, for TESSERA and secured connections

ManyTalk writes three things itself after their standards: SHA-384 (FIPS 180-4), the composite signature of ML-DSA-65 and Ed25519
(M. Ounsworth, J. Gray, M. Pala, J. Klaußner, S. Fluhrer, [RFC 10073](https://doi.org/10.17487/RFC10073)), and the key agreement
X25519MLKEM768 (K. Kwiatkowski, P. Kampanakis, B. E. Westerbaan, D. Stebila, [RFC 10024](https://doi.org/10.17487/RFC10024)). TESSERA's
encoding is a part of CBOR (C. Bormann, P. Hoffman, [RFC 8949](https://doi.org/10.17487/RFC8949)). Everything else comes from crates, and
behind it stands this work:

| Standard | The work it came from |
|---|---|
| ML-KEM, FIPS 203 | Bos, Ducas, Kiltz, Lepoint, Lyubashevsky, Schanck, Schwabe, Seiler, Stehlé: "CRYSTALS – Kyber". EuroS&P 2018, pp. 353–367. [doi](https://doi.org/10.1109/EuroSP.2018.00032) |
| ML-DSA, FIPS 204 | Ducas, Kiltz, Lepoint, Lyubashevsky, Schwabe, Seiler, Stehlé: "CRYSTALS-Dilithium". TCHES 2018(1), pp. 238–268. [doi](https://doi.org/10.46586/tches.v2018.i1.238-268) |
| SLH-DSA, FIPS 205 | Bernstein, Hülsing, Kölbl, Niederhagen, Rijneveld, Schwabe: "The SPHINCS+ Signature Framework". CCS 2019, pp. 2129–2146. [doi](https://doi.org/10.1145/3319535.3363229) |
| X25519, RFC 7748 | Daniel J. Bernstein: "Curve25519: New Diffie-Hellman Speed Records". PKC 2006, pp. 207–228. [doi](https://doi.org/10.1007/11745853_14) |
| Ed25519, RFC 8032 | Bernstein, Duif, Lange, Schwabe, Yang: "High-Speed High-Security Signatures". Journal of Cryptographic Engineering 2(2), 2012, pp. 77–89. [doi](https://doi.org/10.1007/s13389-012-0027-1) |
| HKDF, RFC 5869 | Hugo Krawczyk: "Cryptographic Extraction and Key Derivation: The HKDF Scheme". CRYPTO 2010, pp. 631–648. [doi](https://doi.org/10.1007/978-3-642-14623-7_34) |
| HMAC, RFC 2104 | Bellare, Canetti, Krawczyk: "Keying Hash Functions for Message Authentication". CRYPTO 1996, pp. 1–15. [doi](https://doi.org/10.1007/3-540-68697-5_1) |
| AES-GCM, SP 800-38D | McGrew, Viega: "The Security and Performance of the Galois/Counter Mode (GCM) of Operation". INDOCRYPT 2004, pp. 343–355. [doi](https://doi.org/10.1007/978-3-540-30556-9_27) |
| TLS 1.3, RFC 9846 | E. Rescorla |

### Software and standards

- **Rust,** its standard library and its compiler with **LLVM**.
- **The crates that the program contains,** above all rustls and the cryptographic crates of the RustCrypto and dalek projects.
  [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) names every one with its licence and its authors' notices.
- **For the tests alone:** Stateright by Jonathan Nadal, a model checker; Python and OpenSSL; the test vectors of NIST's ACVP server and of the
  Wycheproof project.
- **Tonel,** the text format for Smalltalk source from the Pharo community, in which the corpus is written.
- **"Are We Fast Yet",** the comparison of language implementations by Stefan Marr, Benoit Daloze and Hanspeter Mössenböck (DLS 2016,
  [doi](https://doi.org/10.1145/2989225.2989232)). ManyTalk's port of its programs is in the repository's folder `examples/are-we-fast-yet`; two
  of them, Richards and DeltaBlue, come from Sun's **Strongtalk** release instead. The authors of each and the licences are in
  [LICENSES.md](https://github.com/bojingler/ManyTalk/blob/main/examples/are-we-fast-yet/LICENSES.md) there.
- **The Model Context Protocol** and JSON-RPC, WebSocket (RFC 6455), JSON (RFC 8259), IEEE 754 and the
  **Unicode** character data.

## Inspired by

- **Smalltalk-80** and the people who made it at Xerox PARC, Alan Kay, Dan Ingalls, Adele Goldberg and their colleagues: the
  language, the image, and the browser in it. Its processes and its scheduler raised the question from which ManyTalk came.
- **Pharo** and **VisualWorks:** the library, the tools and the names that Smalltalkers expect
  ([library audit](docs/maintain/archive/library-audit.md)).
- **The ANSI Smalltalk standard,** NCITS 319-1998, read in its public draft 1.9: the library's protocols and how exceptions
  behave ([ADR-040](docs/maintain/adr/ADR-040-restarts-and-their-transfers.md)).
- **Squeak and its Spur virtual machine:** the signal for low memory, the marks that tell a small number from an object. **GNU
  Smalltalk:** `Iterable`.
- **V8's Sparkplug** compiler and **CPython's** PEP 744: read before ManyTalk's own compiler was designed
  ([ADR-036](docs/maintain/adr/ADR-036-jit.md)).
- **Java's virtual machine:** memory pools and the limit on time spent collecting, as models for the low-memory signal.
- **Common Lisp's condition system** and the people behind it, for the restarts: code around an error names ways to go on, and
  whoever handles the error chooses one before anything is given up. Kent M. Pitman: "Condition Handling in the Lisp Language
  Family", in Advances in Exception Handling Techniques, Springer 2001, pp. 39–59, [doi](https://doi.org/10.1007/3-540-45407-1_3). Guy L. Steele Jr.:
  Common Lisp the Language, second edition, 1990, chapter 29. Restarts that cross a process or a transaction are ManyTalk's own
  ([ADR-040](docs/maintain/adr/ADR-040-restarts-and-their-transfers.md), [ADR-041](docs/maintain/adr/ADR-041-restart-offers.md)).
- **CORBA,** for TESSERA: objects on other machines, called through references. Object Management Group: "Common Object Request
  Broker Architecture", first version 1991, [page](https://www.omg.org/spec/CORBA).
- **The Analyst** of Xerox PARC, which showed early what a Smalltalk application can be: windows, pictures, links and the network in one.
- **Research on parallel programs:** ownership regions, transactions with closed children, structured borrowing, isolated actors and
  speculation are the ideas that [Background and Technical Overview](docs/understand/history.md) names as what a parallel Smalltalk needs. The works
  that ManyTalk follows in detail stand above, comparable ones below.

## Earlier work

Comparable work that came before. ManyTalk took nothing from it directly, as far as its records tell.

- **Parallel Smalltalks.** Joseph Pallas, David Ungar: "Multiprocessor Smalltalk: A Case Study of a Multiprocessor-Based
  Programming Environment", PLDI 1988, pp. 268–277, [doi](https://doi.org/10.1145/53990.54017). RoarVM by David Ungar and Sam S. Adams at
  IBM Research, continued by Stefan Marr, a Squeak virtual machine for many cores.
- **Collectors.** Diab Abuaiadh, Yoav Ossia, Erez Petrank, Uri Silbershtein: "An Efficient Parallel Heap Compaction Algorithm",
  OOPSLA 2004, pp. 224–236, [doi](https://doi.org/10.1145/1028976.1028995). For a young space of each process's own: Damien Doligez, Xavier
  Leroy, POPL 1993, pp. 113–123, [doi](https://doi.org/10.1145/158511.158611); Tamar Domani and others, "Thread-Local Heaps for Java", ISMM
  2002, pp. 76–87, [doi](https://doi.org/10.1145/512429.512439). Compared in [ADR-034](docs/maintain/adr/ADR-034-sliding-compaction.md) and
  [ADR-037](docs/maintain/adr/ADR-037-process-local-young-space.md).
- **Objects that have an owner.** David G. Clarke, John M. Potter, James Noble: "Ownership Types for Flexible Alias Protection", OOPSLA 1998,
  pp. 48–64, [doi](https://doi.org/10.1145/286936.286947). Rust's ownership and borrowing, checked by its compiler. Erlang's processes, which share nothing.
- **Children that end before their scope.** Nathaniel J. Smith: "Notes on structured concurrency, or: Go statement considered harmful", 2018,
  [page](https://vorpus.org/blog/notes-on-structured-concurrency-or-go-statement-considered-harmful/).
- **What can't be divided.** Gene M. Amdahl: "Validity of the Single Processor Approach to Achieving Large Scale Computing Capabilities", AFIPS Spring
  Joint Computer Conference 1967, p. 483, [doi](https://doi.org/10.1145/1465482.1465560).
- **Transactions in memory, and why locks don't add up.** Maurice Herlihy, J. Eliot B. Moss: "Transactional Memory: Architectural Support for Lock-Free
  Data Structures", ISCA 1993, pp. 289–300, [doi](https://doi.org/10.1145/165123.165164). Tim Harris, Simon Marlow, Simon Peyton Jones, Maurice
  Herlihy: "Composable Memory Transactions", PPoPP 2005, pp. 48–60, [doi](https://doi.org/10.1145/1065944.1065952).
- **Exceptions that leave a transaction.** Tim Harris: "Exceptions and Side-Effects in Atomic Blocks", Workshop on Concurrency and
  Synchronization in Java Programs, 2004.
- **A transaction that keeps losing gets through.** William N. Scherer III, Michael L. Scott: "Advanced Contention Management for Dynamic
  Software Transactional Memory", PODC 2005, pp. 240–248, [doi](https://doi.org/10.1145/1073814.1073861). Adam Welc, Bratin Saha, Ali-Reza
  Adl-Tabatabai: "Irrevocable Transactions and Their Applications", SPAA 2008, pp. 285–296, [doi](https://doi.org/10.1145/1378533.1378584).

**Comparable to TESSERA:**

- **A request that runs at most once.** Andrew D. Birrell, Bruce Jay Nelson: "Implementing Remote Procedure Calls", TOCS 2(1), 1984,
  [doi](https://doi.org/10.1145/2080.357392). Collin Lee and others: "Implementing Linearizability at Large Scale and Low Latency" (RIFL), SOSP
  2015, [doi](https://doi.org/10.1145/2815400.2815416).
- **Authority that ends by the clock.** Cary G. Gray, David R. Cheriton: "Leases: An Efficient Fault-Tolerant Mechanism for Distributed File Cache
  Consistency", SOSP 1989, [doi](https://doi.org/10.1145/74850.74870).
- **One history that everybody agrees on.** Maurice P. Herlihy, Jeannette M. Wing: "Linearizability", TOPLAS 12(3), 1990,
  [doi](https://doi.org/10.1145/78969.78972). Brian M. Oki, Barbara H. Liskov: "Viewstamped Replication", PODC 1988,
  [doi](https://doi.org/10.1145/62546.62549). Leslie Lamport: "The Part-Time Parliament", TOCS 16(2), 1998, [doi](https://doi.org/10.1145/279227.279229).
  Flavio P. Junqueira, Benjamin C. Reed, Marco Serafini: "Zab", DSN 2011, [doi](https://doi.org/10.1109/DSN.2011.5958223).
- **Smalltalk objects on several machines, or that outlive the program.** Dominique Decouchant, OOPSLA 1986, [doi](https://doi.org/10.1145/28697.28743).
  John K. Bennett: "The Design and Implementation of Distributed Smalltalk", OOPSLA 1987, [doi](https://doi.org/10.1145/38765.38836). Paul L. McCullough:
  "Transparent Forwarding: First Steps", OOPSLA 1987, [doi](https://doi.org/10.1145/38765.38837). George Copeland, David Maier: "Making Smalltalk a Database
  System", SIGMOD 1984, [doi](https://doi.org/10.1145/602259.602300), from which GemStone came. David A. Smith and others: "Croquet", C5 2003,
  [doi](https://doi.org/10.1109/C5.2003.1222325).
- **Objects of many machines in other languages.** Argus (Barbara Liskov, CACM 31(3), 1988, [doi](https://doi.org/10.1145/42392.42399)), Emerald (Eric Jul and others, TOCS
  6(1), 1988, [doi](https://doi.org/10.1145/35037.42182)), Thor (Barbara Liskov and others, SIGMOD 1996, [doi](https://doi.org/10.1145/233269.233346)), Orleans (Sergey Bykov
  and others, SOCC 2011, [doi](https://doi.org/10.1145/2038916.2038932)).
- **Storage that may be damaged, transactions known in advance, tests whose faults repeat.** Tushar D. Chandra and others: "Paxos Made Live", PODC 2007,
  [doi](https://doi.org/10.1145/1281100.1281103). Ramnatthan Alagappan and others: "Protocol-Aware Recovery for Consensus-Based Storage", FAST 2018,
  [page](https://www.usenix.org/conference/fast18/presentation/alagappan). Jeannette M. Wing, Chun Gong: "Testing and Verifying Concurrent Objects", JPDC 17, 1993,
  [doi](https://doi.org/10.1006/jpdc.1993.1015). Alexander Thomson and others: "Calvin", SIGMOD 2012, [doi](https://doi.org/10.1145/2213836.2213838). Jingyu Zhou and
  others: "FoundationDB", SIGMOD 2021, [doi](https://doi.org/10.1145/3448016.3457559).
