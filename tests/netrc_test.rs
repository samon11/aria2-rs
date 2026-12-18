// Migrated from aria2-src/test/NetrcTest.cc
//
// Target library API (expected in aria2_rs::netrc):
//   Netrc with new, add_authenticator, find_authenticator, parse,
//   get_authenticators; Authenticator (machine, login, password, account)
//   and DefaultAuthenticator (login, password, account) sharing a common
//   trait with get_machine, get_login, get_password, get_account.

use aria2_rs::netrc::{Authenticator, DefaultAuthenticator, Netrc};

fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

#[test]
fn test_find_authenticator() {
    let mut netrc = Netrc::new();
    netrc.add_authenticator(Box::new(Authenticator::new(
        "host1",
        "tujikawa",
        "tujikawapasswd",
        "tujikawaaccount",
    )));
    netrc.add_authenticator(Box::new(Authenticator::new(
        "host2",
        "aria2",
        "aria2password",
        "aria2account",
    )));
    netrc.add_authenticator(Box::new(Authenticator::new(
        ".my.domain",
        "dmname",
        "dmpass",
        "dmaccount",
    )));
    netrc.add_authenticator(Box::new(DefaultAuthenticator::new(
        "default",
        "defaultpassword",
        "defaultaccount",
    )));

    let aria2auth = netrc.find_authenticator("host2").unwrap();
    assert_eq!(aria2auth.get_login(), "aria2");
    assert_eq!(aria2auth.get_password(), "aria2password");
    assert_eq!(aria2auth.get_account(), "aria2account");

    let defaultauth = netrc.find_authenticator("host3").unwrap();
    assert_eq!(defaultauth.get_login(), "default");
    assert_eq!(defaultauth.get_password(), "defaultpassword");
    assert_eq!(defaultauth.get_account(), "defaultaccount");

    let domain_match_auth = netrc.find_authenticator("host3.my.domain").unwrap();
    assert_eq!(domain_match_auth.get_login(), "dmname");

    let domain_match_auth2 = netrc.find_authenticator("my.domain").unwrap();
    assert_eq!(domain_match_auth2.get_login(), "default");
}

#[test]
fn test_parse() {
    let mut netrc = Netrc::new();
    netrc.parse(&test_dir("sample.netrc")).unwrap();
    let authenticators = netrc.get_authenticators();
    assert_eq!(authenticators.len(), 3);

    let tujikawaauth = &authenticators[0];
    assert_eq!(tujikawaauth.get_machine(), "host1");
    assert_eq!(tujikawaauth.get_login(), "tujikawa");
    assert_eq!(tujikawaauth.get_password(), "tujikawapassword");
    assert_eq!(tujikawaauth.get_account(), "tujikawaaccount");

    let aria2auth = &authenticators[1];
    assert_eq!(aria2auth.get_machine(), "host2");
    assert_eq!(aria2auth.get_login(), "aria2");
    assert_eq!(aria2auth.get_password(), "aria2password");
    assert_eq!(aria2auth.get_account(), "aria2account");

    let defaultauth = &authenticators[2];
    assert_eq!(defaultauth.get_login(), "anonymous");
    assert_eq!(defaultauth.get_password(), "ARIA2@USER");
    assert_eq!(defaultauth.get_account(), "ARIA2@ACCT");
}

#[test]
fn test_parse_file_not_found() {
    let mut netrc = Netrc::new();
    assert!(netrc.parse("").is_err());
}

#[test]
fn test_parse_emptyfile() {
    let mut netrc = Netrc::new();
    netrc.parse(&test_dir("emptyfile")).unwrap();
    assert_eq!(netrc.get_authenticators().len(), 0);
}

#[test]
fn test_parse_malformed_netrc() {
    let mut netrc = Netrc::new();
    assert!(netrc.parse(&test_dir("malformed.netrc")).is_err());
}