//! Netrc module - handles .netrc file for FTP/HTTP authentication.
//!
//! Migrated from aria2 `Netrc.h` / `Netrc.cc`, `Authenticator.h` /
//! `Authenticator.cc` and `DefaultAuthenticator.h` / `DefaultAuthenticator.cc`.

/// Base trait for authenticators, mirroring C++ `AuthenticatorBase`.
pub trait AuthenticatorBase {
    /// Returns the machine this authenticator applies to.
    fn get_machine(&self) -> &str;
    /// Returns the login name.
    fn get_login(&self) -> &str;
    /// Returns the password.
    fn get_password(&self) -> &str;
    /// Returns the account name.
    fn get_account(&self) -> &str;
}

/// Authenticator with an explicit machine, mirroring C++ `Authenticator`.
#[derive(Debug, Clone)]
pub struct Authenticator {
    machine: String,
    login: String,
    password: String,
    account: String,
}

impl Authenticator {
    /// Creates a new authenticator for `machine`.
    pub fn new(machine: &str, login: &str, password: &str, account: &str) -> Self {
        Self {
            machine: machine.to_string(),
            login: login.to_string(),
            password: password.to_string(),
            account: account.to_string(),
        }
    }

    pub fn set_machine(&mut self, machine: &str) {
        self.machine = machine.to_string();
    }

    pub fn set_login(&mut self, login: &str) {
        self.login = login.to_string();
    }

    pub fn set_password(&mut self, password: &str) {
        self.password = password.to_string();
    }

    pub fn set_account(&mut self, account: &str) {
        self.account = account.to_string();
    }
}

impl AuthenticatorBase for Authenticator {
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
}

/// Authenticator used when no machine-specific entry matches, mirroring C++
/// `DefaultAuthenticator` (its machine is always `"default"`).
#[derive(Debug, Clone)]
pub struct DefaultAuthenticator {
    login: String,
    password: String,
    account: String,
}

impl DefaultAuthenticator {
    /// Creates a new default authenticator.
    pub fn new(login: &str, password: &str, account: &str) -> Self {
        Self {
            login: login.to_string(),
            password: password.to_string(),
            account: account.to_string(),
        }
    }

    pub fn set_login(&mut self, login: &str) {
        self.login = login.to_string();
    }

    pub fn set_password(&mut self, password: &str) {
        self.password = password.to_string();
    }

    pub fn set_account(&mut self, account: &str) {
        self.account = account.to_string();
    }
}

impl AuthenticatorBase for DefaultAuthenticator {
    fn get_machine(&self) -> &str {
        "default"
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
}

/// Manages .netrc entries, mirroring C++ `Netrc`.
#[derive(Default)]
pub struct Netrc {
    authenticators: Vec<Box<dyn AuthenticatorBase>>,
}

impl Netrc {
    /// Creates a new empty Netrc.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an authenticator to the list.
    pub fn add_authenticator(&mut self, authenticator: Box<dyn AuthenticatorBase>) {
        self.authenticators.push(authenticator);
    }

    /// Returns all registered authenticators.
    pub fn get_authenticators(&self) -> &[Box<dyn AuthenticatorBase>] {
        &self.authenticators
    }

    /// Finds the first authenticator matching `host`.
    ///
    /// Mirrors C++ `Netrc::findAuthenticator` and
    /// `util::noProxyDomainMatch`.
    pub fn find_authenticator(&self, host: &str) -> Option<&dyn AuthenticatorBase> {
        self.authenticators
            .iter()
            .find(|a| authenticator_matches(a.as_ref(), host))
            .map(|a| a.as_ref())
    }

    /// Parses a netrc file and registers its entries.
    ///
    /// Migrated from C++ `Netrc::parse`.
    pub fn parse(&mut self, filename: &str) -> Result<(), String> {
        use std::fs;

        self.authenticators.clear();
        let contents =
            fs::read_to_string(filename).map_err(|e| format!("Cannot open file: {}: {}", filename, e))?;
        let lines: Vec<&str> = contents.lines().collect();
        let mut authenticator: Option<PendingAuthenticator> = None;
        let mut state = ParseState::GetToken;
        let mut line_index = 0;

        while line_index < lines.len() {
            let line = lines[line_index];
            line_index += 1;
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            for token in line.split_whitespace() {
                match state {
                    ParseState::GetToken => {
                        if token == "machine" {
                            if let Some(previous) = authenticator.take() {
                                self.authenticators.push(match previous {
                                    PendingAuthenticator::Machine(authenticator) => {
                                        Box::new(authenticator)
                                    }
                                    PendingAuthenticator::Default(authenticator) => {
                                        Box::new(authenticator)
                                    }
                                });
                            }
                            authenticator = Some(PendingAuthenticator::Machine(Authenticator::new(
                                "", "", "", "",
                            )));
                            state = ParseState::SetMachine;
                        } else if token == "default" {
                            if let Some(previous) = authenticator.take() {
                                self.authenticators.push(match previous {
                                    PendingAuthenticator::Machine(authenticator) => {
                                        Box::new(authenticator)
                                    }
                                    PendingAuthenticator::Default(authenticator) => {
                                        Box::new(authenticator)
                                    }
                                });
                            }
                            authenticator = Some(PendingAuthenticator::Default(
                                DefaultAuthenticator::new("", "", ""),
                            ));
                        } else if authenticator.is_none() {
                            return Err(format!(
                                "Netrc:parse error. {} encountered where 'machine' or 'default' expected.",
                                token
                            ));
                        } else if token == "login" {
                            state = ParseState::SetLogin;
                        } else if token == "password" {
                            state = ParseState::SetPassword;
                        } else if token == "account" {
                            state = ParseState::SetAccount;
                        } else if token == "macdef" {
                            state = ParseState::SetMacdef;
                        }
                    }
                    ParseState::SetMachine => {
                        set_machine(authenticator.as_mut().unwrap(), token);
                        state = ParseState::GetToken;
                    }
                    ParseState::SetLogin => {
                        set_login(authenticator.as_mut().unwrap(), token);
                        state = ParseState::GetToken;
                    }
                    ParseState::SetPassword => {
                        set_password(authenticator.as_mut().unwrap(), token);
                        state = ParseState::GetToken;
                    }
                    ParseState::SetAccount => {
                        set_account(authenticator.as_mut().unwrap(), token);
                        state = ParseState::GetToken;
                    }
                    ParseState::SetMacdef => {
                        skip_macdef(&lines, &mut line_index);
                        state = ParseState::GetToken;
                    }
                }
            }
        }

        if state != ParseState::GetToken {
            return Err("Netrc:parse error. EOF reached where a token expected.".to_string());
        }
        if let Some(previous) = authenticator.take() {
            self.authenticators.push(match previous {
                PendingAuthenticator::Machine(authenticator) => Box::new(authenticator),
                PendingAuthenticator::Default(authenticator) => Box::new(authenticator),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParseState {
    GetToken,
    SetMachine,
    SetLogin,
    SetPassword,
    SetAccount,
    SetMacdef,
}

fn authenticator_matches(authenticator: &dyn AuthenticatorBase, host: &str) -> bool {
    let machine = authenticator.get_machine();
    if machine == "default" {
        return true;
    }
    if !machine.is_empty()
        && machine.starts_with('.')
        && !crate::cookie_helper::is_numeric_host(host)
    {
        host.ends_with(machine)
    } else {
        host == machine
    }
}

enum PendingAuthenticator {
    Machine(Authenticator),
    Default(DefaultAuthenticator),
}

fn set_machine(authenticator: &mut PendingAuthenticator, value: &str) {
    if let PendingAuthenticator::Machine(concrete) = authenticator {
        concrete.set_machine(value);
    }
}

fn set_login(authenticator: &mut PendingAuthenticator, value: &str) {
    match authenticator {
        PendingAuthenticator::Machine(concrete) => concrete.set_login(value),
        PendingAuthenticator::Default(concrete) => concrete.set_login(value),
    }
}

fn set_password(authenticator: &mut PendingAuthenticator, value: &str) {
    match authenticator {
        PendingAuthenticator::Machine(concrete) => concrete.set_password(value),
        PendingAuthenticator::Default(concrete) => concrete.set_password(value),
    }
}

fn set_account(authenticator: &mut PendingAuthenticator, value: &str) {
    match authenticator {
        PendingAuthenticator::Machine(concrete) => concrete.set_account(value),
        PendingAuthenticator::Default(concrete) => concrete.set_account(value),
    }
}

fn skip_macdef(lines: &[&str], line_index: &mut usize) {
    while *line_index < lines.len() {
        let line = lines[*line_index];
        *line_index += 1;
        if line.is_empty() {
            break;
        }
    }
}