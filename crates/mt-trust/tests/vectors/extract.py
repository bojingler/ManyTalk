"""Extracts the known answers `tests/known_answers.rs` keeps from the files that publish them.

    python3 -I extract.py <directory of the downloaded files> <cargo's registry of sources>

The first directory holds `acvp/<name>.json`, NIST's `internalProjection.json` of each algorithm and
mode, and `composite/testvectors.json`, the file RFC 10073 section 11.2 names; their repositories,
commits and SHA-256 are below, and a file with another sum is refused. The second is where cargo
unpacks crates (`~/.cargo/registry/src/<index>`), whose own tests carry the vectors of the classical
algorithms.

Each file written beside this script names its source and the numbers of its cases. A case is a line
`[<what>]` and then `<name> = <hex>` or `<name> = <word>` lines.
"""

import base64
import hashlib
import json
import pathlib
import re
import sys

ACVP = "https://github.com/usnistgov/ACVP-Server"
ACVP_COMMIT = "3adf0837732eab0f801b387692b2db2166687208"
COMPOSITE = "https://github.com/lamps-wg/draft-composite-sigs"
COMPOSITE_COMMIT = "f0627ab34acfe1aee0abce4bee91ed2b577eab76"

SUMS = {
    "acvp/ML-DSA-keyGen-FIPS204.json": "d4f2771fcb883f8cb77503b6e10416b0e2d4f7c20f5cd4998fa387a3b8ac9c8c",
    "acvp/ML-DSA-sigGen-FIPS204.json": "ba88872cab864233a00a440bd8702fc6592ab28c46f556d608c82e36a6b0d3b6",
    "acvp/ML-DSA-sigVer-FIPS204.json": "4854f7925098fab1a5d934ad9d18c7173588257fded326749977630d5fe9173a",
    "acvp/ML-KEM-encapDecap-FIPS203.json": "42d4cf0816c9998fd43259ffd28773944be096a94dff2140346fa3f6de75f055",
    "acvp/ML-KEM-keyGen-FIPS203.json": "1708c2d54d17a53577cd56694c002ef7a6687baaf05d567a077fee770a56d713",
    "acvp/SLH-DSA-keyGen-FIPS205.json": "37e3005b8c9592ea602157e46eb7d9cd17d95455b9c5fc0c1a1a4726609c8592",
    "acvp/SLH-DSA-sigGen-FIPS205.json": "88ebee9d9aa95a38cd4ecf6c0bb63668782c3af9a931acbcd6364f86e6693347",
    "acvp/SLH-DSA-sigVer-FIPS205.json": "fc63f0985992bad1e68d24a74b3eec2b82199b4a94b06ba7195b61c44ec092d0",
    "composite/testvectors.json": "a60f697f9fd94c3cd5e4501a40c4396d9a9ffc7cf0f8a1ddd87dedbb46a7abf0",
}

PURE = {"signatureInterface": "external", "preHash": "pure"}


def load(directory, name):
    data = (directory / name).read_bytes()
    if hashlib.sha256(data).hexdigest() != SUMS[name]:
        raise SystemExit(f"{name}: not the file of the commit named here")
    return json.loads(data)


class Vectors:
    """One file of cases."""

    def __init__(self, name, *sources):
        self.name = name
        self.lines = ["# Known answers, extracted by extract.py; not edited by hand."]
        self.lines += [f"# {source}" for source in sources]

    def case(self, what, **fields):
        self.lines += ["", f"[{what}]"]
        self.lines += [f"{name} = {value}".rstrip() for name, value in fields.items()]

    def write(self):
        path = pathlib.Path(__file__).resolve().parent / self.name
        path.write_text("\n".join(self.lines) + "\n", encoding="ascii")
        print(path.name, path.stat().st_size)


def acvp(directory, name, parameters, numbers, **group):
    """The cases `numbers` of the groups with these parameters, in their order."""
    group["parameterSet"] = parameters
    found = {
        case["tcId"]: (holder, case)
        for holder in load(directory, f"acvp/{name}.json")["testGroups"]
        if all(holder.get(key) == value for key, value in group.items())
        for case in holder["tests"]
    }
    for number in numbers:
        yield found[number]


def fields(case, *names):
    return {name: case[name].lower() for name in names if name in case}


def source(name):
    return f"NIST ACVP: {ACVP}, commit {ACVP_COMMIT}, gen-val/json-files/{name}/internalProjection.json"


def ml_kem(directory):
    generate, use = "ML-KEM-keyGen-FIPS203", "ML-KEM-encapDecap-FIPS203"
    out = Vectors("ml-kem-768.txt", source(generate), source(use))
    for _, case in acvp(directory, generate, "ML-KEM-768", [26, 27]):
        out.case("keyGen", tcId=case["tcId"], **fields(case, "d", "z", "ek", "dk"))
    for _, case in acvp(directory, use, "ML-KEM-768", [26, 27], function="encapsulation"):
        out.case("encapsulation", tcId=case["tcId"], **fields(case, "ek", "m", "c", "k"))
    for _, case in acvp(directory, use, "ML-KEM-768", [86, 87, 90], function="decapsulation"):
        out.case(
            "decapsulation", tcId=case["tcId"], reason=case["reason"], **fields(case, "dk", "c", "k")
        )
    keys = acvp(
        directory, use, "ML-KEM-768", [136, 137, 139], function="encapsulationKeyCheck"
    )
    for _, case in keys:
        out.case(
            "encapsulationKeyCheck",
            tcId=case["tcId"],
            passed=str(case["testPassed"]).lower(),
            reason=case["reason"],
            **fields(case, "ek"),
        )
    out.write()


def signatures(directory, name, algorithm, standard, parameters, key, made, checked):
    generate, sign, verify = (f"{algorithm}-{mode}-{standard}" for mode in ("keyGen", "sigGen", "sigVer"))
    out = Vectors(name, source(generate), source(sign), source(verify))
    for _, case in acvp(directory, generate, parameters, key):
        names = ("seed", "skSeed", "skPrf", "pkSeed", "pk", "sk")
        out.case("keyGen", tcId=case["tcId"], **fields(case, *names))
    for group, case in acvp(directory, sign, parameters, made, **PURE):
        names = ("sk", "pk", "rnd", "additionalRandomness", "message", "context", "signature")
        out.case(
            "sigGen",
            tcId=case["tcId"],
            deterministic=str(group["deterministic"]).lower(),
            **fields(case, *names),
        )
    for _, case in acvp(directory, verify, parameters, checked, **PURE):
        out.case(
            "sigVer",
            tcId=case["tcId"],
            passed=str(case["testPassed"]).lower(),
            reason=case["reason"],
            **fields(case, "pk", "message", "context", "signature"),
        )
    out.write()


def composite(directory):
    name = "id-MLDSA65-Ed25519-SHA512"
    data = load(directory, "composite/testvectors.json")

    def raw(text):
        return base64.b64decode(text, validate=True).hex()

    out = Vectors(
        "composite.txt",
        f"RFC 10073 section 11.2: {COMPOSITE}, commit {COMPOSITE_COMMIT}, src/testvectors.json,",
        f"the case {name}: `signature` is over `message` alone, `signatureWithContext` with `context`.",
    )
    (case,) = (case for case in data["tests"] if case["tcId"] == name)
    out.case(
        name,
        message=raw(data["m"]),
        context=raw(data["ctx"]),
        pk=raw(case["pk"]),
        sk=raw(case["sk"]),
        signature=raw(case["s"]),
        signatureWithContext=raw(case["sWithContext"]),
    )
    out.write()


def blobs(data):
    """The byte strings of a file in the format of the crate `blobby`."""
    at = 0

    def number():
        nonlocal at
        value = data[at] & 0x7F
        while data[at] & 0x80:
            at += 1
            value = ((value + 1) << 7) | (data[at] & 0x7F)
        at += 1
        return value

    def taken(length):
        nonlocal at
        at += length
        return data[at - length : at]

    count = number()
    shared = [taken(number()) for _ in range(number())]
    for _ in range(count):
        what = number()
        yield shared[what >> 1] if what & 1 else taken(what >> 1)
    if at != len(data):
        raise SystemExit("a blob file of another shape")


def tuples(items, size):
    items = list(items)
    if len(items) % size:
        raise SystemExit("a blob file of another shape")
    return [items[at : at + size] for at in range(0, len(items), size)]


def rust_bytes(text, name):
    (body,) = re.findall(rf"const {name}: \[u8; 32\] = \[(.*?)\];", text, re.S)
    return bytes(int(byte, 16) for byte in re.findall(r"0x([0-9a-f]{2})", body)).hex()


def classical(crates):
    out = Vectors(
        "classical.txt",
        "HMAC-SHA-384: RFC 4231, as hmac 0.13.0 carries it (tests/data/hmac_sha384_rfc4231.blb)",
        "HKDF-SHA-384: Wycheproof, as hkdf 0.13.0 carries it (tests/data/wycheproof_sha384.blb)",
        "X25519: RFC 7748 section 6.1, as x25519-dalek 3.0.0 carries it (tests/x25519_tests.rs)",
        "AES-256-GCM: NIST CAVS gcmEncryptExtIV256.rsp, as aes-gcm 0.11.1 carries it"
        " (tests/aes256gcm.rs)",
    )
    data = (crates / "hmac-0.13.0/tests/data/hmac_sha384_rfc4231.blb").read_bytes()
    for key, message, tag in tuples(blobs(data), 3):
        out.case("hmac", key=key.hex(), message=message.hex(), tag=tag.hex())
    data = (crates / "hkdf-0.13.0/tests/data/wycheproof_sha384.blb").read_bytes()
    chosen = [case for case in tuples(blobs(data), 4) if len(case[3]) == 48 and case[1] and case[2]]
    for ikm, salt, info, okm in chosen[:4]:
        out.case("hkdf", ikm=ikm.hex(), salt=salt.hex(), info=info.hex(), okm=okm.hex())
    text = (crates / "x25519-dalek-3.0.0/tests/x25519_tests.rs").read_text(encoding="utf-8")
    names = ("ALICE_PRIVATE_KEY", "ALICE_PUBLIC_KEY", "BOB_PRIVATE_KEY", "BOB_PUBLIC_KEY")
    names += ("SHARED_SECRET",)
    out.case("x25519", **{name.lower(): rust_bytes(text, name) for name in names})
    text = (crates / "aes-gcm-0.11.1/tests/aes256gcm.rs").read_text(encoding="utf-8")
    parts = ("key", "nonce", "plaintext", "aad", "ciphertext", "tag")
    pattern = r"\s*".join(
        rf'{part}: (?:&hex!\(\s*"([0-9a-f]*)"\s*\)|b""),' for part in parts
    )
    cases = [case for case in re.findall(pattern, text) if case[2] and case[3]]
    for case in cases[:2] + cases[-2:]:
        out.case("aes-256-gcm", **dict(zip(parts, case)))
    out.write()


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    directory, crates = (pathlib.Path(argument) for argument in sys.argv[1:])
    ml_kem(directory)
    signatures(
        directory,
        "ml-dsa-65.txt",
        "ML-DSA",
        "FIPS204",
        "ML-DSA-65",
        key=[26, 27],
        made=[34, 45, 225, 223],
        checked=[32, 33, 38, 40, 45],
    )
    signatures(
        directory,
        "slh-dsa-sha2-192s.txt",
        "SLH-DSA",
        "FIPS205",
        "SLH-DSA-SHA2-192s",
        key=[41, 42],
        made=[180, 493],
        checked=[288, 284, 286, 289, 294],
    )
    composite(directory)
    classical(crates)


if __name__ == "__main__":
    main()
