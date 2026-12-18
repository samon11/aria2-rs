//! Netrc-backed authentication resolver, migrated from aria2
//! `NetrcAuthResolver`.

use crate::auth_config::AuthConfig;
use crate::auth_config_factory::Netrc;

#[derive(Debug, Default, Clone)]
pub struct NetrcAuthResolver {
    netrc: Option<Netrc>,
    user_defined_user: String,
    user_defined_password: String,
    default_user: String,
    default_password: String,
    ignore_default: bool,
}

impl NetrcAuthResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_netrc(&mut self, netrc: Option<Netrc>) {
        self.netrc = netrc;
    }

    pub fn set_user_defined_cred(&mut self, user: &str, password: &str) {
        self.user_defined_user = user.to_string();
        self.user_defined_password = password.to_string();
    }

    pub fn set_default_cred(&mut self, user: &str, password: &str) {
        self.default_user = user.to_string();
        self.default_password = password.to_string();
    }

    pub fn ignore_default(&mut self) {
        self.ignore_default = true;
    }

    pub fn use_default(&mut self) {
        self.ignore_default = false;
    }

    pub fn resolve_auth_config(&self, hostname: &str) -> Option<AuthConfig> {
        if !self.user_defined_user.is_empty() {
            return AuthConfig::create(&self.user_defined_user, &self.user_defined_password);
        }
        self.find_netrc_authenticator(hostname)
    }

    fn find_netrc_authenticator(&self, hostname: &str) -> Option<AuthConfig> {
        let Some(netrc) = &self.netrc else {
            return self.default_auth_config();
        };
        let Some(auth) = netrc.find_authenticator(hostname) else {
            return self.default_auth_config();
        };
        if self.ignore_default && auth.get_machine().is_empty() {
            self.default_auth_config()
        } else {
            AuthConfig::create(auth.get_login(), auth.get_password())
        }
    }

    fn default_auth_config(&self) -> Option<AuthConfig> {
        AuthConfig::create(&self.default_user, &self.default_password)
    }
}
