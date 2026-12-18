// Migrated from aria2 SocketCoreTest.cc

use std::net::{Ipv4Addr, Ipv6Addr};

use aria2_rs::socket_core::net;
use aria2_rs::socket_core::{
    inet_ntop, inet_pton, AddressFamily, SocketCore, NI_MAXHOST,
};

/// Extracts the NUL-terminated string from a C-style buffer, mirroring
/// `std::string(dest)` in the C++ test.
fn dest_string(dest: &[u8]) -> String {
    let end = dest.iter().position(|&b| b == 0).unwrap_or(dest.len());
    String::from_utf8_lossy(&dest[..end]).into_owned()
}

#[test]
fn test_write_and_read_datagram() {
    let mut s = SocketCore::new_datagram();
    s.bind(0).unwrap();
    let mut c = SocketCore::new_datagram();
    c.bind(0).unwrap();

    let remote_endpoint = s.get_addr_info().unwrap();

    let message1 = "hello world.";
    c.write_data_to(message1.as_bytes(), "localhost", remote_endpoint.port)
        .unwrap();
    let message2 = "chocolate coated pie";
    c.write_data_to(message2.as_bytes(), "localhost", remote_endpoint.port)
        .unwrap();

    // First datagram; the C++ test skips asserting the sender address
    // because the IP may vary.
    let (data, _from) = s.read_data_from(100).unwrap();
    assert_eq!(data.as_slice(), message1.as_bytes());

    // Second datagram.
    let (data, _from) = s.read_data_from(100).unwrap();
    assert_eq!(data.as_slice(), message2.as_bytes());

    // In C++ any Exception is caught and turned into CPPUNIT_FAIL;
    // the Rust port propagates the Result error instead (unwrapping above).
}

#[test]
fn test_get_socket_error() {
    let mut s = SocketCore::new();
    s.bind(0).unwrap();
    // There is no error at this point.
    assert_eq!(s.get_socket_error().unwrap(), "");
}

#[test]
fn test_inet_ntop() {
    // IPv4
    let s = "192.168.0.1";
    let addr = s.parse::<Ipv4Addr>().unwrap();
    let mut dest = [0u8; NI_MAXHOST];
    assert_eq!(inet_ntop(AddressFamily::Inet, &addr.octets(), &mut dest), 0);
    assert_eq!(dest_string(&dest), s);

    // IPv6
    let s = "2001:db8::2:1";
    let addr = s.parse::<Ipv6Addr>().unwrap();
    let mut dest = [0u8; NI_MAXHOST];
    assert_eq!(inet_ntop(AddressFamily::Inet6, &addr.octets(), &mut dest), 0);
    assert_eq!(dest_string(&dest), s);
}

#[test]
fn test_inet_pton() {
    // IPv4: net::get_bin_addr and inet_pton agree, 4 bytes.
    let ipaddr = "192.168.0.1";
    let mut ans = [0u8; 16];
    assert_eq!(net::get_bin_addr(&mut ans, ipaddr), 4);
    let mut dest = [0u8; 16];
    assert_eq!(inet_pton(AddressFamily::Inet, ipaddr, &mut dest), 0);
    assert_eq!(&ans[..4], &dest[..4]);

    // IPv6: 16 bytes.
    let ipaddr = "2001:db8::2:1";
    assert_eq!(net::get_bin_addr(&mut ans, ipaddr), 16);
    assert_eq!(inet_pton(AddressFamily::Inet6, ipaddr, &mut dest), 0);
    assert_eq!(&ans[..16], &dest[..16]);

    // Host names are rejected.
    assert_eq!(inet_pton(AddressFamily::Inet, "localhost", &mut dest), -1);
    assert_eq!(inet_pton(AddressFamily::Inet6, "localhost", &mut dest), -1);
}

#[test]
fn test_get_bin_addr() {
    let mut dest = [0u8; 16];

    // IPv4
    let ans1 = [192u8, 168, 0, 1];
    assert_eq!(net::get_bin_addr(&mut dest, "192.168.0.1"), 4);
    assert_eq!(&dest[..4], &ans1[..]);

    // IPv6
    let ans2 = [
        0x20u8, 0x01, 0x0d, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x02, 0x00, 0x01,
    ];
    assert_eq!(net::get_bin_addr(&mut dest, "2001:db8::2:1"), 16);
    assert_eq!(&dest[..16], &ans2[..]);

    // Host name is not an address.
    assert_eq!(net::get_bin_addr(&mut dest, "localhost"), 0);
}

#[test]
fn test_verify_hostname() {
    // 1. No dnsNames, no ipAddrs, no commonName -> false
    {
        let dns_names: Vec<String> = Vec::new();
        let ip_addrs: Vec<Vec<u8>> = Vec::new();
        assert!(!net::verify_hostname("example.org", &dns_names, &ip_addrs, ""));
    }
    // 2. Only commonName is provided and matches hostname -> true
    {
        let dns_names: Vec<String> = Vec::new();
        let ip_addrs: Vec<Vec<u8>> = Vec::new();
        assert!(net::verify_hostname(
            "example.org",
            &dns_names,
            &ip_addrs,
            "example.org"
        ));
    }
    // 3. Match against dNSName in subjectAltName
    {
        let dns_names = vec!["foo".to_string(), "example.org".to_string()];
        let ip_addrs: Vec<Vec<u8>> = Vec::new();
        assert!(net::verify_hostname(
            "example.org",
            &dns_names,
            &ip_addrs,
            "exampleX.org"
        ));
    }
    // 4. If dNSName is provided, do not match with commonName
    {
        let dns_names = vec!["foo".to_string(), "exampleX.org".to_string()];
        let ip_addrs = vec![b"example.org".to_vec()];
        assert!(!net::verify_hostname(
            "example.org",
            &dns_names,
            &ip_addrs,
            "example.org"
        ));
    }
    // 5. IPAddress in dnsName does not match (treated as DNS name, not address)
    {
        let dns_names = vec!["192.168.0.1".to_string()];
        let ip_addrs: Vec<Vec<u8>> = Vec::new();
        assert!(!net::verify_hostname(
            "192.168.0.1",
            &dns_names,
            &ip_addrs,
            "example.org"
        ));
    }
    // 6. IPAddress string matches commonName
    {
        let dns_names: Vec<String> = Vec::new();
        let ip_addrs: Vec<Vec<u8>> = Vec::new();
        assert!(net::verify_hostname(
            "192.168.0.1",
            &dns_names,
            &ip_addrs,
            "192.168.0.1"
        ));
    }
    // 7. Match against iPAddress in subjectAltName
    {
        let dns_names: Vec<String> = Vec::new();
        let mut bin_addr = [0u8; 16];
        let len = net::get_bin_addr(&mut bin_addr, "192.168.0.1");
        let ip_addrs = vec![bin_addr[..len].to_vec()];
        assert!(net::verify_hostname(
            "192.168.0.1",
            &dns_names,
            &ip_addrs,
            "example.org"
        ));
    }
    // 8. Match against iPAddress (IPv6) in subjectAltName
    {
        let dns_names: Vec<String> = Vec::new();
        let mut bin_addr = [0u8; 16];
        let len = net::get_bin_addr(&mut bin_addr, "::1");
        let ip_addrs = vec![bin_addr[..len].to_vec()];
        assert!(net::verify_hostname("::1", &dns_names, &ip_addrs, "example.org"));
    }
    // 9. If iPAddress is provided, do not match with commonName
    {
        let dns_names: Vec<String> = Vec::new();
        let mut bin_addr = [0u8; 16];
        let len = net::get_bin_addr(&mut bin_addr, "192.168.0.2");
        let ip_addrs = vec![bin_addr[..len].to_vec()];
        assert!(!net::verify_hostname(
            "192.168.0.1",
            &dns_names,
            &ip_addrs,
            "192.168.0.1"
        ));
    }
}