//! Authentication configuration factory, migrated from aria2
//! `AuthConfigFactory.cc` and its supporting minimal request model.

use crate::auth_config::AuthConfig;
use crate::cookie_helper::is_numeric_host;
use crate::netrc_auth_resolver::NetrcAuthResolver;
use crate::option::Options;
use url::Url;

const AUTH_DEFAULT_USER: &str = "anonymous";
const AUTH_DEFAULT_PASSWD: &str = "ARIA2USER@";

/// Trait for objects that can authenticate against a hostname.
pub trait Authenticatable {
    fn match_host(&self, hostname: &str) -> bool;
    fn get_machine(&self) -> &str;
    fn get_login(&self) -> &str;
    fn get_password(&self) -> &str;
    fn get_account(&self) -> &str;
    fn clone_box(&self) -> Box<dyn Authenticatable>;
}

/// An authenticator that matches a specific machine name.
#[derive(Debug, Clone)]
pub struct Authenticator {
    machine: String,
    login: String,
    password: String,
    account: String,
}

impl Authenticator {
    pub fn new(machine: &str, login: &str, password: &str, account: &str) -> Self {
        Self {
            machine: machine.to_string(),
            login: login.to_string(),
            password: password.to_string(),
            account: account.to_string(),
        }
    }

    pub fn get_machine(&self) -> &str {
        &self.machine
    }

    pub fn get_login(&self) -> &str {
        &self.login
    }

    pub fn get_password(&self) -> &str {
        &self.password
    }

    pub fn get_account(&self) -> &str {
        &self.account
    }
}

impl Authenticatable for Authenticator {
    fn match_host(&self, hostname: &str) -> bool {
        if !self.machine.is_empty()
            && self.machine.starts_with('.')
            && !is_numeric_host(hostname)
        {
            hostname.ends_with(&self.machine)
        } else {
            self.machine == hostname
        }
    }

    fn get_machine(&self) -> &str {
        &self.machine
    }

    fn get_login(&self) -> &str {
        &self.login
    }

    fn get_password(&self) -> &str {
        &self.password
    }

    fn get_account(&self) -> &str {
        &self.account
    }

    fn clone_box(&self) -> Box<dyn Authenticatable> {
        Box::new(self.clone())
    }
}

/// A default authenticator that matches any hostname.
#[derive(Debug, Clone)]
pub struct DefaultAuthenticator {
    login: String,
    password: String,
    account: String,
}

impl DefaultAuthenticator {
    pub fn new(login: &str, password: &str, account: &str) -> Self {
        Self {
            login: login.to_string(),
            password: password.to_string(),
            account: account.to_string(),
        }
    }

    pub fn get_login(&self) -> &str {
        &self.login
    }

    pub fn get_password(&self) -> &str {
        &self.password
    }

    pub fn get_account(&self) -> &str {
        &self.account
    }
}

impl Authenticatable for DefaultAuthenticator {
    fn match_host(&self, _hostname: &str) -> bool {
        true
    }

    fn get_machine(&self) -> &str {
        ""
    }

    fn get_login(&self) -> &str {
        &self.login
    }

    fn get_password(&self) -> &str {
        &self.password
    }

    fn get_account(&self) -> &str {
        &self.account
    }

    fn clone_box(&self) -> Box<dyn Authenticatable> {
        Box::new(self.clone())
    }
}

/// Stores a collection of authenticators, mirroring C++ `Netrc`.
#[derive(Default)]
pub struct Netrc {
    authenticators: Vec<Box<dyn Authenticatable>>,
}

impl std::fmt::Debug for Netrc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Netrc")
            .field("authenticators", &self.authenticators.len())
            .finish()
    }
}

impl Clone for Netrc {
    fn clone(&self) -> Self {
        Self {
            authenticators: self
                .authenticators
                .iter()
                .map(|authenticator| authenticator.clone_box())
                .collect(),
        }
    }
}

impl Netrc {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_authenticator(&mut self, authenticator: Box<dyn Authenticatable>) {
        self.authenticators.push(authenticator);
    }

    pub fn get_authenticators(&self) -> &[Box<dyn Authenticatable>] {
        &self.authenticators
    }

    pub fn find_authenticator(&self, hostname: &str) -> Option<&dyn Authenticatable> {
        self.authenticators
            .iter()
            .find(|authenticator| authenticator.match_host(hostname))
            .map(|authenticator| authenticator.as_ref())
    }
}

/// Stores basic authentication credentials for a specific host/port/path.
#[derive(Debug, Clone)]
pub struct BasicCred {
    pub user: String,
    pub password: String,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub activated: bool,
}

impl BasicCred {
    pub fn new(
        user: &str,
        password: &str,
        host: &str,
        port: u16,
        path: &str,
        activated: bool,
    ) -> Self {
        let mut path = path.to_string();
        if path.is_empty() || !path.ends_with('/') {
            path.push('/');
        }
        Self {
            user: user.to_string(),
            password: password.to_string(),
            host: host.to_string(),
            port,
            path,
            activated,
        }
    }

    pub fn activate(&mut self) {
        self.activated = true;
    }

    pub fn is_activated(&self) -> bool {
        self.activated
    }
}

/// A minimal request model sufficient for the authentication factory tests.
#[derive(Debug, Clone, Default)]
pub struct Request {
    uri: String,
}

impl Request {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_uri(&mut self, uri: &str) {
        self.uri = uri.to_string();
    }

    pub fn get_uri(&self) -> &str {
        &self.uri
    }

    pub fn get_protocol(&self) -> Option<String> {
        self.parsed().map(|url| url.scheme().to_string())
    }

    pub fn get_host(&self) -> Option<String> {
        self.parsed().map(|url| url.host_str().unwrap_or("").to_string())
    }

    pub fn get_port(&self) -> Option<u16> {
        self.parsed().and_then(|url| url.port_or_known_default())
    }

    pub fn get_dir(&self) -> String {
        let Some(url) = self.parsed() else {
            return String::new();
        };
        let path = url.path();
        if path.is_empty() {
            return "/".to_string();
        }
        if path.ends_with('/') {
            return path.to_string();
        }
        match path.rfind('/') {
            Some(0) => "/".to_string(),
            Some(index) => path[..=index].to_string(),
            None => "/".to_string(),
        }
    }

    pub fn get_username(&self) -> String {
        self.parsed()
            .map(|url| url.username().to_string())
            .unwrap_or_default()
    }

    pub fn get_password(&self) -> String {
        self.parsed()
            .and_then(|url| url.password().map(|password| password.to_string()))
            .unwrap_or_default()
    }

    pub fn has_password(&self) -> bool {
        self.parsed()
            .map(|url| url.password().is_some())
            .unwrap_or(false)
    }

    fn parsed(&self) -> Option<Url> {
        Url::parse(&self.uri).ok()
    }
}

/// Factory that creates `AuthConfig` objects for requests.
#[derive(Default)]
pub struct AuthConfigFactory {
    netrc: Option<Netrc>,
    basic_creds: Vec<BasicCred>,
}

impl AuthConfigFactory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_netrc(&mut self, netrc: Netrc) {
        self.netrc = Some(netrc);
    }

    pub fn create_auth_config(
        &mut self,
        request: &Request,
        option: &Options,
    ) -> Option<AuthConfig> {
        let protocol = request.get_protocol()?;
        match protocol.as_str() {
            "http" | "https" => {
                if option.get_as_bool(crate::option::PREF_HTTP_AUTH_CHALLENGE) {
                    let username = request.get_username();
                    if !username.is_empty() {
                        self.update_basic_cred_from_request(request);
                        return AuthConfig::create(&username, &request.get_password());
                    }
                    let cred = self.find_basic_cred(
                        &request.get_host()?,
                        request.get_port()?,
                        &request.get_dir(),
                    )?;
                    AuthConfig::create(&cred.user, &cred.password)
                } else {
                    let username = request.get_username();
                    if !username.is_empty() {
                        AuthConfig::create(&username, &request.get_password())
                    } else {
                        self.create_http_auth_resolver(option)
                            .resolve_auth_config(&request.get_host()?)
                    }
                }
            }
            "ftp" | "sftp" => {
                let username = request.get_username();
                if !username.is_empty() {
                    if request.has_password() {
                        AuthConfig::create(&username, &request.get_password())
                    } else {
                        if !option.get_as_bool(crate::option::PREF_NO_NETRC) {
                            let resolver = self.create_netrc_auth_resolver();
                            let auth_config = resolver.resolve_auth_config(&request.get_host()?);
                            if let Some(auth_config) = auth_config {
                                if auth_config.get_user() == username {
                                    return Some(auth_config);
                                }
                            }
                        }
                        AuthConfig::create(
                            &username,
                            &option.get_str(crate::option::PREF_FTP_PASSWD),
                        )
                    }
                } else {
                    self.create_ftp_auth_resolver(option)
                        .resolve_auth_config(&request.get_host()?)
                }
            }
            _ => None,
        }
    }

    pub fn activate_basic_cred(
        &mut self,
        host: &str,
        port: u16,
        path: &str,
        option: &Options,
    ) -> bool {
        if let Some(cred) = self.find_basic_cred_mut(host, port, path) {
            cred.activate();
            return true;
        }
        let Some(auth_config) = self
            .create_http_auth_resolver(option)
            .resolve_auth_config(host)
        else {
            return false;
        };
        self.update_basic_cred(BasicCred::new(
            auth_config.get_user(),
            auth_config.get_password(),
            host,
            port,
            path,
            true,
        ));
        true
    }

    pub fn update_basic_cred(&mut self, basic_cred: BasicCred) {
        match self
            .basic_creds
            .iter()
            .position(|cred| cred.same_identity(&basic_cred))
        {
            Some(idx) => self.basic_creds[idx] = basic_cred,
            None => self.basic_creds.push(basic_cred),
        }
        self.basic_creds.sort_by(|a, b| {
            a.host
                .cmp(&b.host)
                .then_with(|| a.port.cmp(&b.port))
                .then_with(|| b.path.cmp(&a.path))
        });
    }

    fn update_basic_cred_from_request(&mut self, request: &Request) {
        let Some((host, port)) = request
            .get_host()
            .zip(request.get_port())
        else {
            return;
        };
        self.update_basic_cred(BasicCred::new(
            &request.get_username(),
            &request.get_password(),
            &host,
            port,
            &request.get_dir(),
            true,
        ));
    }

    fn find_basic_cred(&self, host: &str, port: u16, path: &str) -> Option<&BasicCred> {
        let request_path = normalize_basic_cred_path(path);
        self.basic_creds
            .iter()
            .filter(|cred| cred.host == host && cred.port == port)
            .filter(|cred| request_path.starts_with(&cred.path))
            .max_by(|a, b| a.path.cmp(&b.path))
    }

    fn find_basic_cred_mut(&mut self, host: &str, port: u16, path: &str) -> Option<&mut BasicCred> {
        let request_path = normalize_basic_cred_path(path);
        let idx = self
            .basic_creds
            .iter()
            .position(|cred| cred.host == host && cred.port == port && request_path.starts_with(&cred.path))?;
        Some(&mut self.basic_creds[idx])
    }

    fn create_http_auth_resolver(&self, option: &Options) -> NetrcAuthResolver {
        let mut resolver = if option.get_as_bool(crate::option::PREF_NO_NETRC) {
            NetrcAuthResolver::new()
        } else {
            let mut resolver = NetrcAuthResolver::new();
            resolver.set_netrc(self.netrc.clone());
            resolver.ignore_default();
            resolver
        };
        resolver.set_user_defined_cred(
            &option.get_str(crate::option::PREF_HTTP_USER),
            &option.get_str(crate::option::PREF_HTTP_PASSWD),
        );
        resolver
    }

    fn create_ftp_auth_resolver(&self, option: &Options) -> NetrcAuthResolver {
        let mut resolver = if option.get_as_bool(crate::option::PREF_NO_NETRC) {
            NetrcAuthResolver::new()
        } else {
            let mut resolver = NetrcAuthResolver::new();
            resolver.set_netrc(self.netrc.clone());
            resolver
        };
        resolver.set_user_defined_cred(
            &option.get_str(crate::option::PREF_FTP_USER),
            &option.get_str(crate::option::PREF_FTP_PASSWD),
        );
        resolver.set_default_cred(AUTH_DEFAULT_USER, AUTH_DEFAULT_PASSWD);
        resolver
    }

    fn create_netrc_auth_resolver(&self) -> NetrcAuthResolver {
        let mut resolver = NetrcAuthResolver::new();
        resolver.set_netrc(self.netrc.clone());
        resolver
    }
}

impl BasicCred {
    fn same_identity(&self, other: &BasicCred) -> bool {
        self.host == other.host && self.port == other.port && self.path == other.path
    }
}

fn normalize_basic_cred_path(path: &str) -> String {
    if path.is_empty() || path.ends_with('/') {
        path.to_string()
    } else {
        let mut normalized = path.to_string();
        normalized.push('/');
        normalized
    }
}
