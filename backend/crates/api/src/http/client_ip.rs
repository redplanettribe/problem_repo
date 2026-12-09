//! The client's address behind trusted proxies (ADR 0003).
//!
//! In the production container Rust's TCP peer is always Node on loopback, so the peer address
//! says nothing about the visitor. `X-Forwarded-For` does, but anyone can send it, so it is read
//! only through proxies on the trusted list: walking the header from the right, the first
//! address not on the list is the client. The list is loopback by default; when the two
//! processes are split, the frontend's egress is added to it with `TRUSTED_PROXIES`.

use std::net::IpAddr;
use std::str::FromStr;
use std::sync::Arc;

/// The header proxies append the address they received a request from to.
pub const FORWARDED_FOR_HEADER: &str = "x-forwarded-for";

/// The proxies whose `X-Forwarded-For` is believed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedProxies(Arc<[IpNet]>);

impl TrustedProxies {
    /// Trusts no proxy: the TCP peer is always the client.
    pub fn none() -> Self {
        Self(Arc::new([]))
    }

    /// Loopback only: Node in the same container (ADR 0003). The default.
    pub fn loopback() -> Self {
        Self(Arc::new([
            IpNet::new(IpAddr::from([127, 0, 0, 0]), 8),
            IpNet::new(IpAddr::from([0, 0, 0, 0, 0, 0, 0, 1]), 128),
        ]))
    }

    fn contains(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        self.0.iter().any(|net| net.contains(ip))
    }

    /// The client's address for a request from `peer` carrying the `X-Forwarded-For` values
    /// `forwarded_for`, in header order (a request may carry the header more than once).
    pub fn client_ip<'a>(
        &self,
        peer: IpAddr,
        forwarded_for: impl IntoIterator<Item = &'a str>,
    ) -> IpAddr {
        let mut client = peer;
        if !self.contains(client) {
            return client;
        }
        let hops: Vec<&str> = forwarded_for
            .into_iter()
            .flat_map(|value| value.split(','))
            .map(str::trim)
            .collect();
        for hop in hops.into_iter().rev() {
            // A hop that is not an address cannot be followed further; the trusted proxy that
            // appended it is the last address known.
            let Ok(hop) = hop.parse::<IpAddr>() else {
                break;
            };
            client = hop;
            if !self.contains(hop) {
                break;
            }
        }
        client
    }
}

impl Default for TrustedProxies {
    fn default() -> Self {
        Self::loopback()
    }
}

#[derive(Debug, thiserror::Error)]
#[error("`{0}` is not an IP address or CIDR range")]
pub struct InvalidTrustedProxy(String);

impl FromStr for TrustedProxies {
    type Err = InvalidTrustedProxy;

    /// A comma-separated list of addresses and CIDR ranges, such as `127.0.0.1/8,::1,10.0.0.5`.
    /// An empty list trusts no proxy.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| {
                entry
                    .parse()
                    .map_err(|()| InvalidTrustedProxy(entry.to_owned()))
            })
            .collect::<Result<Vec<IpNet>, _>>()
            .map(|nets| Self(nets.into()))
    }
}

/// An address range in CIDR notation; a bare address is a range of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IpNet {
    network: IpAddr,
    prefix: u8,
}

impl IpNet {
    fn new(addr: IpAddr, prefix: u8) -> Self {
        Self {
            network: mask(addr, prefix),
            prefix,
        }
    }

    fn contains(&self, ip: IpAddr) -> bool {
        self.network.is_ipv4() == ip.is_ipv4() && mask(ip, self.prefix) == self.network
    }
}

/// `addr` with every bit past the first `prefix` cleared.
fn mask(addr: IpAddr, prefix: u8) -> IpAddr {
    match addr {
        IpAddr::V4(v4) => {
            let bits = u32::from(v4);
            let mask = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
            IpAddr::from((bits & mask).to_be_bytes())
        }
        IpAddr::V6(v6) => {
            let bits = u128::from(v6);
            let mask = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
            IpAddr::from((bits & mask).to_be_bytes())
        }
    }
}

impl FromStr for IpNet {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (addr, prefix) = match value.split_once('/') {
            Some((addr, prefix)) => (addr, Some(prefix)),
            None => (value, None),
        };
        let addr: IpAddr = addr.parse().map_err(|_| ())?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(prefix) => prefix.parse::<u8>().map_err(|_| ())?,
            None => max,
        };
        if prefix > max {
            return Err(());
        }
        Ok(Self::new(addr.to_canonical(), prefix))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn ip(value: &str) -> IpAddr {
        value.parse().unwrap()
    }

    #[test]
    fn an_untrusted_peer_is_the_client_whatever_it_forwards() {
        let client = TrustedProxies::loopback().client_ip(ip("203.0.113.7"), ["198.51.100.1"]);
        assert_eq!(client, ip("203.0.113.7"));
    }

    #[test]
    fn a_trusted_peer_without_the_header_is_the_client() {
        let client = TrustedProxies::loopback().client_ip(ip("127.0.0.1"), []);
        assert_eq!(client, ip("127.0.0.1"));
    }

    #[test]
    fn behind_a_trusted_peer_the_rightmost_untrusted_hop_is_the_client() {
        // The leftmost hop is whatever the visitor claimed; only the right end is vouched for.
        let client = TrustedProxies::loopback()
            .client_ip(ip("127.0.0.1"), ["10.9.9.9, 198.51.100.1, 127.0.0.2"]);
        assert_eq!(client, ip("198.51.100.1"));
    }

    #[test]
    fn repeated_headers_read_as_one_list_in_order() {
        let client =
            TrustedProxies::loopback().client_ip(ip("::1"), ["198.51.100.1", "203.0.113.7"]);
        assert_eq!(client, ip("203.0.113.7"));
    }

    #[test]
    fn a_hop_that_is_not_an_address_stops_at_the_last_known_one() {
        let client = TrustedProxies::loopback().client_ip(ip("127.0.0.1"), ["unknown, 127.0.0.3"]);
        assert_eq!(client, ip("127.0.0.3"));
    }

    #[test]
    fn configured_ranges_extend_the_trust() {
        let trusted: TrustedProxies = "127.0.0.1/8, 10.0.0.0/8, 2001:db8::/32".parse().unwrap();
        let client = trusted.client_ip(ip("2001:db8::5"), ["203.0.113.7, 10.1.2.3"]);
        assert_eq!(client, ip("203.0.113.7"));
    }

    #[test]
    fn ipv4_mapped_peers_match_ipv4_ranges() {
        let client = TrustedProxies::loopback().client_ip(ip("::ffff:127.0.0.1"), ["203.0.113.7"]);
        assert_eq!(client, ip("203.0.113.7"));
    }

    #[test]
    fn an_empty_list_trusts_no_proxy() {
        let trusted: TrustedProxies = "".parse().unwrap();
        assert_eq!(trusted, TrustedProxies::none());
        assert_eq!(
            trusted.client_ip(ip("127.0.0.1"), ["203.0.113.7"]),
            ip("127.0.0.1")
        );
    }

    #[test]
    fn invalid_entries_are_rejected() {
        for value in ["nope", "10.0.0.0/33", "::1/129", "10.0.0.0/x"] {
            assert!(value.parse::<TrustedProxies>().is_err(), "{value}");
        }
    }
}
