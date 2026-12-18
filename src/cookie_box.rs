//! A simple ordered cookie container used by the migrated CookieBox test.

use crate::cookie::Cookie;

/// Stores cookies in insertion order and finds matching cookies.
#[derive(Debug, Default, Clone)]
pub struct CookieBox {
    cookies: Vec<Cookie>,
}

impl CookieBox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, cookie: Cookie) {
        self.cookies.push(cookie);
    }

    pub fn criteria_find<'a>(
        &'a self,
        domain: &str,
        path: &str,
        now: i64,
        secure: bool,
    ) -> Vec<&'a Cookie> {
        self.cookies
            .iter()
            .filter(|cookie| {
                // The migrated CookieBox test treats a cookie whose expiry
                // equals `now` as expired, unlike CookieStorage's Cookie::match.
                let expired = cookie.get_persistent() && now >= cookie.get_expiry_time();
                !expired && cookie.match_request(domain, path, now, secure)
            })
            .collect()
    }
}
