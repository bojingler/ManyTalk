//! SHA-384 of a completed `ByteArray` (`corpus/PRIMITIVES.md` "Text, symbols, bytes,
//! characters"; branch TESSERA, ADR-T01 F row H6; slice tessera-hood-sha384).
//!
//! TESSERA's digest `H` is SHA-384 (TESSERA edition 16 R0, trust suite TS-1): a request's block
//! form hashes its method's disassembly (ADR-T01 D.10), and receipts, bindings, digests and
//! entries hash too. [`sha384`] is FIPS 180-4's SHA-384 written here, std only (ADR-007):
//! SHA-512's compression (§6.4.2) over the message padded to whole 1024-bit blocks (§5.1.2),
//! from SHA-384's own initial hash value (§5.3.4), the first six of the eight 64-bit words of the
//! result, most significant byte first (§6.5). [`sha384_digest`] is the row `sha384Digest`
//! behind `Sha384 class >> digest:`.
//!
//! **One primitive, the whole message.** The digest is computed in one call, within the one step
//! of its send and unpolled, as a large copy is (ADR-011's notes of slice 2, "Left for M2's exit
//! and after": long primitives stretch a round; a worker in one delays only its own part of a
//! collection's handshakes, ADR-030A D.3). The largest message a turn hands it is an entry of at
//! most 1 MiB, which takes about 1.7 ms in a release build on the release machine (a binding of
//! 8 KiB about 14 µs; ADR-T01's implementation notes of the slice), so nothing is chunked.

use mt_core::Format;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::Process;

use super::{PrimCall, PrimResult};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// The length of a SHA-384 digest in bytes (FIPS 180-4 §6.5: 384 bits).
pub const SHA384_LEN: usize = 48;

/// SHA-512's block in bytes (FIPS 180-4 §5.1.2: 1024 bits).
const BLOCK: usize = 128;

/// SHA-384's initial hash value H(0) (FIPS 180-4 §5.3.4): the first 64 bits of the fractional
/// parts of the square roots of the ninth to the sixteenth prime numbers.
const H0: [u64; 8] = [
    0xcbbb_9d5d_c105_9ed8,
    0x629a_292a_367c_d507,
    0x9159_015a_3070_dd17,
    0x152f_ecd8_f70e_5939,
    0x6733_2667_ffc0_0b31,
    0x8eb4_4a87_6858_1511,
    0xdb0c_2e0d_64f9_8fa7,
    0x47b5_481d_befa_4fa4,
];

/// SHA-512's constants K0 to K79 (FIPS 180-4 §4.2.3): the first 64 bits of the fractional parts
/// of the cube roots of the first eighty prime numbers.
const K: [u64; 80] = [
    0x428a_2f98_d728_ae22,
    0x7137_4491_23ef_65cd,
    0xb5c0_fbcf_ec4d_3b2f,
    0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538,
    0x59f1_11f1_b605_d019,
    0x923f_82a4_af19_4f9b,
    0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242,
    0x1283_5b01_4570_6fbe,
    0x2431_85be_4ee4_b28c,
    0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f,
    0x80de_b1fe_3b16_96b1,
    0x9bdc_06a7_25c7_1235,
    0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2,
    0xefbe_4786_384f_25e3,
    0x0fc1_9dc6_8b8c_d5b5,
    0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275,
    0x4a74_84aa_6ea6_e483,
    0x5cb0_a9dc_bd41_fbd4,
    0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab,
    0xa831_c66d_2db4_3210,
    0xb003_27c8_98fb_213f,
    0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2,
    0xd5a7_9147_930a_a725,
    0x06ca_6351_e003_826f,
    0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc,
    0x2e1b_2138_5c26_c926,
    0x4d2c_6dfc_5ac4_2aed,
    0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de,
    0x766a_0abb_3c77_b2a8,
    0x81c2_c92e_47ed_aee6,
    0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364,
    0xa81a_664b_bc42_3001,
    0xc24b_8b70_d0f8_9791,
    0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218,
    0xd699_0624_5565_a910,
    0xf40e_3585_5771_202a,
    0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8,
    0x1e37_6c08_5141_ab53,
    0x2748_774c_df8e_eb99,
    0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63,
    0x4ed8_aa4a_e341_8acb,
    0x5b9c_ca4f_7763_e373,
    0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc,
    0x78a5_636f_4317_2f60,
    0x84c8_7814_a1f0_ab72,
    0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28,
    0xa450_6ceb_de82_bde9,
    0xbef9_a3f7_b2c6_7915,
    0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c,
    0xd186_b8c7_21c0_c207,
    0xeada_7dd6_cde0_eb1e,
    0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba,
    0x0a63_7dc5_a2c8_98a6,
    0x113f_9804_bef9_0dae,
    0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84,
    0x32ca_ab7b_40c7_2493,
    0x3c9e_be0a_15c9_bebc,
    0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6,
    0x597f_299c_fc65_7e2a,
    0x5fcb_6fab_3ad6_faec,
    0x6c44_198c_4a47_5817,
];

/// SHA-384 (FIPS 180-4 §6.5) of `message`: SHA-512's computation from SHA-384's initial hash
/// value, the first six words of the final hash value as 48 bytes, most significant first.
///
/// The padding (§5.1.2) appends the bit `1`, the fewest zero bits that leave the length 896
/// modulo 1024, and the message's length in bits as a 128-bit big-endian integer; the message's
/// whole blocks are compressed where they lie, and the one or two blocks the padding ends are
/// built in a buffer of two blocks. Total for every length a slice has (its bit length is below
/// 2^67, so the 128-bit field always holds it).
pub fn sha384(message: &[u8]) -> [u8; SHA384_LEN] {
    let mut state = H0;
    let (blocks, rest) = message.as_chunks::<BLOCK>();
    for block in blocks {
        compress(&mut state, block);
    }
    // The last 0x80 byte and the 16-byte length fit after `rest` in one block when `rest` is at
    // most 111 bytes long (§5.1.2: 111 + 1 + 16 = 128), and need a second block otherwise.
    let mut tail = [0u8; 2 * BLOCK];
    tail[..rest.len()].copy_from_slice(rest);
    tail[rest.len()] = 0x80;
    let end = if rest.len() < BLOCK - 16 {
        BLOCK
    } else {
        2 * BLOCK
    };
    let bits = (message.len() as u128) * 8;
    tail[end - 16..end].copy_from_slice(&bits.to_be_bytes());
    for block in tail[..end].as_chunks::<BLOCK>().0 {
        compress(&mut state, block);
    }
    let mut digest = [0u8; SHA384_LEN];
    for (bytes, word) in digest.as_chunks_mut::<8>().0.iter_mut().zip(state) {
        *bytes = word.to_be_bytes();
    }
    digest
}

/// SHA-512's hash computation over one 128-byte `block` (FIPS 180-4 §6.4.2): the message
/// schedule of eighty words (§4.1.3's σ0 and σ1), eighty rounds over the working variables
/// (Σ0, Σ1, Ch and Maj), and the hash value advanced by them, every addition modulo 2^64.
fn compress(state: &mut [u64; 8], block: &[u8; BLOCK]) {
    let mut w = [0u64; 80];
    for (word, bytes) in w.iter_mut().zip(block.as_chunks::<8>().0) {
        *word = u64::from_be_bytes(*bytes);
    }
    for t in 16..80 {
        let s0 = w[t - 15].rotate_right(1) ^ w[t - 15].rotate_right(8) ^ (w[t - 15] >> 7);
        let s1 = w[t - 2].rotate_right(19) ^ w[t - 2].rotate_right(61) ^ (w[t - 2] >> 6);
        w[t] = w[t - 16]
            .wrapping_add(s0)
            .wrapping_add(w[t - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (k, w) in K.iter().zip(w) {
        let big_s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(big_s1)
            .wrapping_add(ch)
            .wrapping_add(*k)
            .wrapping_add(w);
        let big_s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = big_s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (word, working) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *word = word.wrapping_add(working);
    }
}

/// `Sha384 class >> digest: aByteArray` (ADR-T01 F row H6; slice tessera-hood-sha384): the
/// SHA-384 digest ([`sha384`]) of the argument's bytes, as a fresh completed `ByteArray` of 48
/// bytes. The argument is a completed `ByteArray` — a value, immutable storage every execution
/// reads with plain loads (ADR-019 C.9), as `floatFromIeeeBytes` reads its eight bytes — of any
/// length; anything else fails into the method body before any effect, which signals
/// `InvalidArgument`. The receiver is not read. Pure: no state is read but the argument's bytes,
/// so the row runs as it is inside a transaction's attempt and in a speculative attempt of
/// Level 0, where the answer is allocated into the attempt's chunks.
pub fn sha384_digest(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.arity != 1 {
        return Ok(PrimResult::Fail);
    }
    let argument = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, argument, well_known_classes::BYTE_ARRAY)
        || heap.format(argument) != Format::Bytes
        || !heap.is_completed(argument)
    {
        return Ok(PrimResult::Fail);
    }
    let digest = sha384(heap.bytes(argument));
    Ok(PrimResult::Return(interp.new_byte_value(
        heap,
        process,
        well_known_classes::BYTE_ARRAY,
        &digest,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// `n` bytes counting up from 0 modulo 256, the message of the padding's boundary cases.
    fn counting(n: usize) -> Vec<u8> {
        (0..n).map(|i| i as u8).collect()
    }

    #[test]
    fn the_fips_180_4_examples_hash_to_their_digests() {
        // FIPS 180-4's SHA-384 examples (NIST's "Example Algorithms", SHA384.pdf and
        // SHA2_Additional.pdf): the empty message, the one-block "abc", the two-block 896-bit
        // message and one million "a".
        assert_eq!(
            hex(&sha384(b"")),
            "38b060a751ac96384cd9327eb1b1e36a21fdb71114be0743\
             4c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"
        );
        assert_eq!(
            hex(&sha384(b"abc")),
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded163\
             1a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
        );
        let two_blocks: &[u8] = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmn\
            hijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        assert_eq!(two_blocks.len() * 8, 896);
        assert_eq!(
            hex(&sha384(two_blocks)),
            "09330c33f71147e83d192fc782cd1b4753111b173b3b05d2\
             2fa08086e3b0f712fcc7c71a557e2db966c3e9fa91746039"
        );
        assert_eq!(
            hex(&sha384(&vec![b'a'; 1_000_000])),
            "9d0e1809716474cb086e834e310a4a1ced149e9c00f24852\
             7972cec5704c2a5b07b8b3dc38ecc4ebae97ddd87f3d8985"
        );
    }

    #[test]
    fn the_padding_s_boundaries_hash_to_a_second_opinion_s_digests() {
        // §5.1.2's boundaries: 111 bytes are the most that end in one padded block, 112 the
        // fewest that need a second; 127 and 128 straddle a whole block, 239 and 240 the same two
        // boundaries one block later. The digests are Python's `hashlib.sha384` of the same
        // messages (bytes counting up from 0 modulo 256), an implementation of its own.
        for (n, digest) in [
            (
                111,
                "f5f9fe110d809d34029de262a01b208356caec6e054c7f92\
                 6b2591f6c9780579d4b59f5578c6f531a84f158a33660cef",
            ),
            (
                112,
                "33ba080ec0ccb378e4e95fed3b26c23aa1a280476e007519\
                 ee47f60cd9c5c8a65d627259a9aa2fd33ca06d3c14ee5548",
            ),
            (
                127,
                "d5fcfe2fcf6b3ef375ede37c8123d9b78065fecc1d55197e\
                 2f7721e6e9a93d0ba4d7fd15f9b96dea2744df24141ba2ef",
            ),
            (
                128,
                "ca2385773319124534111a36d0581fc3f00815e907034b90\
                 cff9c3a861e126a741d5dfcff65a417b6d7296863ac0ec17",
            ),
            (
                239,
                "2556cf077a788c49bb6d600f4a3cee635c4443832d169f76\
                 1537afee2980742b9f34afbc87f598dd0aedc4a826ed6a73",
            ),
            (
                240,
                "d64769ad58f5a338669b935f3431e5bef31667d0a2437bff\
                 78f1e5275075f434fff675f9833ea04ac4e5c2e2c2c99b8c",
            ),
        ] {
            assert_eq!(hex(&sha384(&counting(n))), digest, "{n} bytes");
        }
    }

    #[test]
    fn a_mebibyte_hashes_to_its_digest() {
        // The largest message a turn hands the primitive (an entry, at most 1 MiB; ADR-T01's
        // notes of the slice): 2^20 bytes counting up modulo 256, against `hashlib.sha384`.
        assert_eq!(
            hex(&sha384(&counting(1 << 20))),
            "9e0f00b7255c1c21136b1c652c09117597f310a0e9ed491c\
             24c512b4a0b2b873edb46f17f42b621c5b063705a5d86e6c"
        );
    }

    #[test]
    fn every_length_through_three_blocks_differs_from_its_neighbours() {
        // A message's length is part of its padding: the digests of the prefixes of one message
        // up to three blocks long are pairwise distinct, and each is deterministic.
        let message = counting(3 * BLOCK);
        let digests: Vec<[u8; SHA384_LEN]> =
            (0..=message.len()).map(|n| sha384(&message[..n])).collect();
        let mut sorted = digests.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), digests.len());
        assert_eq!(sha384(&message[..200]), digests[200]);
    }
}
