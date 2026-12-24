//! Addresses beyond loopback (ADR-008's amendment of slice tessera-network, on the branch TESSERA;
//! its decision T70): how one is written, and which of them a host grants its image.
//!
//! **Written.** An address is a literal IPv4 or IPv6 address, an address with a port that and the
//! port behind a colon, the IPv6 address in brackets: `192.0.2.7:7411`, `[2001:db8::7]:7411`. No
//! name is resolved: a name says who answers it today, and the grant is to say where the bytes go.
//! No address that stands for several is taken — the unspecified one, a multicast group, the
//! broadcast address —, and none whose meaning needs more than the address: with a zone index, or
//! an IPv4 address mapped into IPv6, which would be a second address for one place. Two spellings
//! of one address are one, since the address is compared and not the text.
//!
//! **Granted.** [`Reach`] holds the addresses a host names when its process starts (`manytalk run
//! --listen`, `--connect`). The pool refuses every other address beyond loopback itself, before
//! it binds or sends anything ([`ServicePool::grant`](crate::ServicePool::grant)).

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// The addresses, each with its port, that a host grants its image beyond loopback, and the
/// loopback ones besides those of the image's own listeners that it may connect to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// Where the image may listen.
    pub listen: BTreeSet<SocketAddr>,
    /// Where it may connect to.
    pub connect: BTreeSet<SocketAddr>,
}

/// The address and the port that `text` names, `192.0.2.7:7411` or `[2001:db8::7]:7411`; else why
/// it names none, as one sentence.
pub fn parse_endpoint(text: &str) -> Result<SocketAddr, String> {
    let refused = |why: &str| Err(format!("`{text}` {why}"));
    let (address, port) = if let Some(rest) = text.strip_prefix('[') {
        let Some((address, port)) = rest.split_once(']') else {
            return refused("has no `]` behind its IPv6 address");
        };
        if !address.is_empty() && !address.contains(':') {
            return refused("has something other than an IPv6 address in brackets");
        }
        (address, port.strip_prefix(':'))
    } else {
        match text.rsplit_once(':') {
            Some((address, _)) if address.contains(':') => {
                return refused("has an IPv6 address without brackets ([2001:db8::7]:7411)");
            }
            Some((address, port)) => (address, Some(port)),
            None => (text, None),
        }
    };
    if address.is_empty() {
        return refused("names no address");
    }
    let address = parse_address(address)?;
    match port {
        None | Some("") => refused("names no port"),
        Some(port) => match parse_port(port) {
            Some(port) => Ok(SocketAddr::new(address, port)),
            None => refused("has no port number from 1 to 65535"),
        },
    }
}

/// The address that `text` names, without brackets and without a port; else why it names none that
/// one machine has, as one sentence.
pub fn parse_address(text: &str) -> Result<IpAddr, String> {
    let refused = |why: &str| Err(format!("`{text}` {why}"));
    if text.contains('%') {
        return refused("has a zone index, which means something on one machine alone");
    }
    let address = if let Ok(address) = text.parse::<Ipv4Addr>() {
        IpAddr::V4(address)
    } else if let Ok(address) = text.parse::<Ipv6Addr>() {
        IpAddr::V6(address)
    } else {
        return refused("is no literal IPv4 or IPv6 address, and no name is resolved");
    };
    if address.is_unspecified() {
        return refused("stands for every address of the machine: name one");
    }
    if address.is_multicast() {
        return refused("is a multicast address, which no connection has");
    }
    match address {
        IpAddr::V4(Ipv4Addr::BROADCAST) => {
            refused("is the broadcast address, which no connection has")
        }
        IpAddr::V6(address) if address.to_ipv4_mapped().is_some() => {
            refused("is an IPv4 address mapped into IPv6: name the IPv4 address")
        }
        _ => Ok(address),
    }
}

/// A port from 1 to 65535 in digits alone.
fn parse_port(text: &str) -> Option<u16> {
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|port| *port != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_literal_and_two_spellings_are_one() {
        assert_eq!(
            parse_endpoint("192.0.2.7:7411").unwrap(),
            SocketAddr::from((Ipv4Addr::new(192, 0, 2, 7), 7411))
        );
        let one = parse_endpoint("[2001:db8::7]:7411").unwrap();
        assert_eq!(one.port(), 7411);
        for spelled in [
            "[2001:DB8::7]:7411",
            "[2001:db8:0:0:0:0:0:7]:7411",
            "[2001:0db8::0007]:07411",
            "[2001:db8::0.0.0.7]:7411",
        ] {
            assert_eq!(parse_endpoint(spelled).unwrap(), one, "{spelled}");
        }
        assert_ne!(parse_endpoint("[2001:db8::7]:7412").unwrap(), one);
        assert_ne!(parse_endpoint("[2001:db8::8]:7411").unwrap(), one);
        assert!(parse_endpoint("127.0.0.1:1").unwrap().ip().is_loopback());
        assert!(parse_endpoint("[::1]:65535").unwrap().ip().is_loopback());
        assert_eq!(parse_address("2001:db8::7").unwrap(), one.ip());
    }

    /// The case M1-01's list, each form refused in one sentence that says which it is.
    #[test]
    fn every_other_form_is_refused_in_one_sentence() {
        for (text, why) in [
            ("node-2:7411", "no literal"),
            ("localhost:7411", "no literal"),
            ("0.0.0.0:7411", "every address"),
            ("[::]:7411", "every address"),
            ("224.0.0.1:7411", "multicast"),
            ("[ff02::1]:7411", "multicast"),
            ("255.255.255.255:7411", "broadcast"),
            ("192.0.2.7:0", "no port number"),
            ("192.0.2.7:65536", "no port number"),
            ("192.0.2.7:-1", "no port number"),
            ("192.0.2.7:+80", "no port number"),
            ("192.0.2.7: 80", "no port number"),
            ("192.0.2.7:http", "no port number"),
            ("192.0.2.7:", "names no port"),
            ("192.0.2.7", "names no port"),
            ("[2001:db8::7]", "names no port"),
            ("[2001:db8::7]:", "names no port"),
            ("[2001:db8::7]7411", "names no port"),
            (":7411", "names no address"),
            ("[]:7411", "names no address"),
            ("", "names no address"),
            ("[fe80::1%5]:7411", "zone index"),
            ("[fe80::1%en0]:7411", "zone index"),
            ("[::ffff:192.0.2.7]:7411", "mapped"),
            ("[::ffff:7f00:1]:7411", "mapped"),
            ("2001:db8::7:7411", "without brackets"),
            ("[2001:db8::7:7411", "no `]`"),
            ("[192.0.2.7]:7411", "in brackets"),
            ("192.0.2:7411", "no literal"),
            ("192.0.02.7:7411", "no literal"),
            ("3221225991:7411", "no literal"),
            ("192.0.2.7 :7411", "no literal"),
            ("192.0.2.7/24:7411", "no literal"),
        ] {
            let refusal = parse_endpoint(text).unwrap_err();
            assert!(refusal.contains(why), "{text:?}: {refusal}");
            assert!(!refusal.contains('\n'), "{text:?}: {refusal}");
        }
    }
}
