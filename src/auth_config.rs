//! Authentication credentials for a request, migrated from aria2 `AuthConfig`.

/// Holds authentication credentials for a request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthConfig {
    user: String,
    password: String,
}

impl AuthConfig {
    pub fn new(user: String, password: String) -> Self {
        Self { user, password }
    }

    /// Mirrors C++ `AuthConfig::create`: an empty user means no credentials.
    pub fn create(user: &str, password: &str) -> Option<Self> {
        if user.is_empty() {
            None
        } else {
            Some(Self::new(user.to_string(), password.to_string()))
        }
    }

    pub fn get_auth_text(&self) -> String {
        let mut s = self.user.clone();
        s.push(':');
        s.push_str(&self.password);
        s
    }

    pub fn get_user(&self) -> &str {
        &self.user
    }

    pub fn get_password(&self) -> &str {
        &self.password
    }
}
