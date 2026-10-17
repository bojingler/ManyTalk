# corpus

ManyTalk sources in Tonel format, one package per directory, one class per file (ADR-004).
The stage-1 kernel packages arrive with milestone M1d; see `docs/roadmap.md`.

Packages are the source of truth; `manytalk build corpus/ -o build/kernel.mtimage` compiles them
into an image and `manytalk verify` proves the image matches them.
