//! Migrated from aria2 `AbstractCommand.cc` (proxy-URI helpers).
//!
//! The full `AbstractCommand` class is a large piece of the download engine
//! that has not been migrated yet; this module ports the proxy-URI helpers
//! exercised by `AbstractCommandTest`: [`get_proxy_uri`],
//! [`get_proxy_option_for`] and [`make_proxy_uri`].

use crate::option::Options;
use crate::uri::{self, UriStruct};

const PREF_HTTP_PROXY: &str = "http-proxy";
const PREF_HTTP_PROXY_USER: &str = "http-proxy-user";
const PREF_HTTP_PROXY_PASSWD: &str = "http-proxy-passwd";
const PREF_HTTPS_PROXY: &str = "https-proxy";
const PREF_HTTPS_PROXY_USER: &str = "https-proxy-user";
const PREF_HTTPS_PROXY_PASSWD: &str = "https-proxy-passwd";
const PREF_FTP_PROXY: &str = "ftp-proxy";
const PREF_FTP_PROXY_USER: &str = "ftp-proxy-user";
const PREF_FTP_PROXY_PASSWD: &str = "ftp-proxy-passwd";
const PREF_ALL_PROXY: &str = "all-proxy";
const PREF_ALL_PROXY_USER: &str = "all-proxy-user";
const PREF_ALL_PROXY_PASSWD: &str = "all-proxy-passwd";

/// Constructs a proxy URI, merging username and password if they are
/// defined. Mirrors the anonymous-namespace `makeProxyUri` in
/// AbstractCommand.cc.
fn make_proxy_uri(
    proxy_pref: &str,
    proxy_user: &str,
    proxy_passwd: &str,
    option: &Options,
) -> String {
    let mut us = UriStruct::new();
    if !uri::parse(&mut us, &option.get_str(proxy_pref)) {
        return String::new();
    }
    if option.defined(proxy_user) {
        us.username = option.get_str(proxy_user);
    }
    if option.defined(proxy_passwd) {
        us.password = option.get_str(proxy_passwd);
        us.has_password = true;
    }
    uri::construct(&us)
}

/// Returns the proxy option value for the given protocol, falling back to
/// the all-proxy setting. Mirrors the anonymous-namespace
/// `getProxyOptionFor` in AbstractCommand.cc.
fn get_proxy_option_for(
    proxy_pref: &str,
    proxy_user: &str,
    proxy_passwd: &str,
    option: &Options,
) -> String {
    let uri = make_proxy_uri(proxy_pref, proxy_user, proxy_passwd, option);
    if uri.is_empty() {
        return make_proxy_uri(PREF_ALL_PROXY, PREF_ALL_PROXY_USER, PREF_ALL_PROXY_PASSWD, option);
    }
    uri
}

/// Returns the proxy URI for the given protocol. If no proxy URI is
/// defined, returns an empty string. Mirrors `getProxyUri` in
/// AbstractCommand.cc.
pub fn get_proxy_uri(protocol: &str, option: &Options) -> String {
    if protocol == "http" {
        return get_proxy_option_for(
            PREF_HTTP_PROXY,
            PREF_HTTP_PROXY_USER,
            PREF_HTTP_PROXY_PASSWD,
            option,
        );
    }
    if protocol == "https" {
        return get_proxy_option_for(
            PREF_HTTPS_PROXY,
            PREF_HTTPS_PROXY_USER,
            PREF_HTTPS_PROXY_PASSWD,
            option,
        );
    }
    if protocol == "ftp" || protocol == "sftp" {
        return get_proxy_option_for(
            PREF_FTP_PROXY,
            PREF_FTP_PROXY_USER,
            PREF_FTP_PROXY_PASSWD,
            option,
        );
    }
    String::new()
}