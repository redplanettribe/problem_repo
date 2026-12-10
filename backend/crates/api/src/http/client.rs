//! The client a request comes from, as the login caps count it (ADR 0015).
//!
//! In the production container Rust's TCP peer is always Node on loopback, so the peer says
//! nothing about the visitor. Cloudflare names the visitor in `CF-Connecting-IP`, overwriting
//! whatever the visitor sent, but anyone who reaches Rust without passing through Node can send
//! the header too, so it is believed only from a loopback peer. `X-Forwarded-For` is never read:
//! Cloudflare appends to what the visitor sent, so its left-hand entries are forgeable.

use std::fmt;
use std::net::IpAddr;

use axum::http::HeaderMap;

/// The header Cloudflare sets to the address the visitor connected from.
const CF_CONNECTING_IP: &str = "cf-connecting-ip";

/// How many leading bits of an IPv6 address name the client. A visitor is usually handed a whole
/// /64 and can pick any address in it, so a cap counted per address would never be reached.
const IPV6_PREFIX_LEN: u32 = 64;

/// Who a request comes from: an IPv4 address, or the /64 of an IPv6 address.
///
/// Its `Display` form (`203.0.113.7`, `2001:db8:1:2::/64`) is what the request log records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Client(IpAddr);

impl Client {
    /// The client of a request from the socket peer `peer` carrying `headers`.
    pub fn resolve(peer: IpAddr, headers: &HeaderMap) -> Self {
        let peer = peer.to_canonical();
        let address = if peer.is_loopback() {
            connecting_ip(headers).unwrap_or(peer)
        } else {
            peer
        };
        Self(network_of(address))
    }
}

/// An IPv4 address as it is; an IPv6 address with every bit past its /64 cleared.
fn network_of(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V4(_) => address,
        IpAddr::V6(v6) => {
            let network = u128::from(v6) & (u128::MAX << (128 - IPV6_PREFIX_LEN));
            IpAddr::from(network.to_be_bytes())
        }
    }
}

impl fmt::Display for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            IpAddr::V4(address) => address.fmt(f),
            IpAddr::V6(network) => write!(f, "{network}/{IPV6_PREFIX_LEN}"),
        }
    }
}

/// The address in `CF-Connecting-IP`. Cloudflare sends the header exactly once, so a request
/// carrying it twice, or carrying something that is not an address, did not get it from
/// Cloudflare and names no one.
fn connecting_ip(headers: &HeaderMap) -> Option<IpAddr> {
    let mut values = headers.get_all(CF_CONNECTING_IP).iter();
    let value = values.next()?;
    if values.next().is_some() {
        return None;
    }
    let address: IpAddr = value.to_str().ok()?.trim().parse().ok()?;
    Some(address.to_canonical())
}
