# Security

## Threat model of `manytalk serve`

ManyTalk images are headless and expose their development tools through an HTTP/WebSocket
server. Those tools evaluate arbitrary Smalltalk code in the image **by design**: anyone who can
reach the server and present a valid session token has full control of the image and of
everything the VM process can do on the host.

The baseline protections (decided in ADR-008) are:

- the server binds to `127.0.0.1` only; it never listens on a public interface by default;
- every connection must present a per-launch session token printed to the console at startup;
- no credentials, tokens or image contents are written to logs.

Do not expose the server to a network. If remote access is needed, tunnel it (for example over
SSH) and treat the tunnel as granting shell-equivalent access.

## Supported versions

There is no release yet. Security fixes land on `main`.

## Reporting a vulnerability

Security contact: to be decided by the project owner (roadmap decision queue). Until then,
report issues privately to the repository owner rather than in a public issue.
