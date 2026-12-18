//! Default authentication resolver, migrated from aria2 `DefaultAuthResolver`.

use crate::auth_config::AuthConfig;

#[derive(Debug, Default, Clone)]
pub struct DefaultAuthResolver {
    user_defined_user: String,
    user_defined_password: String,
    default_user: String,
    default_password: String,
}

impl DefaultAuthResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_user_defined_cred(&mut self, user: &str, password: &str) {
        self.user_defined_user = user.to_string();
        self.user_defined_password = password.to_string();
    }

    pub fn set_default_cred(&mut self, user: &str, password: &str) {
        self.default_user = user.to_string();
        self.default_password = password.to_string();
    }

    pub fn resolve_auth_config(&self, _hostname: &str) -> Option<AuthConfig> {
        if !self.user_defined_user.is_empty() {
            AuthConfig::create(&self.user_defined_user, &self.user_defined_password)
        } else {
            AuthConfig::create(&self.default_user, &self.default_password)
        }
    }
}
