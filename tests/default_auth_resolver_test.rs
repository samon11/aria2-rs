// Migrated from aria2 test/DefaultAuthResolverTest.cc

use aria2_rs::default_auth_resolver::DefaultAuthResolver;

#[test]
fn test_resolve_auth_config_without_user_defined() {
    let mut resolver = DefaultAuthResolver::new();
    resolver.set_default_cred("foo", "bar");
    let auth_config = resolver.resolve_auth_config("localhost").unwrap();
    assert_eq!(auth_config.get_auth_text(), "foo:bar");
}

#[test]
fn test_resolve_auth_config_with_user_defined() {
    let mut resolver = DefaultAuthResolver::new();
    resolver.set_default_cred("foo", "bar");
    resolver.set_user_defined_cred("myname", "mypasswd");
    let auth_config = resolver.resolve_auth_config("localhost").unwrap();
    assert_eq!(auth_config.get_auth_text(), "myname:mypasswd");
}
