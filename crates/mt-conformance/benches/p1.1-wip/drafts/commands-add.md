# The §34.4 baseline, pass 1 (slice WS-P1.1), one group of sections per hold of the measuring lock,
# each from a quiet reading; the repeats pass the image the bench built (--image, an absolute path):
cargo bench -p mt-conformance --bench tm_costs
cargo bench -p mt-conformance --bench commit_clock
cargo bench -p mt-conformance --bench tx_costs -- --fi-manytalk <dir>/fi-target/release/manytalk \
    --base-manytalk <dir>/e4b4bfb-target/release/manytalk --base-image <dir>/e4b4bfb.mtimage
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only layers,members,reads,parks
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only recovery,acceptor,witness,heap
cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only conflict
cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only futures
cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only contexts,publication
cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only horizon
cargo bench -p mt-conformance --bench gc_costs -- --runs 5
# a row over eight environment sizes: the command run once per size, the environment grown by one
# variable of 0 to 3 584 bytes in steps of 512 (the bench's and every `manytalk run`'s stack moves):
for pad in 0 512 1024 1536 2048 2560 3072 3584; do
  P11_PAD=$(printf '%*s' $pad '' | tr ' ' x) cargo bench -p mt-conformance --bench tx_costs -- \
      --runs 3 --only detection,failures,plain --fi-manytalk … --base-manytalk … --base-image …
done
# the `Plain` loop's image cross-check: this binary over C8.0's corpus (270a85f) against its own image
git archive --format=tar --output=<dir>/c80.tar 270a85f corpus && tar -xf <dir>/c80.tar -C <dir>/c80
target/release/manytalk build <dir>/c80/corpus -o <dir>/c80.mtimage
cargo bench -p mt-conformance --bench tx_costs -- --only plain --image <abs>/target/release/tx-costs-kernel.mtimage \
    --base-manytalk <abs>/target/release/manytalk --base-image <dir>/c80.mtimage
