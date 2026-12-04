//! Edition 16's canonical encoding `TCE-1` (R1), as far as the checker reads receipts (R7's
//! `RCPT`), computes the digests of keys, bindings and queries (R6), and the model writes them: a
//! decoder that refuses every non-canonical form, an encoder, and R2's values from the format's.

use super::history::{Binding, Declared, DeclaredKind, Key, Oid, Query, Value};

/// A `TCE-1` item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tce {
    Int(i128),
    /// A bignum (tags 2 and 3): negative, and its magnitude's bytes (for tag 3, of −1 − n).
    Big(bool, Vec<u8>),
    Bytes(Vec<u8>),
    Array(Vec<Tce>),
    Map(Vec<(u64, Tce)>),
    False,
    True,
    Null,
}

/// Decodes one item that is the whole input.
pub fn decode(bytes: &[u8]) -> Result<Tce, String> {
    let mut at = 0;
    let v = item(bytes, &mut at, 0)?;
    if at != bytes.len() {
        return Err(format!("{} bytes after the item", bytes.len() - at));
    }
    Ok(v)
}

fn head(bytes: &[u8], at: &mut usize) -> Result<(u8, u64), String> {
    let b = *bytes.get(*at).ok_or("the input ends")?;
    *at += 1;
    let major = b >> 5;
    let info = b & 31;
    let take = |n: usize, at: &mut usize| -> Result<u64, String> {
        let s = bytes
            .get(*at..*at + n)
            .ok_or("the input ends inside a head")?;
        *at += n;
        Ok(s.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x)))
    };
    let n = match info {
        0..=23 => u64::from(info),
        24 => {
            let n = take(1, at)?;
            if n < 24 {
                return Err("a head longer than its value needs".into());
            }
            n
        }
        25 => {
            let n = take(2, at)?;
            if n <= 0xff {
                return Err("a head longer than its value needs".into());
            }
            n
        }
        26 => {
            let n = take(4, at)?;
            if n <= 0xffff {
                return Err("a head longer than its value needs".into());
            }
            n
        }
        27 => {
            let n = take(8, at)?;
            if n <= 0xffff_ffff {
                return Err("a head longer than its value needs".into());
            }
            n
        }
        _ => {
            return Err(format!(
                "additional information {info}: no indefinite length in TCE-1"
            ));
        }
    };
    Ok((major, n))
}

fn item(bytes: &[u8], at: &mut usize, depth: usize) -> Result<Tce, String> {
    if depth > 64 {
        return Err("nested too deeply".into());
    }
    let start = *at;
    let (major, n) = head(bytes, at)?;
    Ok(match major {
        0 => Tce::Int(i128::from(n)),
        1 => Tce::Int(-1 - i128::from(n)),
        2 => {
            let len = usize::try_from(n).map_err(|_| "a byte string too long")?;
            let s = bytes
                .get(*at..*at + len)
                .ok_or("the input ends inside a byte string")?;
            *at += len;
            Tce::Bytes(s.to_vec())
        }
        3 => return Err("a text string: not in TCE-1".into()),
        4 => {
            let mut items = Vec::new();
            for _ in 0..n {
                items.push(item(bytes, at, depth + 1)?);
            }
            Tce::Array(items)
        }
        5 => {
            let mut members: Vec<(u64, Tce)> = Vec::new();
            for _ in 0..n {
                let k = match item(bytes, at, depth + 1)? {
                    Tce::Int(k) if k >= 0 => k as u64,
                    _ => return Err("a map key that is not an unsigned integer".into()),
                };
                if members.last().is_some_and(|(p, _)| *p >= k) {
                    return Err("map keys not in ascending order".into());
                }
                members.push((k, item(bytes, at, depth + 1)?));
            }
            Tce::Map(members)
        }
        6 => {
            if n != 2 && n != 3 {
                return Err(format!("tag {n}: TCE-1 has only the bignum tags 2 and 3"));
            }
            let Tce::Bytes(mag) = item(bytes, at, depth + 1)? else {
                return Err("a bignum without its byte string".into());
            };
            if mag.first() == Some(&0) {
                return Err("a bignum with a leading zero byte".into());
            }
            if mag.len() <= 8 {
                return Err(
                    "a bignum where an integer of major type 0 or 1 holds the value".into(),
                );
            }
            Tce::Big(n == 3, mag)
        }
        7 => match n {
            20 => Tce::False,
            21 => Tce::True,
            22 => Tce::Null,
            _ => {
                return Err(format!(
                    "simple value or float at byte {start}: not in TCE-1"
                ));
            }
        },
        _ => unreachable!("three bits"),
    })
}

fn put_head(out: &mut Vec<u8>, major: u8, n: u64) {
    let m = major << 5;
    if n < 24 {
        out.push(m | n as u8);
    } else if n <= 0xff {
        out.extend([m | 24, n as u8]);
    } else if n <= 0xffff {
        out.push(m | 25);
        out.extend((n as u16).to_be_bytes());
    } else if n <= 0xffff_ffff {
        out.push(m | 26);
        out.extend((n as u32).to_be_bytes());
    } else {
        out.push(m | 27);
        out.extend(n.to_be_bytes());
    }
}

/// Encodes an item canonically.
pub fn encode(v: &Tce) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, v);
    out
}

fn put(out: &mut Vec<u8>, v: &Tce) {
    match v {
        Tce::Int(n) if *n >= 0 => put_head(out, 0, *n as u64),
        Tce::Int(n) => put_head(out, 1, (-1 - *n) as u64),
        Tce::Big(neg, mag) => {
            put_head(out, 6, if *neg { 3 } else { 2 });
            put_head(out, 2, mag.len() as u64);
            out.extend(mag);
        }
        Tce::Bytes(b) => {
            put_head(out, 2, b.len() as u64);
            out.extend(b);
        }
        Tce::Array(items) => {
            put_head(out, 4, items.len() as u64);
            for i in items {
                put(out, i);
            }
        }
        Tce::Map(members) => {
            put_head(out, 5, members.len() as u64);
            for (k, i) in members {
                put_head(out, 0, *k);
                put(out, i);
            }
        }
        Tce::False => out.push(0xf4),
        Tce::True => out.push(0xf5),
        Tce::Null => out.push(0xf6),
    }
}

/// A format value as R2 encodes it (`[2, bytes]` a String, `[3, bytes]` a Symbol, `[4, bytes]` a
/// ByteArray, `[5, [...]]` an Array, `[7, timeline, oid]` a live reference).
pub fn of_value(v: &Value) -> Tce {
    match v {
        Value::Nil => Tce::Null,
        Value::True => Tce::True,
        Value::False => Tce::False,
        Value::Int(n) if (-(1i128 << 64)..(1i128 << 64)).contains(n) => Tce::Int(*n),
        Value::Int(n) => big_of_decimal(&n.to_string()),
        Value::BigInt(s) => big_of_decimal(s),
        Value::Str(s) => Tce::Array(vec![Tce::Int(2), Tce::Bytes(s.as_bytes().to_vec())]),
        Value::Sym(s) => Tce::Array(vec![Tce::Int(3), Tce::Bytes(s.as_bytes().to_vec())]),
        Value::Bytes(b) => Tce::Array(vec![Tce::Int(4), Tce::Bytes(b.clone())]),
        Value::Array(items) => Tce::Array(vec![
            Tce::Int(5),
            Tce::Array(items.iter().map(of_value).collect()),
        ]),
        Value::Ref { oid, timeline } => qualified(*oid, *timeline),
    }
}

/// R2's qualified reference `[7, timelineId, oid]`.
pub fn qualified(oid: Oid, timeline: u64) -> Tce {
    Tce::Array(vec![
        Tce::Int(7),
        Tce::Int(i128::from(timeline)),
        Tce::Bytes(oid.0.to_vec()),
    ])
}

fn big_of_decimal(s: &str) -> Tce {
    let (neg, digits) = match s.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, s),
    };
    // The magnitude in base 256, little-endian while building.
    let mut mag: Vec<u8> = vec![0];
    for d in digits.bytes() {
        let mut carry = u32::from(d - b'0');
        for limb in mag.iter_mut() {
            let x = u32::from(*limb) * 10 + carry;
            *limb = x as u8;
            carry = x >> 8;
        }
        while carry > 0 {
            mag.push(carry as u8);
            carry >>= 8;
        }
    }
    if neg {
        // Tag 3 holds −1 − n: subtract one from the magnitude.
        for limb in mag.iter_mut() {
            if *limb == 0 {
                *limb = 0xff;
            } else {
                *limb -= 1;
                break;
            }
        }
    }
    while mag.len() > 1 && mag.last() == Some(&0) {
        mag.pop();
    }
    mag.reverse();
    Tce::Big(neg, mag)
}

/// R7's detail of a rejection, by its reason: a value for reason 1, an index for 2, a qualified
/// reference (or `null`) for 3, 4 and 9, `[qualified reference, homeId]` for 5,
/// `[qualified reference, homeId, position]` for 10 and 11, `null` for 6 to 8. The format writes
/// the arrays of reasons 5, 10 and 11 as JSON arrays; R7 encodes them as bare arrays, not as
/// Array values.
pub fn of_detail(reason: u32, detail: &Value) -> Tce {
    match (reason, detail) {
        (5 | 10 | 11, Value::Array(items)) => Tce::Array(items.iter().map(of_value).collect()),
        _ => of_value(detail),
    }
}

/// R6's operation: `[1, selector]` with the selector's bytes (as edition 16's `BIND-06` writes
/// it), or `[2, block]` for a block request, its block `[9, codeIdentity, []]` — the format names
/// no captured inputs.
fn operation(selector: &str, block: Option<&str>) -> Tce {
    match block {
        Some(code) => {
            let identity = (0..code.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&code[i..i + 2], 16).expect("hex the reader checked"))
                .collect();
            Tce::Array(vec![
                Tce::Int(2),
                Tce::Array(vec![
                    Tce::Int(9),
                    Tce::Bytes(identity),
                    Tce::Array(Vec::new()),
                ]),
            ])
        }
        None => Tce::Array(vec![Tce::Int(1), Tce::Bytes(selector.as_bytes().to_vec())]),
    }
}

/// R6's `KEY = [10, timelineId, homeId, callerIdentity, sessionId, token]`, the caller identity the
/// UTF-8 of the format's `caller` and a String token its UTF-8 (version 2 of the format fixes both);
/// `None` for a token that is neither a String nor a ByteArray, which no `KEY` holds.
pub fn key(k: &Key, timeline: u64, home: u64) -> Option<Tce> {
    let token = match &k.token {
        Value::Str(s) => s.as_bytes().to_vec(),
        Value::Bytes(b) => b.clone(),
        _ => return None,
    };
    Some(Tce::Array(vec![
        Tce::Int(10),
        Tce::Int(i128::from(timeline)),
        Tce::Int(i128::from(home)),
        Tce::Bytes(k.caller.as_bytes().to_vec()),
        Tce::Int(i128::from(k.session)),
        Tce::Bytes(token),
    ]))
}

/// R6's `declared`: each entry `[kind, reference]`, kind 1 a read and 2 a test, the reference a
/// qualified reference (R2's kind 7) or, for a read of a version, a version reference
/// `[8, timelineId, oid, homeRevision]` (kind 8). The entries are encoded in the order the
/// history gives them, which R6 requires to be the ascending order of the references' bytes; that
/// order is not checked here. Versions 1 and 2 of the format declare nothing: `[]`.
fn declared(d: Option<&[Declared]>) -> Tce {
    Tce::Array(
        d.unwrap_or_default()
            .iter()
            .map(|d| {
                let kind = match d.kind {
                    DeclaredKind::Read => 1,
                    DeclaredKind::Test => 2,
                };
                let reference = match d.revision {
                    None => qualified(d.oid, d.timeline),
                    Some(r) => Tce::Array(vec![
                        Tce::Int(8),
                        Tce::Int(i128::from(d.timeline)),
                        Tce::Bytes(d.oid.0.to_vec()),
                        Tce::Int(i128::from(r)),
                    ]),
                };
                Tce::Array(vec![Tce::Int(kind), reference])
            })
            .collect(),
    )
}

/// R6's `BIND = [11, receiver, operation, arguments, preconditions, declared]`: the format's
/// bindings carry no preconditions (Phase 0a), and declare dependencies from version 3 on.
pub fn bind(b: &Binding, timeline: u64) -> Tce {
    Tce::Array(vec![
        Tce::Int(11),
        qualified(b.receiver, b.receiver_timeline.unwrap_or(timeline)),
        operation(&b.selector, b.block.as_deref()),
        Tce::Array(b.args.iter().map(of_value).collect()),
        Tce::Array(Vec::new()),
        declared(b.declared.as_deref()),
    ])
}

/// R6's `QUERY = [12, receiver, operation, arguments, declared]`.
pub fn query(q: &Query, timeline: u64) -> Tce {
    Tce::Array(vec![
        Tce::Int(12),
        qualified(q.receiver, q.receiver_timeline.unwrap_or(timeline)),
        operation(&q.selector, None),
        Tce::Array(q.args.iter().map(of_value).collect()),
        declared(q.declared.as_deref()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_refuses_non_canonical_forms() {
        let v = Tce::Array(vec![
            Tce::Int(22),
            Tce::Int(-500),
            Tce::Bytes(vec![1, 2, 3]),
            Tce::Map(vec![(1, Tce::Null), (7, Tce::True)]),
            Tce::Int(u64::MAX.into()),
            Tce::Int(-1 - i128::from(u64::MAX)),
        ]);
        assert_eq!(decode(&encode(&v)), Ok(v));
        for bad in [
            &[0x18, 0x05][..],
            &[0x60],
            &[0x9f, 0xff],
            &[0xf9, 0, 0],
            &[0x01, 0x02],
            &[0xa2, 2, 0, 1, 0],
        ] {
            assert!(decode(bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            big_of_decimal("18446744073709551616"),
            Tce::Big(false, vec![1, 0, 0, 0, 0, 0, 0, 0, 0])
        );
    }

    fn oid(hex: &str) -> Oid {
        let b: Vec<u8> = (0..32)
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
            .collect();
        Oid(b.try_into().expect("16 bytes"))
    }

    fn hex_of(t: &Tce) -> String {
        encode(t).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Edition 16's vectors `BIND-08` and `BIND-09` (a binding declaring a read and a test, and the
    /// same with the kinds exchanged, BIND-09 a different binding) and `QRY-02` (a strict query
    /// declaring one read): the declared dependencies of version 3 of the format, encoded by R6.
    #[test]
    fn declared_dependencies_as_edition_16_encodes_them() {
        let declared = |first: DeclaredKind, second: DeclaredKind| {
            Some(vec![
                Declared {
                    kind: first,
                    oid: oid("000b0000000000000000000000000001"),
                    timeline: 1,
                    revision: None,
                },
                Declared {
                    kind: second,
                    oid: oid("000b0000000000000000000000000002"),
                    timeline: 1,
                    revision: None,
                },
            ])
        };
        let binding = |declared| Binding {
            receiver: oid("000a0000000000000000000000000001"),
            receiver_timeline: Some(1),
            selector: "transfer:to:".into(),
            args: vec![
                Value::Int(5),
                Value::Ref {
                    oid: oid("000a0000000000000000000000000002"),
                    timeline: 1,
                },
            ],
            block: None,
            declared,
        };
        let head = "860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a\
                    820583070150000a00000000000000000000000000028082";
        let read = "820183070150000b0000000000000000000000000001";
        let test = "820283070150000b0000000000000000000000000002";
        let bind08 = bind(
            &binding(declared(DeclaredKind::Read, DeclaredKind::Test)),
            1,
        );
        assert_eq!(hex_of(&bind08), format!("{head}{read}{test}"), "BIND-08");
        let bind09 = bind(
            &binding(declared(DeclaredKind::Test, DeclaredKind::Read)),
            1,
        );
        assert_eq!(
            hex_of(&bind09),
            format!(
                "{head}{}{}",
                read.replacen("8201", "8202", 1),
                test.replacen("8202", "8201", 1)
            ),
            "BIND-09"
        );
        let qry02 = query(
            &Query {
                receiver: oid("000a0000000000000000000000000001"),
                receiver_timeline: Some(1),
                selector: "count".into(),
                args: Vec::new(),
                declared: Some(vec![Declared {
                    kind: DeclaredKind::Read,
                    oid: oid("000b0000000000000000000000000001"),
                    timeline: 1,
                    revision: None,
                }]),
            },
            1,
        );
        assert_eq!(
            hex_of(&qry02),
            "850c83070150000a0000000000000000000000000001820145636f756e748081820183070150000b\
             0000000000000000000000000001",
            "QRY-02"
        );
    }
}
