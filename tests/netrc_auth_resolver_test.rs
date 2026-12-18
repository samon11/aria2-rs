// Migrated from aria2 test/NetrcAuthResolverTest.cc

use aria2_rs::auth_config_factory::{Authenticator, DefaultAuthenticator, Netrc};
use aria2_rs::netrc_auth_resolver::NetrcAuthResolver;

fn setup() -> (NetrcAuthResolver, Netrc) {
    let mut netrc = Netrc::new();
    netrc.add_authenticator(Box::new(Authenticator::new(
        "localhost",
        "name",
        "passwd",
        "account",
    )));
    netrc.add_authenticator(Box::new(DefaultAuthenticator::new(
        "default",
        "defaultpasswd",
        "defaultaccount",
    )));

    let mut resolver = NetrcAuthResolver::new();
    resolver.set_netrc(Some(netrc.clone()));
    resolver.set_default_cred("foo", "bar");
    (resolver, netrc)
}

#[test]
fn test_resolve_auth_config_without_user_defined() {
    let (mut resolver, _netrc) = setup();
    let auth_config = resolver.resolve_auth_config("localhost").unwrap();
    assert_eq!(auth_config.get_auth_text(), "name:passwd");

    let auth_config = resolver.resolve_auth_config("mymachine").unwrap();
    assert_eq!(auth_config.get_auth_text(), "default:defaultpasswd");

    resolver.set_netrc(None);
    let auth_config = resolver.resolve_auth_config("localhost").unwrap();
    assert_eq!(auth_config.get_auth_text(), "foo:bar");
}

#[test]
fn test_resolve_auth_config_with_user_defined() {
    let (mut resolver, _netrc) = setup();
    resolver.set_user_defined_cred("myname", "mypasswd");
    let auth_config = resolver.resolve_auth_config("localhost").unwrap();
    assert_eq!(auth_config.get_auth_text(), "myname:mypasswd");

    let auth_config = resolver.resolve_auth_config("mymachine").unwrap();
    assert_eq!(auth_config.get_auth_text(), "myname:mypasswd");

    resolver.set_netrc(None);
    let auth_config = resolver.resolve_auth_config("mymachine").unwrap();
    assert_eq!(auth_config.get_auth_text(), "myname:mypasswd");
}

#[test]
fn test_resolve_auth_config_ignore_default() {
    let (mut resolver, _netrc) = setup();
    resolver.ignore_default();
    let auth_config = resolver.resolve_auth_config("mirror").unwrap();
    assert_eq!(auth_config.get_auth_text(), "foo:bar");

    resolver.use_default();
    let auth_config = resolver.resolve_auth_config("mirror").unwrap();
    assert_eq!(auth_config.get_auth_text(), "default:defaultpasswd");
}
