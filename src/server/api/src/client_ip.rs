// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The client's address. Behind a reverse proxy the TCP peer is the proxy, so
//! when the peer is a trusted proxy the address comes from `X-Forwarded-For`:
//! its right-most entry that is not itself a trusted proxy. Entries further
//! left were written by whoever sent the request and are never believed. A
//! peer that is not trusted is the client, whatever the header says.

use std::{
    fmt,
    net::{IpAddr, SocketAddr},
    str::FromStr,
};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::HeaderMap,
    middleware::Next,
    response::Response,
};

use crate::AppState;

/// One trusted address, or a CIDR range of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    addr: IpAddr,
    prefix: u8,
}

impl Network {
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, canonical(ip)) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                let mask = u32::MAX
                    .checked_shl(32 - u32::from(self.prefix))
                    .unwrap_or(0);
                u32::from(net) & mask == u32::from(ip) & mask
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                let mask = u128::MAX
                    .checked_shl(128 - u32::from(self.prefix))
                    .unwrap_or(0);
                u128::from(net) & mask == u128::from(ip) & mask
            }
            _ => false,
        }
    }
}

/// IPv4 addresses mapped into IPv6 (`::ffff:a.b.c.d`), as a dual-stack
/// listener reports them, compare as IPv4.
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

/// A trusted proxy entry that does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidNetwork(pub String);

impl fmt::Display for InvalidNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "'{}' is not an address or a CIDR range such as 10.0.0.0/8",
            self.0
        )
    }
}

impl std::error::Error for InvalidNetwork {}

impl FromStr for Network {
    type Err = InvalidNetwork;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || InvalidNetwork(s.to_owned());
        let (addr, prefix) = match s.trim().split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (s.trim(), None),
        };
        let addr = canonical(addr.parse::<IpAddr>().map_err(|_| bad())?);
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) => p.parse::<u8>().ok().filter(|p| *p <= max).ok_or_else(bad)?,
            None => max,
        };
        Ok(Self { addr, prefix })
    }
}

/// The reverse proxies whose `X-Forwarded-For` is believed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedProxies(Vec<Network>);

impl Default for TrustedProxies {
    /// A proxy on the same machine: `127.0.0.1` and `::1`.
    fn default() -> Self {
        Self::parse(["127.0.0.1", "::1"]).unwrap_or_else(|_| Self(Vec::new()))
    }
}

impl TrustedProxies {
    pub fn parse<I, S>(entries: I) -> Result<Self, InvalidNetwork>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        entries
            .into_iter()
            .map(|e| e.as_ref().parse())
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Trusts nobody: the peer is always the client.
    pub fn none() -> Self {
        Self(Vec::new())
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        self.0.iter().any(|n| n.contains(ip))
    }

    /// The client of a request from `peer` carrying `headers`.
    pub fn client(&self, peer: Option<IpAddr>, headers: &HeaderMap) -> Option<IpAddr> {
        let peer = peer.map(canonical)?;
        if !self.contains(peer) {
            return Some(peer);
        }
        let entries: Vec<&str> = headers
            .get_all("x-forwarded-for")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .collect();
        entries
            .iter()
            .rev()
            .filter_map(|e| parse_entry(e))
            .find(|ip| !self.contains(*ip))
            .or(Some(peer))
    }
}

/// An `X-Forwarded-For` entry: an address, possibly with a port
/// (`192.0.2.1:443`, `[2001:db8::1]:443`). Anything else is skipped.
fn parse_entry(entry: &str) -> Option<IpAddr> {
    let entry = entry.trim();
    entry
        .parse::<IpAddr>()
        .ok()
        .or_else(|| entry.parse::<SocketAddr>().ok().map(|s| s.ip()))
        .map(canonical)
}

/// The resolved client address, put in the request once by [`resolve`].
#[derive(Debug, Clone, Copy)]
pub struct ClientAddr(pub Option<IpAddr>);

/// Middleware over every API route: works out the client address once, for
/// [`crate::session::ClientIp`] to read.
pub async fn resolve(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    let client = state.trusted_proxies.client(peer, req.headers());
    req.extensions_mut().insert(ClientAddr(client));
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn xff(values: &[&'static str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append("x-forwarded-for", HeaderValue::from_static(v));
        }
        h
    }

    #[test]
    fn networks_parse_and_match() {
        let n: Network = "10.0.0.0/8".parse().unwrap();
        assert!(n.contains(ip("10.255.0.1")));
        assert!(!n.contains(ip("11.0.0.1")));
        let one: Network = "192.0.2.7".parse().unwrap();
        assert!(one.contains(ip("192.0.2.7")));
        assert!(!one.contains(ip("192.0.2.8")));
        let v6: Network = "2001:db8::/32".parse().unwrap();
        assert!(v6.contains(ip("2001:db8:1::5")));
        assert!(!v6.contains(ip("2001:db9::5")));
        assert!(!v6.contains(ip("10.0.0.1")));
        // A mapped IPv4 address is that IPv4 address.
        assert!(n.contains(ip("::ffff:10.1.2.3")));
        let all: Network = "0.0.0.0/0".parse().unwrap();
        assert!(all.contains(ip("203.0.113.9")));
        for bad in [
            "",
            "10.0.0.0/33",
            "::/129",
            "proxy",
            "10.0.0.0/x",
            "10.0.0/8",
        ] {
            assert!(bad.parse::<Network>().is_err(), "{bad}");
        }
        assert!(TrustedProxies::parse(["127.0.0.1", "nope"]).is_err());
    }

    #[test]
    fn right_most_untrusted_ipv4() {
        let t = TrustedProxies::parse(["127.0.0.1", "10.0.0.0/8"]).unwrap();
        // Through the local proxy: the address it appended.
        assert_eq!(
            t.client(Some(ip("127.0.0.1")), &xff(&["203.0.113.5"])),
            Some(ip("203.0.113.5"))
        );
        // A client-supplied entry on the left is not believed, and inner
        // proxies on the right are passed over.
        assert_eq!(
            t.client(
                Some(ip("127.0.0.1")),
                &xff(&["198.51.100.1, 203.0.113.5, 10.1.1.1"])
            ),
            Some(ip("203.0.113.5"))
        );
        // Several headers read as one list, in order.
        assert_eq!(
            t.client(
                Some(ip("10.0.0.2")),
                &xff(&["198.51.100.1", "203.0.113.6, 10.0.0.3"])
            ),
            Some(ip("203.0.113.6"))
        );
        // Malformed entries are skipped; ports are allowed.
        assert_eq!(
            t.client(
                Some(ip("127.0.0.1")),
                &xff(&["203.0.113.7:4711, unknown, , 10.0.0.9"])
            ),
            Some(ip("203.0.113.7"))
        );
        // Nothing but proxies, or no header: the peer.
        assert_eq!(
            t.client(Some(ip("127.0.0.1")), &xff(&["10.0.0.1"])),
            Some(ip("127.0.0.1"))
        );
        assert_eq!(
            t.client(Some(ip("127.0.0.1")), &HeaderMap::new()),
            Some(ip("127.0.0.1"))
        );
    }

    #[test]
    fn right_most_untrusted_ipv6() {
        let t = TrustedProxies::parse(["::1", "fd00::/8"]).unwrap();
        assert_eq!(
            t.client(
                Some(ip("::1")),
                &xff(&["2001:db8::66, 2001:db8::77, fd12::1"])
            ),
            Some(ip("2001:db8::77"))
        );
        assert_eq!(
            t.client(Some(ip("fd00::5")), &xff(&["[2001:db8::88]:443"])),
            Some(ip("2001:db8::88"))
        );
        // An IPv4 client through an IPv6 proxy.
        assert_eq!(
            t.client(Some(ip("::1")), &xff(&["192.0.2.44"])),
            Some(ip("192.0.2.44"))
        );
    }

    #[test]
    fn untrusted_peers_are_the_client() {
        let t = TrustedProxies::default();
        assert_eq!(
            t.client(Some(ip("203.0.113.9")), &xff(&["127.0.0.1"])),
            Some(ip("203.0.113.9"))
        );
        assert_eq!(
            t.client(Some(ip("192.0.2.1")), &xff(&["198.51.100.1"])),
            Some(ip("192.0.2.1"))
        );
        assert_eq!(t.client(None, &xff(&["198.51.100.1"])), None);
        // Trusting nobody ignores the header even from loopback.
        assert_eq!(
            TrustedProxies::none().client(Some(ip("127.0.0.1")), &xff(&["198.51.100.1"])),
            Some(ip("127.0.0.1"))
        );
        // A mapped loopback peer is the trusted loopback.
        assert_eq!(
            t.client(Some(ip("::ffff:127.0.0.1")), &xff(&["198.51.100.2"])),
            Some(ip("198.51.100.2"))
        );
    }
}
