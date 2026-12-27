"""Tests of tessera/tools/two_peer_run.py that need no binary: every variant that the second peer can
play has its outcome written, for each place where it can be played, and no outcome is written for a
variant that is gone; and the values that the two programs are given."""

import sys
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOOLS))

import two_peer_run as gate  # noqa: E402
from second_peer import hostile, primitives, records  # noqa: E402

PLACES = {
    (hostile.INITIATOR, hostile.OPEN): gate.PORT_ANSWERS_OPENING,
    (hostile.RESPONDER, hostile.OPEN): gate.PORT_OPENS,
    (hostile.INITIATOR, hostile.ENROLLMENT): gate.PORT_ISSUES,
    (hostile.RESPONDER, hostile.ENROLLMENT): gate.PORT_ENROLLS,
    (hostile.INITIATOR, hostile.ROTATION): gate.PORT_ROTATES,
    (hostile.RESPONDER, hostile.ROTATION): gate.PORT_ASKS_TO_ROTATE,
}
ASKS = {(hostile.INITIATOR, of) for of in (hostile.ENROLLMENT, hostile.ROTATION)}


class Outcomes(unittest.TestCase):
    def test_each_variant_has_one_in_each_place(self):
        own_case = {"lose-answer"}  # the peer asks again after a lost answer
        for place, written in PLACES.items():
            with self.subTest(place):
                variants = {name for name, of in hostile.VARIANTS.items() if place in of.where}
                if place in ASKS:
                    variants -= own_case
                variants -= {name for at, name in gate.NOT_PLAYED if at == " ".join(place)}
                self.assertEqual(set(written), variants)

    def test_what_is_not_played_exists(self):
        for place, name in gate.NOT_PLAYED:
            self.assertIn(tuple(place.split()), hostile.VARIANTS[name].where)

    def test_a_refusal_counts_for_its_reason_alone(self):
        said = "refused TesseraTrustRefused: a proof of the other side"
        self.assertEqual(gate.expect_reason("of the other side", said), said[8:])
        for wanted, line in (
            ("a code that does not verify", said), ("of the other side", "granted"), (None, said),
        ):  # fmt: skip
            with self.assertRaises(gate.Failed):
                gate.expect_reason(wanted, line)

    def test_a_variant_without_an_occasion_shows_nothing(self):
        gate.expect_played("silent", [{"event": "refused", "played": ["silent"]}])
        with self.assertRaises(gate.Failed):
            gate.expect_played("silent", [{"event": "refused", "played": []}])


class Values(unittest.TestCase):
    def test_smalltalk_literals(self):
        given = (1, None, [b"\x01\xff", (2, 3)])
        self.assertEqual(gate.smalltalk(given), "{ 1. nil. { #[1 255]. { 2. 3. }. }. }")

    @unittest.skipIf(primitives.missing(), "; ".join(primitives.missing()))
    def test_each_part_of_a_statement_is_changed_apart(self):
        key = primitives.CompositeKey.generate()
        body = [1, b"alice"]
        made = records.Statement(b"gate", 1, 1, bytes(48), (1, None, None), (1, 1), body)
        signed = records.signed_by(key, made, records.STATEMENT_CONTEXT)
        text = signed.encoded().hex()
        half = primitives.MLDSA65_SIGNATURE
        seen = set()
        for where, changed in gate.altered(text).items():
            other = records.Signed.parse(bytes.fromhex(changed))
            parts = (
                other.tbs != signed.tbs,
                other.signature[:half] != signed.signature[:half],
                other.signature[half:] != signed.signature[half:],
            )
            self.assertEqual(sum(parts), 1, where)
            seen.add(parts)
        self.assertEqual(len(seen), 3)


if __name__ == "__main__":
    unittest.main()
