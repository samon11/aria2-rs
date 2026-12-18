// Migrated from aria2 test/AuthConfigFactoryTest.cc

use aria2_rs::auth_config_factory::{
    Authenticator, AuthConfigFactory, BasicCred, DefaultAuthenticator, Netrc, Request,
};
use aria2_rs::option::{
    Options, PREF_FTP_PASSWD, PREF_FTP_USER, PREF_HTTP_AUTH_CHALLENGE, PREF_HTTP_PASSWD,
    PREF_HTTP_USER, PREF_NO_NETRC, A2_V_FALSE, A2_V_TRUE,
};

#[test]
fn test_create_auth_config_http() {
    let mut req = Request::new();
    req.set_uri("http://localhost/download/aria2-1.0.0.tar.bz2");

    let mut option = Options::new();
    option.put(PREF_NO_NETRC, A2_V_FALSE);
    option.put(PREF_HTTP_AUTH_CHALLENGE, A2_V_TRUE);

    let mut factory = AuthConfigFactory::new();

    // without auth info
    assert!(factory.create_auth_config(&req, &option).is_none());

    // with Netrc
    let mut netrc = Netrc::new();
    netrc.add_authenticator(Box::new(Authenticator::new(
        "localhost",
        "localhostuser",
        "localhostpass",
        "localhostacct",
    )));
    netrc.add_authenticator(Box::new(DefaultAuthenticator::new(
        "default",
        "defaultpassword",
        "defaultaccount",
    )));
    factory.set_netrc(netrc);

    // not activated
    assert!(factory.create_auth_config(&req, &option).is_none());

    assert!(factory.activate_basic_cred("localhost", 80, "/", &option));

    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "localhostuser:localhostpass"
    );

    // See default token in netrc is ignored.
    req.set_uri("http://mirror/");

    assert!(!factory.activate_basic_cred("mirror", 80, "/", &option));

    assert!(factory.create_auth_config(&req, &option).is_none());

    // with Netrc + user defined
    option.put(PREF_HTTP_USER, "userDefinedUser");
    option.put(PREF_HTTP_PASSWD, "userDefinedPassword");

    assert!(factory.create_auth_config(&req, &option).is_none());

    assert!(factory.activate_basic_cred("mirror", 80, "/", &option));

    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "userDefinedUser:userDefinedPassword"
    );

    // username and password in URI
    req.set_uri("http://aria2user:aria2password@localhost/download/aria2-1.0.0.tar.bz2");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "aria2user:aria2password"
    );
}

#[test]
fn test_create_auth_config_http_no_challenge() {
    let mut req = Request::new();
    req.set_uri("http://localhost/download/aria2-1.0.0.tar.bz2");

    let mut option = Options::new();
    option.put(PREF_NO_NETRC, A2_V_FALSE);

    let mut factory = AuthConfigFactory::new();

    // without auth info
    assert!(factory.create_auth_config(&req, &option).is_none());

    // with Netrc
    let mut netrc = Netrc::new();
    netrc.add_authenticator(Box::new(Authenticator::new(
        "localhost",
        "localhostuser",
        "localhostpass",
        "localhostacct",
    )));
    netrc.add_authenticator(Box::new(DefaultAuthenticator::new(
        "default",
        "defaultpassword",
        "defaultaccount",
    )));
    factory.set_netrc(netrc);

    // not activated, but without the challenge requirement the netrc entry
    // is used directly
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "localhostuser:localhostpass"
    );

    // See default token in netrc is ignored.
    req.set_uri("http://mirror/");

    assert!(factory.create_auth_config(&req, &option).is_none());

    // with Netrc + user defined
    option.put(PREF_HTTP_USER, "userDefinedUser");
    option.put(PREF_HTTP_PASSWD, "userDefinedPassword");

    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "userDefinedUser:userDefinedPassword"
    );

    // username and password in URI
    req.set_uri("http://aria2user:aria2password@localhost/download/aria2-1.0.0.tar.bz2");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "aria2user:aria2password"
    );
}

#[test]
fn test_create_auth_config_ftp() {
    let mut req = Request::new();
    req.set_uri("ftp://localhost/download/aria2-1.0.0.tar.bz2");

    let mut option = Options::new();
    option.put(PREF_NO_NETRC, A2_V_FALSE);

    let mut factory = AuthConfigFactory::new();

    // without auth info
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "anonymous:ARIA2USER@"
    );

    // with Netrc
    let mut netrc = Netrc::new();
    netrc.add_authenticator(Box::new(DefaultAuthenticator::new(
        "default",
        "defaultpassword",
        "defaultaccount",
    )));
    factory.set_netrc(netrc);
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "default:defaultpassword"
    );

    // disable Netrc
    option.put(PREF_NO_NETRC, A2_V_TRUE);
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "anonymous:ARIA2USER@"
    );

    // with Netrc + user defined
    option.put(PREF_NO_NETRC, A2_V_FALSE);
    option.put(PREF_FTP_USER, "userDefinedUser");
    option.put(PREF_FTP_PASSWD, "userDefinedPassword");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "userDefinedUser:userDefinedPassword"
    );

    // username and password in URI
    req.set_uri("ftp://aria2user:aria2password@localhost/download/aria2-1.0.0.tar.bz2");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "aria2user:aria2password"
    );

    // username in URI, but no password. We have DefaultAuthenticator
    // but username is not aria2user
    req.set_uri("ftp://aria2user@localhost/download/aria2-1.0.0.tar.bz2");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "aria2user:userDefinedPassword"
    );

    // Recreate netrc with entry for user aria2user
    let mut netrc = Netrc::new();
    netrc.add_authenticator(Box::new(Authenticator::new(
        "localhost",
        "aria2user",
        "netrcpass",
        "netrcacct",
    )));
    factory.set_netrc(netrc);
    // This time, we can find same username "aria2user" in netrc, so the
    // password "netrcpass" is used, instead of "userDefinedPassword"
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "aria2user:netrcpass"
    );
    // No netrc entry for host mirror, so "userDefinedPassword" is used.
    req.set_uri("ftp://aria2user@mirror/download/aria2-1.0.0.tar.bz2");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "aria2user:userDefinedPassword"
    );
}

#[test]
fn test_update_basic_cred() {
    let mut option = Options::new();
    option.put(PREF_NO_NETRC, A2_V_FALSE);
    option.put(PREF_HTTP_AUTH_CHALLENGE, A2_V_TRUE);

    let mut factory = AuthConfigFactory::new();

    factory.update_basic_cred(BasicCred::new("myname", "mypass", "localhost", 80, "/", true));
    factory.update_basic_cred(BasicCred::new("price", "j38jdc", "localhost", 80, "/download", true));
    factory.update_basic_cred(BasicCred::new(
        "soap", "planB", "localhost", 80, "/download/beta", true,
    ));
    factory.update_basic_cred(BasicCred::new("alice", "ium8", "localhost", 80, "/documents", true));
    factory.update_basic_cred(BasicCred::new("jack", "jackx", "mirror", 80, "/doc", true));

    let mut req = Request::new();

    req.set_uri("http://localhost/download/v2.6/Changelog");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "price:j38jdc"
    );

    req.set_uri("http://localhost/download/beta/v2.7/Changelog");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "soap:planB"
    );

    req.set_uri("http://localhost/documents/reference.html");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "alice:ium8"
    );

    req.set_uri("http://localhost/documents2/manual.html");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "myname:mypass"
    );

    req.set_uri("http://localhost/doc/readme.txt");
    assert_eq!(
        factory
            .create_auth_config(&req, &option)
            .unwrap()
            .get_auth_text(),
        "myname:mypass"
    );

    req.set_uri("http://localhost:8080/doc/readme.txt");
    assert!(factory.create_auth_config(&req, &option).is_none());

    req.set_uri("http://local/");
    assert!(factory.create_auth_config(&req, &option).is_none());

    req.set_uri("http://mirror/");
    assert!(factory.create_auth_config(&req, &option).is_none());
}