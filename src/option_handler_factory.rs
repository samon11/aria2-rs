//! Option handler factory - Rust port of C++ `src/OptionHandlerFactory.cc`.
//!
//! [`create_option_handlers`] registers every option handler in the same
//! order as the C++ `OptionHandlerFactory::createOptionHandlers`, and
//! [`create_option_parser`] wires them into an [`OptionParser`].
//!
//! # Registration count: 207 handlers, not 211
//!
//! The C++ factory contains exactly 207 registration blocks (each ending in
//! `handlers.push_back(op)`). The frequently quoted figure of 211 options
//! counts four additional preference keywords that are *referenced* by the
//! factory but have no handler of their own: the two
//! [`HostPortOptionHandler`] instances for `dht-entry-point` and
//! `dht-entry-point6` write `dht-entry-point-host`, `dht-entry-point-port`,
//! `dht-entry-point-host6` and `dht-entry-point-port6` as a side effect of
//! parsing (207 + 4 = 211). The prefs table holds 214 non-null keywords;
//! `max-downloads` and `optimize-concurrent-downloads-coeffA`/`-coeffB`
//! are never referenced by the factory (214 - 3 = 211).
//!
//! # Feature-configuration decisions
//!
//! The C++ source is riddled with `#ifdef`s. This port enables every
//! feature branch (the maximal configuration that yields the 207-handler
//! table) and resolves the platform-conditional values as follows:
//!
//! - `async-dns` defaults to `true` (the non-Android branch).
//! - `disable-ipv6` defaults to `false` (the non-MinGW32 branch).
//! - `disk-cache` defaults to `"16M"` (`DEFAULT_DISK_CACHE` undefined).
//! - `event-poll` defaults to `"select"` (the portable fallback branch) and
//!   accepts all six values `epoll, kqueue, port, libuv, poll, select`.
//! - `file-allocation` accepts `falloc` in addition to `none/prealloc/trunc`
//!   (`HAVE_SOME_FALLOCATE` enabled).
//! - `max-mmap-limit` defaults to `i64::MAX` rendered via [`util::itos`].
//! - `rpc-certificate` and `certificate` use the non-AppleTLS branch, i.e.
//!   [`LocalFilePathOptionHandler`] with `mustExist = true`.
//! - `ca-certificate` defaults to `""` (`CA_BUNDLE` undefined).
//!
//! # Faithful quirks
//!
//! - `optimize-concurrent-downloads` is constructed in C++ with
//!   `OptionHandler::OPT_ARG` (= 1) as its `shortName` argument, so the
//!   handler ends up with the short name `'\x01'`. This port reproduces
//!   that quirk verbatim.
//! - `bt-tracker` and `bt-exclude-tracker` pass `NO_DESCRIPTION` as their
//!   *default value* argument in C++; this is preserved verbatim.
//!
//! # Not yet wired
//!
//! This module still needs `pub mod option_handler_factory;` in `lib.rs`
//! (deliberately left to the orchestrator).

use crate::exception::Exception;
use crate::file::File;
use crate::help_tags::*;
use crate::option::Options;
use crate::option_handler::*;
use crate::option_parser::OptionParser;
use crate::request::Request;
use crate::rpc_method::PACKAGE_VERSION;
use crate::usage_text::*;
use crate::util;

// ---------------------------------------------------------------------------
// Value constants (C++ `prefs.cc` `V_*` / `A2_V_*` definitions)
// ---------------------------------------------------------------------------

pub const A2_V_TRUE: &str = "true";
pub const A2_V_FALSE: &str = "false";
pub const A2_V_DEFAULT: &str = "default";
pub const V_NONE: &str = "none";
pub const V_MEM: &str = "mem";
pub const V_ALL: &str = "all";
pub const A2_V_FULL: &str = "full";
pub const A2_V_HIDE: &str = "hide";
pub const A2_V_GEOM: &str = "geom";
pub const V_PREALLOC: &str = "prealloc";
pub const V_FALLOC: &str = "falloc";
pub const V_TRUNC: &str = "trunc";
pub const V_DEBUG: &str = "debug";
pub const V_INFO: &str = "info";
pub const V_NOTICE: &str = "notice";
pub const V_WARN: &str = "warn";
pub const V_ERROR: &str = "error";
pub const V_INORDER: &str = "inorder";
pub const A2_V_RANDOM: &str = "random";
pub const V_FEEDBACK: &str = "feedback";
pub const V_ADAPTIVE: &str = "adaptive";
pub const V_LIBUV: &str = "libuv";
pub const V_EPOLL: &str = "epoll";
pub const V_KQUEUE: &str = "kqueue";
pub const V_PORT: &str = "port";
pub const V_POLL: &str = "poll";
pub const V_SELECT: &str = "select";
pub const V_BINARY: &str = "binary";
pub const V_ASCII: &str = "ascii";
pub const V_GET: &str = "get";
pub const V_TUNNEL: &str = "tunnel";
pub const V_PLAIN: &str = "plain";
pub const V_ARC4: &str = "arc4";
pub const V_HTTP: &str = "http";
pub const V_HTTPS: &str = "https";
pub const V_FTP: &str = "ftp";
pub const A2_V_TLS11: &str = "TLSv1.1";
pub const A2_V_TLS12: &str = "TLSv1.2";
pub const A2_V_TLS13: &str = "TLSv1.3";

// Placeholder strings shown in help output (C++ `OptionHandler.cc`).
pub const PATH_TO_FILE: &str = "/path/to/file";
pub const PATH_TO_FILE_STDIN: &str = "/path/to/file, -";
pub const PATH_TO_FILE_STDOUT: &str = "/path/to/file, -";
pub const PATH_TO_DIR: &str = "/path/to/directory";
pub const PATH_TO_COMMAND: &str = "/path/to/command";

/// C++ `a2io.h` `DEV_STDIN`: `'con'` on Windows, `"/dev/stdin"` elsewhere.
#[cfg(windows)]
const DEV_STDIN: &str = "con";
#[cfg(not(windows))]
const DEV_STDIN: &str = "/dev/stdin";

// ---------------------------------------------------------------------------
// Helpers mirroring C++ `util.cc` / `AbstractOptionHandler.cc`
// ---------------------------------------------------------------------------

/// Mirrors C++ `AbstractOptionHandler::parse`, which re-throws exceptions
/// from `parseArg` as `OptionHandlerException`. The original lives in
/// `option_handler.rs` but is not `pub`, so it is replicated here.
fn wrap_option_handler_exception(pref_name: &str, e: Exception) -> Exception {
    Exception::with_cause(
        "AbstractOptionHandler.cc",
        0,
        format!(
            "We encountered a problem while processing the option '--{}'.",
            pref_name
        ),
        e,
    )
}

/// C++ `util::toForwardSlash`: replaces `'\'` with `'/'`.
fn to_forward_slash(s: &str) -> String {
    s.replace('\\', "/")
}

/// C++ `util::getHomeDir`.
///
/// On Windows the C++ MinGW branch checks `HOME`, then `USERPROFILE`, then
/// `HOMEDRIVE`+`HOMEPATH` (backslashes normalized to forward slashes).
/// Elsewhere C++ checks `$HOME` and falls back to `getpwuid(geteuid())`,
/// which has no portable Rust equivalent; this port returns `""` in that
/// case (C++ returns `A2STR::NIL`, also empty).
fn home_dir() -> String {
    if cfg!(windows) {
        if let Ok(p) = std::env::var("HOME") {
            return to_forward_slash(&p);
        }
        if let Ok(p) = std::env::var("USERPROFILE") {
            return to_forward_slash(&p);
        }
        if let Ok(drive) = std::env::var("HOMEDRIVE") {
            if let Ok(path) = std::env::var("HOMEPATH") {
                return to_forward_slash(&format!("{}{}", drive, path));
            }
        }
    } else if let Ok(p) = std::env::var("HOME") {
        return p;
    }
    String::new()
}

/// C++ `util::getXDGDir`: use `$env_var` when set to an absolute path
/// (Unix: leading `'/'`; Windows: `"X:"`), else `fallback`.
fn xdg_dir(env_var: &str, fallback: &str) -> String {
    if let Ok(p) = std::env::var(env_var) {
        let absolute = if cfg!(windows) {
            p.len() >= 2 && p.as_bytes()[1] == b':'
        } else {
            p.starts_with('/')
        };
        if absolute {
            return p;
        }
    }
    fallback.to_string()
}

/// C++ `util::getConfigFile`: `~/.aria2/aria2.conf` when it exists, else
/// `$XDG_CONFIG_HOME` (or `~/.config`) `/aria2/aria2.conf`.
fn config_file() -> String {
    let home = home_dir();
    let mut filename = format!("{}/.aria2/aria2.conf", home);
    if !File::new(&filename).exists() {
        let xdg = xdg_dir("XDG_CONFIG_HOME", &format!("{}/.config", home));
        filename = format!("{}/aria2/aria2.conf", xdg);
    }
    filename
}

/// C++ `util::getDHTFile`: `~/.aria2/dht.dat` (or `dht6.dat`) when it
/// exists, else `$XDG_CACHE_HOME` (or `~/.cache`) `/aria2/dht.dat`.
fn dht_file(ipv6: bool) -> String {
    let home = home_dir();
    let (legacy, xdg_rel) = if ipv6 {
        ("/.aria2/dht6.dat", "/aria2/dht6.dat")
    } else {
        ("/.aria2/dht.dat", "/aria2/dht.dat")
    };
    let mut filename = format!("{}{}", home, legacy);
    if !File::new(&filename).exists() {
        let xdg = xdg_dir("XDG_CACHE_HOME", &format!("{}/.cache", home));
        filename = format!("{}{}", xdg, xdg_rel);
    }
    filename
}

/// C++ factory code for `peer-id-prefix`:
/// `sscanf(PACKAGE_VERSION, "%d.%d.%d", &major, &minor, &micro)` followed by
/// `snprintf(prefix, sizeof(prefix), "A2-%d-%d-%d-", ...)`. Unparseable
/// components default to 0 (C++ leaves them uninitialized, which is UB).
fn peer_id_prefix() -> String {
    let mut nums = [0i32; 3];
    for (slot, part) in nums.iter_mut().zip(PACKAGE_VERSION.split('.')) {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        *slot = digits.parse().unwrap_or(0);
    }
    format!("A2-{}-{}-{}-", nums[0], nums[1], nums[2])
}

/// C++ factory code for the `help` option: every help tag string joined by
/// `", "`, followed by [`STR_TAG_ALL`].
fn help_possible_values() -> String {
    let mut s = String::new();
    for i in 0..MAX_HELP_TAG {
        s.push_str(str_help_tag(i));
        s.push_str(", ");
    }
    s.push_str(STR_TAG_ALL);
    s
}

// ---------------------------------------------------------------------------
// HostPortOptionHandler (C++ src/OptionHandlerImpl.cc)
// ---------------------------------------------------------------------------

/// Parses a `HOST:PORT` argument and stores it under `pref`, splitting it
/// into the `host` and `port` sub-prefs. Mirrors the C++
/// `HostPortOptionHandler`, which is not yet migrated to
/// `option_handler.rs`.
pub struct HostPortOptionHandler {
    base: AbstractOptionHandler,
    host_option_name: String,
    port_option_name: String,
}

impl HostPortOptionHandler {
    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        host_option_name: &str,
        port_option_name: &str,
        short_name: char,
    ) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                default_value,
                ArgType::ReqArg,
                short_name,
            ),
            host_option_name: host_option_name.to_string(),
            port_option_name: port_option_name.to_string(),
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        let mut uri = String::from("http://");
        uri.push_str(optarg);
        let mut req = Request::new();
        if !req.set_uri(&uri) {
            return Err(Exception::new(
                "OptionHandlerImpl.cc",
                0,
                "Unrecognized format",
            ));
        }
        option.put(&self.base.get_pref(), optarg);
        // C++ setHostAndPort
        option.put(&self.host_option_name, req.get_host());
        option.put(
            &self.port_option_name,
            &util::uitos(req.get_port() as i64, false),
        );
        Ok(())
    }
}

impl OptionHandler for HostPortOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        "HOST:PORT".to_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// LocalFilePathOptionHandler (C++ src/OptionHandlerImpl.cc)
// ---------------------------------------------------------------------------

/// Validates a local file path argument, expanding `${HOME}` and optionally
/// requiring the file to exist. Mirrors the C++
/// `LocalFilePathOptionHandler`, which is not yet migrated to
/// `option_handler.rs`.
pub struct LocalFilePathOptionHandler {
    base: AbstractOptionHandler,
    possible_values_string: String,
    accept_stdin: bool,
    must_exist: bool,
}

impl LocalFilePathOptionHandler {
    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        accept_stdin: bool,
        short_name: char,
        must_exist: bool,
        possible_values_string: &str,
    ) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                default_value,
                ArgType::ReqArg,
                short_name,
            ),
            possible_values_string: possible_values_string.to_string(),
            accept_stdin,
            must_exist,
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        if self.accept_stdin && optarg == "-" {
            option.put(&self.base.get_pref(), DEV_STDIN);
        } else {
            let path = util::replace(optarg, "${HOME}", &home_dir());
            if self.must_exist {
                let f = File::new(&path);
                if !f.exists() {
                    // C++ File::exists reports "Could not get file status:
                    // <strerror>" via its out-parameter; the Rust port only
                    // has a boolean, so the path is reported instead.
                    return Err(Exception::new(
                        "OptionHandlerImpl.cc",
                        0,
                        format!("Could not get file status: {}", path),
                    ));
                }
                if f.is_dir() {
                    // C++ fmt(MSG_NOT_FILE, optarg.c_str()): "Is '%s' a file?"
                    return Err(Exception::new(
                        "OptionHandlerImpl.cc",
                        0,
                        format!("Is '{}' a file?", optarg),
                    ));
                }
            }
            option.put(&self.base.get_pref(), &path);
        }
        Ok(())
    }
}

impl OptionHandler for LocalFilePathOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        if !self.possible_values_string.is_empty() {
            return self.possible_values_string.clone();
        }
        if self.accept_stdin {
            PATH_TO_FILE_STDIN.to_string()
        } else {
            PATH_TO_FILE.to_string()
        }
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// Factory
// ---------------------------------------------------------------------------

/// Creates every option handler in the exact registration order of the C++
/// `OptionHandlerFactory::createOptionHandlers` (207 handlers; see the
/// module-level docs for the 211 arithmetic).
pub fn create_option_handlers() -> Vec<Box<dyn OptionHandler>> {
    let mut handlers: Vec<Box<dyn OptionHandler>> = Vec::with_capacity(207);
    // C++ OptionHandlerFactory.cc L55: BooleanOptionHandler "allow-overwrite"
    {
        let mut op = BooleanOptionHandler::new_with_args("allow-overwrite", TEXT_ALLOW_OVERWRITE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_FILE);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L66: BooleanOptionHandler "allow-piece-length-change"
    {
        let mut op = BooleanOptionHandler::new_with_args("allow-piece-length-change", TEXT_ALLOW_PIECE_LENGTH_CHANGE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L76: BooleanOptionHandler "always-resume"
    {
        let mut op = BooleanOptionHandler::new_with_args("always-resume", TEXT_ALWAYS_RESUME, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L89: BooleanOptionHandler "async-dns"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = BooleanOptionHandler::new_with_args("async-dns", TEXT_ASYNC_DNS, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L103: DefaultOptionHandler "async-dns-server"
    {
        let mut op = DefaultOptionHandler::new_with_args("async-dns-server", TEXT_ASYNC_DNS_SERVER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L110: BooleanOptionHandler "auto-file-renaming"
    {
        let mut op = BooleanOptionHandler::new_with_args("auto-file-renaming", TEXT_AUTO_FILE_RENAMING, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_FILE);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L121: NumberOptionHandler "auto-save-interval"
    {
        let mut op = NumberOptionHandler::new_with_args("auto-save-interval", TEXT_AUTO_SAVE_INTERVAL, "60", 0, 600, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L127: BooleanOptionHandler "check-integrity"
    {
        let mut op = BooleanOptionHandler::new_with_args("check-integrity", TEXT_CHECK_INTEGRITY, A2_V_FALSE, ArgType::OptArg, 'V');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        op.add_tag(TAG_METALINK);
        op.add_tag(TAG_FILE);
        op.add_tag(TAG_CHECKSUM);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L141: BooleanOptionHandler "conditional-get"
    {
        let mut op = BooleanOptionHandler::new_with_args("conditional-get", TEXT_CONDITIONAL_GET, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L152: DefaultOptionHandler "conf-path"
    {
        let mut op = DefaultOptionHandler::new_with_args("conf-path", TEXT_CONF_PATH, &config_file(), PATH_TO_FILE, ArgType::ReqArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L158: BooleanOptionHandler "continue"
    {
        let mut op = BooleanOptionHandler::new_with_args("continue", TEXT_CONTINUE, A2_V_FALSE, ArgType::OptArg, 'c');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L169: BooleanOptionHandler "daemon"
    {
        let mut op = BooleanOptionHandler::new_with_args("daemon", TEXT_DAEMON, A2_V_FALSE, ArgType::OptArg, 'D');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L175: UnitNumberOptionHandler "disk-cache"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = UnitNumberOptionHandler::new_with_args("disk-cache", TEXT_DISK_CACHE, "16M", 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L187: ParameterOptionHandler "console-log-level"
    {
        let mut op = ParameterOptionHandler::new_with_args("console-log-level", TEXT_CONSOLE_LOG_LEVEL, V_NOTICE, vec![V_DEBUG.to_string(), V_INFO.to_string(), V_NOTICE.to_string(), V_WARN.to_string(), V_ERROR.to_string()], '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L194: BooleanOptionHandler "deferred-input"
    {
        let mut op = BooleanOptionHandler::new_with_args("deferred-input", TEXT_DEFERRED_INPUT, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L201: LocalFilePathOptionHandler "dir"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("dir", TEXT_DIR, &File::get_current_dir(), false, 'd', false, PATH_TO_DIR);
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FILE);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L213: BooleanOptionHandler "disable-ipv6"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = BooleanOptionHandler::new_with_args("disable-ipv6", TEXT_DISABLE_IPV6, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L231: NumberOptionHandler "dns-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("dns-timeout", NO_DESCRIPTION, "30", 1, 60, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L237: ParameterOptionHandler "download-result"
    {
        let mut op = ParameterOptionHandler::new_with_args("download-result", TEXT_DOWNLOAD_RESULT, A2_V_DEFAULT, vec![A2_V_DEFAULT.to_string(), A2_V_FULL.to_string(), A2_V_HIDE.to_string()], '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L247: DeprecatedOptionHandler "enable-async-dns6"
    {
        let mut op = DeprecatedOptionHandler::new_with_args(Box::new(BooleanOptionHandler::new_with_args("enable-async-dns6", TEXT_ENABLE_ASYNC_DNS6, NO_DEFAULT_VALUE, ArgType::OptArg, '\0')), None, false, String::new());
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L258: BooleanOptionHandler "enable-color"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-color", TEXT_ENABLE_COLOR, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L266: BooleanOptionHandler "enable-mmap"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-mmap", TEXT_ENABLE_MMAP, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_EXPERIMENTAL);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L278: BooleanOptionHandler "enable-rpc"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-rpc", TEXT_ENABLE_RPC, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L284: ParameterOptionHandler "event-poll"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = ParameterOptionHandler::new_with_args("event-poll", TEXT_EVENT_POLL, V_SELECT, vec![V_EPOLL.to_string(), V_KQUEUE.to_string(), V_PORT.to_string(), V_LIBUV.to_string(), V_POLL.to_string(), V_SELECT.to_string()], '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L320: ParameterOptionHandler "file-allocation"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = ParameterOptionHandler::new_with_args("file-allocation", TEXT_FILE_ALLOCATION, V_PREALLOC, vec![V_NONE.to_string(), V_PREALLOC.to_string(), V_TRUNC.to_string(), V_FALLOC.to_string()], 'a');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FILE);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L336: BooleanOptionHandler "force-save"
    {
        let mut op = BooleanOptionHandler::new_with_args("force-save", TEXT_FORCE_SAVE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L346: BooleanOptionHandler "save-not-found"
    {
        let mut op = BooleanOptionHandler::new_with_args("save-not-found", TEXT_SAVE_NOT_FOUND, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L357: BooleanOptionHandler "force-sequential"
    {
        let mut op = BooleanOptionHandler::new_with_args("force-sequential", TEXT_FORCE_SEQUENTIAL, A2_V_FALSE, ArgType::OptArg, 'Z');
        op.add_tag(TAG_BASIC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L364: DefaultOptionHandler "gid"
    {
        let mut op = DefaultOptionHandler::new_with_args("gid", TEXT_GID, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L371: BooleanOptionHandler "hash-check-only"
    {
        let mut op = BooleanOptionHandler::new_with_args("hash-check-only", TEXT_HASH_CHECK_ONLY, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_BITTORRENT);
        op.add_tag(TAG_METALINK);
        op.add_tag(TAG_FILE);
        op.add_tag(TAG_CHECKSUM);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L385: BooleanOptionHandler "human-readable"
    {
        let mut op = BooleanOptionHandler::new_with_args("human-readable", TEXT_HUMAN_READABLE, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L392: LocalFilePathOptionHandler "input-file"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("input-file", TEXT_INPUT_FILE, NO_DEFAULT_VALUE, true, 'i', false, "");
        op.add_tag(TAG_BASIC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L399: DefaultOptionHandler "interface"
    {
        let mut op = DefaultOptionHandler::new_with_args("interface", TEXT_INTERFACE, NO_DEFAULT_VALUE, "interface, IP address, hostname", ArgType::ReqArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L406: BooleanOptionHandler "keep-unfinished-download-result"
    {
        let mut op = BooleanOptionHandler::new_with_args("keep-unfinished-download-result", TEXT_KEEP_UNFINISHED_DOWNLOAD_RESULT, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L415: LocalFilePathOptionHandler "log"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("log", TEXT_LOG, NO_DEFAULT_VALUE, false, 'l', false, PATH_TO_FILE_STDOUT);
        op.add_tag(TAG_BASIC);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L423: ParameterOptionHandler "log-level"
    {
        let mut op = ParameterOptionHandler::new_with_args("log-level", TEXT_LOG_LEVEL, V_DEBUG, vec![V_DEBUG.to_string(), V_INFO.to_string(), V_NOTICE.to_string(), V_WARN.to_string(), V_ERROR.to_string()], '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L431: NumberOptionHandler "max-concurrent-downloads"
    {
        let mut op = NumberOptionHandler::new_with_args("max-concurrent-downloads", TEXT_MAX_CONCURRENT_DOWNLOADS, "5", 1, -1, 'j');
        op.add_tag(TAG_BASIC);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L439: NumberOptionHandler "max-connection-per-server"
    {
        let mut op = NumberOptionHandler::new_with_args("max-connection-per-server", TEXT_MAX_CONNECTION_PER_SERVER, "1", 1, 16, 'x');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L451: UnitNumberOptionHandler "max-download-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("max-download-limit", TEXT_MAX_DOWNLOAD_LIMIT, "0", 0, -1, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L463: NumberOptionHandler "max-download-result"
    {
        let mut op = NumberOptionHandler::new_with_args("max-download-result", TEXT_MAX_DOWNLOAD_RESULT, "1000", 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L470: UnitNumberOptionHandler "max-mmap-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("max-mmap-limit", TEXT_MAX_MMAP_LIMIT, &util::itos(i64::MAX, false), 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L480: UnitNumberOptionHandler "max-overall-download-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("max-overall-download-limit", TEXT_MAX_OVERALL_DOWNLOAD_LIMIT, "0", 0, -1, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L490: NumberOptionHandler "max-resume-failure-tries"
    {
        let mut op = NumberOptionHandler::new_with_args("max-resume-failure-tries", TEXT_MAX_RESUME_FAILURE_TRIES, "0", 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L501: UnitNumberOptionHandler "min-split-size"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("min-split-size", TEXT_MIN_SPLIT_SIZE, "20M", 1_048_576, 1_073_741_824, 'k');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L513: ParameterOptionHandler "min-tls-version"
    {
        let mut op = ParameterOptionHandler::new_with_args("min-tls-version", TEXT_MIN_TLS_VERSION, A2_V_TLS12, vec![A2_V_TLS11.to_string(), A2_V_TLS12.to_string(), A2_V_TLS13.to_string()], '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L521: DefaultOptionHandler "multiple-interface"
    {
        let mut op = DefaultOptionHandler::new_with_args("multiple-interface", TEXT_MULTIPLE_INTERFACE, NO_DEFAULT_VALUE, "interface, IP address, hostname", ArgType::ReqArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L528: BooleanOptionHandler "no-conf"
    {
        let mut op = BooleanOptionHandler::new_with_args("no-conf", TEXT_NO_CONF, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L534: UnitNumberOptionHandler "no-file-allocation-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("no-file-allocation-limit", TEXT_NO_FILE_ALLOCATION_LIMIT, "5M", 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_FILE);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L544: LocalFilePathOptionHandler "on-download-complete"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("on-download-complete", TEXT_ON_DOWNLOAD_COMPLETE, NO_DEFAULT_VALUE, false, '\0', false, PATH_TO_COMMAND);
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HOOK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L553: LocalFilePathOptionHandler "on-download-error"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("on-download-error", TEXT_ON_DOWNLOAD_ERROR, NO_DEFAULT_VALUE, false, '\0', false, PATH_TO_COMMAND);
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HOOK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L562: LocalFilePathOptionHandler "on-download-pause"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("on-download-pause", TEXT_ON_DOWNLOAD_PAUSE, NO_DEFAULT_VALUE, false, '\0', false, PATH_TO_COMMAND);
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HOOK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L571: LocalFilePathOptionHandler "on-download-start"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("on-download-start", TEXT_ON_DOWNLOAD_START, NO_DEFAULT_VALUE, false, '\0', false, PATH_TO_COMMAND);
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HOOK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L580: LocalFilePathOptionHandler "on-download-stop"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("on-download-stop", TEXT_ON_DOWNLOAD_STOP, NO_DEFAULT_VALUE, false, '\0', false, PATH_TO_COMMAND);
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HOOK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L589: OptimizeConcurrentDownloadsOptionHandler "optimize-concurrent-downloads"
    {
        let mut op = OptimizeConcurrentDownloadsOptionHandler::new_with_args("optimize-concurrent-downloads", TEXT_OPTIMIZE_CONCURRENT_DOWNLOADS, A2_V_FALSE, '\x01');
        op.add_tag(TAG_ADVANCED);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L597: BooleanOptionHandler "parameterized-uri"
    {
        let mut op = BooleanOptionHandler::new_with_args("parameterized-uri", TEXT_PARAMETERIZED_URI, A2_V_FALSE, ArgType::OptArg, 'P');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L606: BooleanOptionHandler "pause"
    {
        let mut op = BooleanOptionHandler::new_with_args("pause", TEXT_PAUSE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_RPC);
        op.set_initial_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L614: BooleanOptionHandler "pause-metadata"
    {
        let mut op = BooleanOptionHandler::new_with_args("pause-metadata", TEXT_PAUSE_METADATA, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_RPC);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L625: BooleanOptionHandler "quiet"
    {
        let mut op = BooleanOptionHandler::new_with_args("quiet", TEXT_QUIET, A2_V_FALSE, ArgType::OptArg, 'q');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L631: BooleanOptionHandler "realtime-chunk-checksum"
    {
        let mut op = BooleanOptionHandler::new_with_args("realtime-chunk-checksum", TEXT_REALTIME_CHUNK_CHECKSUM, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_METALINK);
        op.add_tag(TAG_CHECKSUM);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L642: BooleanOptionHandler "remove-control-file"
    {
        let mut op = BooleanOptionHandler::new_with_args("remove-control-file", TEXT_REMOVE_CONTROL_FILE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L652: LocalFilePathOptionHandler "save-session"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("save-session", TEXT_SAVE_SESSION, NO_DEFAULT_VALUE, false, '\0', false, "");
        op.add_tag(TAG_ADVANCED);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L660: NumberOptionHandler "save-session-interval"
    {
        let mut op = NumberOptionHandler::new_with_args("save-session-interval", TEXT_SAVE_SESSION_INTERVAL, "0", 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L666: NumberOptionHandler "dscp"
    {
        let mut op = NumberOptionHandler::new_with_args("dscp", TEXT_DSCP, "0", 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L672: NumberOptionHandler "rlimit-nofile"
    {
        let mut op = NumberOptionHandler::new_with_args("rlimit-nofile", TEXT_RLIMIT_NOFILE, "1024", 1, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L689: BooleanOptionHandler "select-least-used-host"
    {
        let mut op = BooleanOptionHandler::new_with_args("select-least-used-host", NO_DESCRIPTION, A2_V_TRUE, ArgType::ReqArg, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L695: BooleanOptionHandler "show-console-readout"
    {
        let mut op = BooleanOptionHandler::new_with_args("show-console-readout", TEXT_SHOW_CONSOLE_READOUT, A2_V_TRUE, ArgType::ReqArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L701: UnitNumberOptionHandler "socket-recv-buffer-size"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("socket-recv-buffer-size", TEXT_SOCKET_RECV_BUFFER_SIZE, "0", 0, 16_777_216, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L708: BooleanOptionHandler "stderr"
    {
        let mut op = BooleanOptionHandler::new_with_args("stderr", TEXT_STDERR, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L715: NumberOptionHandler "stop"
    {
        let mut op = NumberOptionHandler::new_with_args("stop", TEXT_STOP, "0", 0, 2_147_483_647, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L721: NumberOptionHandler "stop-with-process"
    {
        let mut op = NumberOptionHandler::new_with_args("stop-with-process", TEXT_STOP_WITH_PROCESS, NO_DEFAULT_VALUE, 0, -1, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L727: NumberOptionHandler "summary-interval"
    {
        let mut op = NumberOptionHandler::new_with_args("summary-interval", TEXT_SUMMARY_INTERVAL, "60", 0, 2_147_483_647, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L733: BooleanOptionHandler "truncate-console-readout"
    {
        let mut op = BooleanOptionHandler::new_with_args("truncate-console-readout", TEXT_TRUNCATE_CONSOLE_READOUT, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L740: BooleanOptionHandler "rpc-allow-origin-all"
    {
        let mut op = BooleanOptionHandler::new_with_args("rpc-allow-origin-all", TEXT_RPC_ALLOW_ORIGIN_ALL, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L747: LocalFilePathOptionHandler "rpc-certificate"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("rpc-certificate", TEXT_RPC_CERTIFICATE, NO_DEFAULT_VALUE, false, '\0', true, "");
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L761: BooleanOptionHandler "rpc-listen-all"
    {
        let mut op = BooleanOptionHandler::new_with_args("rpc-listen-all", TEXT_RPC_LISTEN_ALL, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L768: NumberOptionHandler "rpc-listen-port"
    {
        let mut op = NumberOptionHandler::new_with_args("rpc-listen-port", TEXT_RPC_LISTEN_PORT, "6800", 1024, 65_535, '\0');
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L774: UnitNumberOptionHandler "rpc-max-request-size"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("rpc-max-request-size", TEXT_RPC_MAX_REQUEST_SIZE, "2M", 0, -1, '\0');
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L780: LocalFilePathOptionHandler "rpc-private-key"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("rpc-private-key", TEXT_RPC_PRIVATE_KEY, NO_DEFAULT_VALUE, false, '\0', true, "");
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L786: BooleanOptionHandler "rpc-save-upload-metadata"
    {
        let mut op = BooleanOptionHandler::new_with_args("rpc-save-upload-metadata", TEXT_RPC_SAVE_UPLOAD_METADATA, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_RPC);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L795: DefaultOptionHandler "rpc-secret"
    {
        let mut op = DefaultOptionHandler::new_with_args("rpc-secret", TEXT_RPC_SECRET, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_RPC);
        op.set_erase_after_parse(true);
        op.set_allow_empty(false);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L802: BooleanOptionHandler "rpc-secure"
    {
        let mut op = BooleanOptionHandler::new_with_args("rpc-secure", TEXT_RPC_SECURE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_RPC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L808: DeprecatedOptionHandler "rpc-user"
    {
        let mut op = DeprecatedOptionHandler::new_with_args(Box::new(DefaultOptionHandler::new_with_args("rpc-user", TEXT_RPC_USER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0')), None, true, "Migrate to --rpc-secret option as soon as possible.".to_string());
        op.add_tag(TAG_RPC);
        op.set_erase_after_parse(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L816: DeprecatedOptionHandler "rpc-passwd"
    {
        let mut op = DeprecatedOptionHandler::new_with_args(Box::new(DefaultOptionHandler::new_with_args("rpc-passwd", TEXT_RPC_PASSWD, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0')), None, true, String::new());
        op.add_tag(TAG_RPC);
        op.set_erase_after_parse(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L825: ChecksumOptionHandler "checksum"
    {
        let mut op = ChecksumOptionHandler::new_with_args("checksum", TEXT_CHECKSUM, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_CHECKSUM);
        op.set_initial_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L834: NumberOptionHandler "connect-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("connect-timeout", TEXT_CONNECT_TIMEOUT, "60", 1, 600, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L844: BooleanOptionHandler "dry-run"
    {
        let mut op = BooleanOptionHandler::new_with_args("dry-run", TEXT_DRY_RUN, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L853: UnitNumberOptionHandler "lowest-speed-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("lowest-speed-limit", TEXT_LOWEST_SPEED_LIMIT, "0", 0, -1, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L863: NumberOptionHandler "max-file-not-found"
    {
        let mut op = NumberOptionHandler::new_with_args("max-file-not-found", TEXT_MAX_FILE_NOT_FOUND, "0", 0, -1, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L873: NumberOptionHandler "max-tries"
    {
        let mut op = NumberOptionHandler::new_with_args("max-tries", TEXT_MAX_TRIES, "5", 0, -1, 'm');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L883: BooleanOptionHandler "no-netrc"
    {
        let mut op = BooleanOptionHandler::new_with_args("no-netrc", TEXT_NO_NETRC, A2_V_FALSE, ArgType::OptArg, 'n');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L893: LocalFilePathOptionHandler "out"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("out", TEXT_OUT, NO_DEFAULT_VALUE, false, 'o', false, "");
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_FILE);
        op.set_initial_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L905: UnitNumberOptionHandler "piece-length"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("piece-length", TEXT_PIECE_LENGTH, "1M", 1_048_576, 1_073_741_824, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L915: BooleanOptionHandler "remote-time"
    {
        let mut op = BooleanOptionHandler::new_with_args("remote-time", TEXT_REMOTE_TIME, A2_V_FALSE, ArgType::OptArg, 'R');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L926: NumberOptionHandler "retry-wait"
    {
        let mut op = NumberOptionHandler::new_with_args("retry-wait", TEXT_RETRY_WAIT, "0", 0, 600, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L936: BooleanOptionHandler "reuse-uri"
    {
        let mut op = BooleanOptionHandler::new_with_args("reuse-uri", TEXT_REUSE_URI, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L946: LocalFilePathOptionHandler "server-stat-if"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("server-stat-if", TEXT_SERVER_STAT_IF, NO_DEFAULT_VALUE, false, '\0', false, "");
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L954: LocalFilePathOptionHandler "server-stat-of"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("server-stat-of", TEXT_SERVER_STAT_OF, NO_DEFAULT_VALUE, false, '\0', false, "");
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L963: NumberOptionHandler "server-stat-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("server-stat-timeout", TEXT_SERVER_STAT_TIMEOUT, "86400", 0, 2_147_483_647, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L971: NumberOptionHandler "split"
    {
        let mut op = NumberOptionHandler::new_with_args("split", TEXT_SPLIT, "5", 1, -1, 's');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L982: NumberOptionHandler "startup-idle-time"
    {
        let mut op = NumberOptionHandler::new_with_args("startup-idle-time", NO_DESCRIPTION, "10", 1, 60, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L988: ParameterOptionHandler "stream-piece-selector"
    {
        let mut op = ParameterOptionHandler::new_with_args("stream-piece-selector", TEXT_STREAM_PIECE_SELECTOR, A2_V_DEFAULT, vec![A2_V_DEFAULT.to_string(), V_INORDER.to_string(), A2_V_RANDOM.to_string(), A2_V_GEOM.to_string()], '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L999: NumberOptionHandler "timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("timeout", TEXT_TIMEOUT, "60", 1, 600, 't');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1009: ParameterOptionHandler "uri-selector"
    {
        let mut op = ParameterOptionHandler::new_with_args("uri-selector", TEXT_URI_SELECTOR, V_FEEDBACK, vec![V_INORDER.to_string(), V_FEEDBACK.to_string(), V_ADAPTIVE.to_string()], '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1021: LocalFilePathOptionHandler "ca-certificate"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("ca-certificate", TEXT_CA_CERTIFICATE, "", false, '\0', false, "");
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1034: DefaultOptionHandler "certificate"  // conditional #ifdef branch resolved; see module docs
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("certificate", TEXT_CERTIFICATE, NO_DEFAULT_VALUE, false, '\0', true, "");
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1048: BooleanOptionHandler "check-certificate"
    {
        let mut op = BooleanOptionHandler::new_with_args("check-certificate", TEXT_CHECK_CERTIFICATE, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1056: BooleanOptionHandler "content-disposition-default-utf8"
    {
        let mut op = BooleanOptionHandler::new_with_args("content-disposition-default-utf8", TEXT_CONTENT_DISPOSITION_DEFAULT_UTF8, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1068: BooleanOptionHandler "enable-http-keep-alive"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-http-keep-alive", TEXT_ENABLE_HTTP_KEEP_ALIVE, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1078: BooleanOptionHandler "enable-http-pipelining"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-http-pipelining", TEXT_ENABLE_HTTP_PIPELINING, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1088: CumulativeOptionHandler "header"
    {
        let mut op = CumulativeOptionHandler::new_with_args("header", TEXT_HEADER, NO_DEFAULT_VALUE, "\n", "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_cumulative(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1098: BooleanOptionHandler "http-accept-gzip"
    {
        let mut op = BooleanOptionHandler::new_with_args("http-accept-gzip", TEXT_HTTP_ACCEPT_GZIP, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1108: BooleanOptionHandler "http-auth-challenge"
    {
        let mut op = BooleanOptionHandler::new_with_args("http-auth-challenge", TEXT_HTTP_AUTH_CHALLENGE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1118: BooleanOptionHandler "http-no-cache"
    {
        let mut op = BooleanOptionHandler::new_with_args("http-no-cache", TEXT_HTTP_NO_CACHE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1128: DefaultOptionHandler "http-passwd"
    {
        let mut op = DefaultOptionHandler::new_with_args("http-passwd", TEXT_HTTP_PASSWD, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_HTTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1139: DefaultOptionHandler "http-user"
    {
        let mut op = DefaultOptionHandler::new_with_args("http-user", TEXT_HTTP_USER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_HTTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1149: LocalFilePathOptionHandler "load-cookies"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("load-cookies", TEXT_LOAD_COOKIES, NO_DEFAULT_VALUE, false, '\0', false, "");
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_COOKIE);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1158: NumberOptionHandler "max-http-pipelining"
    {
        let mut op = NumberOptionHandler::new_with_args("max-http-pipelining", NO_DESCRIPTION, "2", 1, 8, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1164: DefaultOptionHandler "metalink-location"
    {
        let mut op = DefaultOptionHandler::new_with_args("metalink-location", TEXT_METALINK_LOCATION, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1173: LocalFilePathOptionHandler "private-key"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("private-key", TEXT_PRIVATE_KEY, NO_DEFAULT_VALUE, false, '\0', false, "");
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1181: DefaultOptionHandler "referer"
    {
        let mut op = DefaultOptionHandler::new_with_args("referer", TEXT_REFERER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1189: LocalFilePathOptionHandler "save-cookies"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("save-cookies", TEXT_SAVE_COOKIES, NO_DEFAULT_VALUE, false, '\0', false, "");
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_COOKIE);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1198: BooleanOptionHandler "use-head"
    {
        let mut op = BooleanOptionHandler::new_with_args("use-head", TEXT_USE_HEAD, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1207: BooleanOptionHandler "no-want-digest-header"
    {
        let mut op = BooleanOptionHandler::new_with_args("no-want-digest-header", TEXT_NO_WANT_DIGEST_HEADER, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1217: DefaultOptionHandler "user-agent"
    {
        let mut op = DefaultOptionHandler::new_with_args("user-agent", TEXT_USER_AGENT, &format!("aria2/{}", PACKAGE_VERSION), "", ArgType::ReqArg, 'U');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1228: DefaultOptionHandler "ftp-passwd"
    {
        let mut op = DefaultOptionHandler::new_with_args("ftp-passwd", TEXT_FTP_PASSWD, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1239: BooleanOptionHandler "ftp-pasv"
    {
        let mut op = BooleanOptionHandler::new_with_args("ftp-pasv", TEXT_FTP_PASV, A2_V_TRUE, ArgType::OptArg, 'p');
        op.add_tag(TAG_FTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1248: BooleanOptionHandler "ftp-reuse-connection"
    {
        let mut op = BooleanOptionHandler::new_with_args("ftp-reuse-connection", TEXT_FTP_REUSE_CONNECTION, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_FTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1258: ParameterOptionHandler "ftp-type"
    {
        let mut op = ParameterOptionHandler::new_with_args("ftp-type", TEXT_FTP_TYPE, V_BINARY, vec![V_BINARY.to_string(), V_ASCII.to_string()], '\0');
        op.add_tag(TAG_FTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1267: DefaultOptionHandler "ftp-user"
    {
        let mut op = DefaultOptionHandler::new_with_args("ftp-user", TEXT_FTP_USER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_FTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1277: ChecksumOptionHandler "ssh-host-key-md"
    {
        let mut op = ChecksumOptionHandler::new_with_acceptable_types("ssh-host-key-md", TEXT_SSH_HOST_KEY_MD, vec!["sha-1".to_string(), "md5".to_string()], '\0');
        op.add_tag(TAG_FTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1286: LocalFilePathOptionHandler "netrc-path"
    {
        let op = LocalFilePathOptionHandler::new_with_args("netrc-path", TEXT_NETRC_PATH, &format!("{}/.netrc", home_dir()), false, '\0', false, "");
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1293: HttpProxyOptionHandler "http-proxy"
    {
        let mut op = HttpProxyOptionHandler::new_with_args("http-proxy", TEXT_HTTP_PROXY, NO_DEFAULT_VALUE, '\0');
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1302: DefaultOptionHandler "http-proxy-passwd"
    {
        let mut op = DefaultOptionHandler::new_with_args("http-proxy-passwd", TEXT_HTTP_PROXY_PASSWD, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1312: DefaultOptionHandler "http-proxy-user"
    {
        let mut op = DefaultOptionHandler::new_with_args("http-proxy-user", TEXT_HTTP_PROXY_USER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_HTTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1322: HttpProxyOptionHandler "https-proxy"
    {
        let mut op = HttpProxyOptionHandler::new_with_args("https-proxy", TEXT_HTTPS_PROXY, NO_DEFAULT_VALUE, '\0');
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1332: DefaultOptionHandler "https-proxy-passwd"
    {
        let mut op = DefaultOptionHandler::new_with_args("https-proxy-passwd", TEXT_HTTPS_PROXY_PASSWD, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1343: DefaultOptionHandler "https-proxy-user"
    {
        let mut op = DefaultOptionHandler::new_with_args("https-proxy-user", TEXT_HTTPS_PROXY_USER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1354: HttpProxyOptionHandler "ftp-proxy"
    {
        let mut op = HttpProxyOptionHandler::new_with_args("ftp-proxy", TEXT_FTP_PROXY, NO_DEFAULT_VALUE, '\0');
        op.add_tag(TAG_FTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1363: DefaultOptionHandler "ftp-proxy-passwd"
    {
        let mut op = DefaultOptionHandler::new_with_args("ftp-proxy-passwd", TEXT_FTP_PROXY_PASSWD, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_FTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1373: DefaultOptionHandler "ftp-proxy-user"
    {
        let mut op = DefaultOptionHandler::new_with_args("ftp-proxy-user", TEXT_FTP_PROXY_USER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_FTP);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1383: HttpProxyOptionHandler "all-proxy"
    {
        let mut op = HttpProxyOptionHandler::new_with_args("all-proxy", TEXT_ALL_PROXY, NO_DEFAULT_VALUE, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1394: DefaultOptionHandler "all-proxy-passwd"
    {
        let mut op = DefaultOptionHandler::new_with_args("all-proxy-passwd", TEXT_ALL_PROXY_PASSWD, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1406: DefaultOptionHandler "all-proxy-user"
    {
        let mut op = DefaultOptionHandler::new_with_args("all-proxy-user", TEXT_ALL_PROXY_USER, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        op.set_erase_after_parse(true);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1418: DefaultOptionHandler "no-proxy"
    {
        let mut op = DefaultOptionHandler::new_with_args("no-proxy", TEXT_NO_PROXY, NO_DEFAULT_VALUE, "HOSTNAME,DOMAIN,NETWORK/CIDR", ArgType::ReqArg, '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.add_tag(TAG_HTTPS);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1430: ParameterOptionHandler "proxy-method"
    {
        let mut op = ParameterOptionHandler::new_with_args("proxy-method", TEXT_PROXY_METHOD, V_GET, vec![V_GET.to_string(), V_TUNNEL.to_string()], '\0');
        op.add_tag(TAG_FTP);
        op.add_tag(TAG_HTTP);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1442: IntegerRangeOptionHandler "select-file"
    {
        let mut op = IntegerRangeOptionHandler::new_with_args("select-file", TEXT_SELECT_FILE, NO_DEFAULT_VALUE, 1, 1_048_576, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1451: BooleanOptionHandler "show-files"
    {
        let mut op = BooleanOptionHandler::new_with_args("show-files", TEXT_SHOW_FILES, A2_V_FALSE, ArgType::OptArg, 'S');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        op.add_tag(TAG_METALINK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1463: BooleanOptionHandler "bt-detach-seed-only"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-detach-seed-only", TEXT_BT_DETACH_SEED_ONLY, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1470: BooleanOptionHandler "bt-enable-hook-after-hash-check"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-enable-hook-after-hash-check", TEXT_BT_ENABLE_HOOK_AFTER_HASH_CHECK, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1481: BooleanOptionHandler "bt-enable-lpd"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-enable-lpd", TEXT_BT_ENABLE_LPD, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1491: DefaultOptionHandler "bt-exclude-tracker"
    {
        let mut op = DefaultOptionHandler::new_with_args("bt-exclude-tracker", TEXT_BT_EXCLUDE_TRACKER, NO_DESCRIPTION, "URI,... or *", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1502: DefaultOptionHandler "bt-external-ip"
    {
        let mut op = DefaultOptionHandler::new_with_args("bt-external-ip", TEXT_BT_EXTERNAL_IP, NO_DEFAULT_VALUE, "a numeric IP address", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1512: BooleanOptionHandler "bt-force-encryption"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-force-encryption", TEXT_BT_FORCE_ENCRYPTION, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1522: NumberOptionHandler "bt-keep-alive-interval"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-keep-alive-interval", NO_DESCRIPTION, "120", 1, 120, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1528: BooleanOptionHandler "bt-hash-check-seed"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-hash-check-seed", TEXT_BT_HASH_CHECK_SEED, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.add_tag(TAG_CHECKSUM);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1539: BooleanOptionHandler "bt-load-saved-metadata"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-load-saved-metadata", TEXT_BT_LOAD_SAVED_METADATA, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1549: DefaultOptionHandler "bt-lpd-interface"
    {
        let mut op = DefaultOptionHandler::new_with_args("bt-lpd-interface", TEXT_BT_LPD_INTERFACE, NO_DEFAULT_VALUE, "interface, IP address", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1556: NumberOptionHandler "bt-max-open-files"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-max-open-files", TEXT_BT_MAX_OPEN_FILES, "100", 1, -1, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1563: NumberOptionHandler "bt-max-peers"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-max-peers", TEXT_BT_MAX_PEERS, "55", 0, -1, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1573: BooleanOptionHandler "bt-metadata-only"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-metadata-only", TEXT_BT_METADATA_ONLY, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1583: ParameterOptionHandler "bt-min-crypto-level"
    {
        let mut op = ParameterOptionHandler::new_with_args("bt-min-crypto-level", TEXT_BT_MIN_CRYPTO_LEVEL, V_PLAIN, vec![V_PLAIN.to_string(), V_ARC4.to_string()], '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1593: PrioritizePieceOptionHandler "bt-prioritize-piece"
    {
        let mut op = PrioritizePieceOptionHandler::new_with_args("bt-prioritize-piece", TEXT_BT_PRIORITIZE_PIECE, NO_DEFAULT_VALUE, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1602: BooleanOptionHandler "bt-remove-unselected-file"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-remove-unselected-file", TEXT_BT_REMOVE_UNSELECTED_FILE, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1613: UnitNumberOptionHandler "bt-request-peer-speed-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("bt-request-peer-speed-limit", TEXT_BT_REQUEST_PEER_SPEED_LIMIT, "50K", 0, -1, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1624: BooleanOptionHandler "bt-require-crypto"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-require-crypto", TEXT_BT_REQUIRE_CRYPTO, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1634: NumberOptionHandler "bt-request-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-request-timeout", NO_DESCRIPTION, "60", 1, 600, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1640: BooleanOptionHandler "bt-seed-unverified"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-seed-unverified", TEXT_BT_SEED_UNVERIFIED, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1650: BooleanOptionHandler "bt-save-metadata"
    {
        let mut op = BooleanOptionHandler::new_with_args("bt-save-metadata", TEXT_BT_SAVE_METADATA, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1660: NumberOptionHandler "bt-stop-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-stop-timeout", TEXT_BT_STOP_TIMEOUT, "0", 0, -1, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1669: NumberOptionHandler "bt-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-timeout", NO_DESCRIPTION, "180", 1, 600, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1675: DefaultOptionHandler "bt-tracker"
    {
        let mut op = DefaultOptionHandler::new_with_args("bt-tracker", TEXT_BT_TRACKER, NO_DESCRIPTION, "URI,...", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1684: NumberOptionHandler "bt-tracker-connect-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-tracker-connect-timeout", TEXT_BT_TRACKER_CONNECT_TIMEOUT, "60", 1, 600, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1694: NumberOptionHandler "bt-tracker-interval"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-tracker-interval", TEXT_BT_TRACKER_INTERVAL, "0", 0, -1, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1703: NumberOptionHandler "bt-tracker-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("bt-tracker-timeout", TEXT_BT_TRACKER_TIMEOUT, "60", 1, 600, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1712: HostPortOptionHandler "dht-entry-point"
    {
        let mut op = HostPortOptionHandler::new_with_args("dht-entry-point", TEXT_DHT_ENTRY_POINT, NO_DEFAULT_VALUE, "dht-entry-point-host", "dht-entry-point-port", '\0');
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1719: HostPortOptionHandler "dht-entry-point6"
    {
        let mut op = HostPortOptionHandler::new_with_args("dht-entry-point6", TEXT_DHT_ENTRY_POINT6, NO_DEFAULT_VALUE, "dht-entry-point-host6", "dht-entry-point-port6", '\0');
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1726: LocalFilePathOptionHandler "dht-file-path"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("dht-file-path", TEXT_DHT_FILE_PATH, &dht_file(false), false, '\0', false, "");
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1733: LocalFilePathOptionHandler "dht-file-path6"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("dht-file-path6", TEXT_DHT_FILE_PATH6, &dht_file(true), false, '\0', false, "");
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1740: DefaultOptionHandler "dht-listen-addr"
    {
        let mut op = DefaultOptionHandler::new_with_args("dht-listen-addr", NO_DESCRIPTION, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.hide();
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1748: DefaultOptionHandler "dht-listen-addr6"
    {
        let mut op = DefaultOptionHandler::new_with_args("dht-listen-addr6", TEXT_DHT_LISTEN_ADDR6, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1755: IntegerRangeOptionHandler "dht-listen-port"
    {
        let mut op = IntegerRangeOptionHandler::new_with_args("dht-listen-port", TEXT_DHT_LISTEN_PORT, "6881-6999", 1024, 65_535, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1763: NumberOptionHandler "dht-message-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("dht-message-timeout", TEXT_DHT_MESSAGE_TIMEOUT, "10", 1, 60, '\0');
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1769: BooleanOptionHandler "enable-dht"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-dht", TEXT_ENABLE_DHT, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1776: BooleanOptionHandler "enable-dht6"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-dht6", TEXT_ENABLE_DHT6, A2_V_FALSE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1784: BooleanOptionHandler "enable-peer-exchange"
    {
        let mut op = BooleanOptionHandler::new_with_args("enable-peer-exchange", TEXT_ENABLE_PEER_EXCHANGE, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1794: ParameterOptionHandler "follow-torrent"
    {
        let mut op = ParameterOptionHandler::new_with_args("follow-torrent", TEXT_FOLLOW_TORRENT, A2_V_TRUE, vec![A2_V_TRUE.to_string(), V_MEM.to_string(), A2_V_FALSE.to_string()], '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1804: IndexOutOptionHandler "index-out"
    {
        let mut op = IndexOutOptionHandler::new_with_args("index-out", TEXT_INDEX_OUT, 'O');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_cumulative(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1813: IntegerRangeOptionHandler "listen-port"
    {
        let mut op = IntegerRangeOptionHandler::new_with_args("listen-port", TEXT_LISTEN_PORT, "6881-6999", 1024, 65_535, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1820: UnitNumberOptionHandler "max-overall-upload-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("max-overall-upload-limit", TEXT_MAX_OVERALL_UPLOAD_LIMIT, "0", 0, -1, '\0');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1828: UnitNumberOptionHandler "max-upload-limit"
    {
        let mut op = UnitNumberOptionHandler::new_with_args("max-upload-limit", TEXT_MAX_UPLOAD_LIMIT, "0", 0, -1, 'u');
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1839: LocalFilePathOptionHandler "on-bt-download-complete"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("on-bt-download-complete", TEXT_ON_BT_DOWNLOAD_COMPLETE, NO_DEFAULT_VALUE, false, '\0', false, PATH_TO_COMMAND);
        op.add_tag(TAG_ADVANCED);
        op.add_tag(TAG_HOOK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1849: NumberOptionHandler "peer-connection-timeout"
    {
        let mut op = NumberOptionHandler::new_with_args("peer-connection-timeout", NO_DESCRIPTION, "20", 1, 600, '\0');
        op.hide();
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1859: DefaultOptionHandler "peer-id-prefix"
    {
        let mut op = DefaultOptionHandler::new_with_args(
            "peer-id-prefix",
            TEXT_PEER_ID_PREFIX,
            &peer_id_prefix(),
            "",
            ArgType::ReqArg,
            '\0',
        );
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1865: DefaultOptionHandler "peer-agent"
    {
        let mut op = DefaultOptionHandler::new_with_args("peer-agent", TEXT_PEER_AGENT, &format!("aria2/{}", PACKAGE_VERSION), "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1871: FloatNumberOptionHandler "seed-time"
    {
        let mut op = FloatNumberOptionHandler::new_with_args("seed-time", TEXT_SEED_TIME, NO_DEFAULT_VALUE, 0.0, -1.0, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1880: FloatNumberOptionHandler "seed-ratio"
    {
        let mut op = FloatNumberOptionHandler::new_with_args("seed-ratio", TEXT_SEED_RATIO, "1.0", 0.0, -1.0, '\0');
        op.add_tag(TAG_BITTORRENT);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1889: LocalFilePathOptionHandler "torrent-file"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("torrent-file", TEXT_TORRENT_FILE, NO_DEFAULT_VALUE, false, 'T', true, "");
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_BITTORRENT);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1899: ParameterOptionHandler "follow-metalink"
    {
        let mut op = ParameterOptionHandler::new_with_args("follow-metalink", TEXT_FOLLOW_METALINK, A2_V_TRUE, vec![A2_V_TRUE.to_string(), V_MEM.to_string(), A2_V_FALSE.to_string()], '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1909: DefaultOptionHandler "metalink-base-uri"
    {
        let mut op = DefaultOptionHandler::new_with_args("metalink-base-uri", TEXT_METALINK_BASE_URI, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1917: BooleanOptionHandler "metalink-enable-unique-protocol"
    {
        let mut op = BooleanOptionHandler::new_with_args("metalink-enable-unique-protocol", TEXT_METALINK_ENABLE_UNIQUE_PROTOCOL, A2_V_TRUE, ArgType::OptArg, '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1928: LocalFilePathOptionHandler "metalink-file"
    {
        let mut op = LocalFilePathOptionHandler::new_with_args("metalink-file", TEXT_METALINK_FILE, NO_DEFAULT_VALUE, true, 'M', true, "");
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_METALINK);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1935: DefaultOptionHandler "metalink-language"
    {
        let mut op = DefaultOptionHandler::new_with_args("metalink-language", TEXT_METALINK_LANGUAGE, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1944: DefaultOptionHandler "metalink-os"
    {
        let mut op = DefaultOptionHandler::new_with_args("metalink-os", TEXT_METALINK_OS, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1953: ParameterOptionHandler "metalink-preferred-protocol"
    {
        let mut op = ParameterOptionHandler::new_with_args("metalink-preferred-protocol", TEXT_METALINK_PREFERRED_PROTOCOL, V_NONE, vec![V_HTTP.to_string(), V_HTTPS.to_string(), V_FTP.to_string(), V_NONE.to_string()], '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1963: DefaultOptionHandler "metalink-version"
    {
        let mut op = DefaultOptionHandler::new_with_args("metalink-version", TEXT_METALINK_VERSION, NO_DEFAULT_VALUE, "", ArgType::ReqArg, '\0');
        op.add_tag(TAG_METALINK);
        op.set_initial_option(true);
        op.set_change_global_option(true);
        op.set_change_option_for_reserved(true);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1974: DefaultOptionHandler "version"
    {
        let mut op = DefaultOptionHandler::new_with_args("version", TEXT_VERSION, NO_DEFAULT_VALUE, "", ArgType::NoArg, 'v');
        op.add_tag(TAG_BASIC);
        handlers.push(Box::new(op));
    }
    // C++ OptionHandlerFactory.cc L1988: DefaultOptionHandler "help"
    {
        let mut op = DefaultOptionHandler::new_with_args(
            "help",
            TEXT_HELP,
            str_help_tag(TAG_BASIC),
            &help_possible_values(),
            ArgType::OptArg,
            'h',
        );
        op.add_tag(TAG_BASIC);
        op.add_tag(TAG_HELP);
        handlers.push(Box::new(op));
    }
    handlers
}

/// Builds an [`OptionParser`] pre-loaded with every registered handler,
/// mirroring the C++ `OptionParser parser;
/// parser.setOptionHandlers(OptionHandlerFactory::createOptionHandlers());`
/// setup.
pub fn create_option_parser() -> OptionParser {
    let mut parser = OptionParser::new();
    parser.set_option_handlers(create_option_handlers());
    parser
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help_tags::{
        str_help_tag, TAG_ADVANCED, TAG_BASIC, TAG_BITTORRENT, TAG_DEPRECATED, TAG_FILE,
        TAG_HELP, TAG_RPC,
    };
    use crate::option_handler::{ArgType, NO_DEFAULT_VALUE, NO_DESCRIPTION};
    use crate::prefs::k2p;

    /// Look up a handler by its pref keyword.
    fn handler<'a>(handlers: &'a [Box<dyn OptionHandler>], name: &str) -> &'a dyn OptionHandler {
        for h in handlers {
            if h.get_name() == name {
                return h.as_ref();
            }
        }
        panic!("handler '{}' is not registered", name);
    }

    /// The C++ factory registers exactly 207 handlers. The often-quoted
    /// "211 options" counts the four HostPort sub-prefs
    /// (`dht-entry-point-host`/`-port`/`-host6`/`-port6`), which the two
    /// HostPortOptionHandler instances write but which have no handler of
    /// their own: 207 + 4 = 211. (The prefs table additionally holds
    /// `max-downloads` and `optimize-concurrent-downloads-coeffA/B`, which
    /// the factory never references: 214 - 3 = 211.)
    #[test]
    fn test_registration_count() {
        let handlers = create_option_handlers();
        assert_eq!(handlers.len(), 207);
    }

    #[test]
    fn test_hidden_count() {
        let handlers = create_option_handlers();
        let mut hidden: Vec<&str> = handlers
            .iter()
            .filter(|h| h.is_hidden())
            .map(|h| h.get_name())
            .collect();
        assert_eq!(hidden.len(), 9);
        hidden.sort_unstable();
        assert_eq!(
            hidden,
            vec![
                "bt-keep-alive-interval",
                "bt-request-timeout",
                "bt-timeout",
                "dht-listen-addr",
                "dns-timeout",
                "max-http-pipelining",
                "peer-connection-timeout",
                "select-least-used-host",
                "startup-idle-time",
            ]
        );
    }

    #[test]
    fn test_short_option_count() {
        let handlers = create_option_handlers();
        let shorts: Vec<char> = handlers
            .iter()
            .filter(|h| h.get_short_name() != '\0')
            .map(|h| h.get_short_name())
            .collect();
        // 28 handlers carry a printable short option; the 29th is
        // optimize-concurrent-downloads, which C++ accidentally assigns
        // shortName = OPT_ARG (= '\x01').
        assert_eq!(shorts.len(), 29);
        let mut sorted = shorts.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 29);
        assert!(shorts.contains(&'\x01'));
    }

    /// Every registered keyword must resolve to a real pref id; an unknown
    /// keyword would collide with the null-pref slot 0 in the parser.
    #[test]
    fn test_all_names_map_to_pref_ids() {
        let handlers = create_option_handlers();
        for h in &handlers {
            assert_ne!(
                k2p(h.get_name()).i,
                0,
                "'{}' is not a known pref keyword",
                h.get_name()
            );
        }
    }

    #[test]
    fn test_allow_overwrite_metadata() {
        let handlers = create_option_handlers();
        let h = handler(&handlers, "allow-overwrite");
        assert_eq!(h.get_default_value(), A2_V_FALSE);
        assert_eq!(h.get_arg_type(), ArgType::OptArg);
        assert!(h.has_tag(TAG_ADVANCED));
        assert!(h.has_tag(TAG_FILE));
        assert!(h.get_initial_option());
        assert!(h.get_change_global_option());
        assert!(h.get_change_option_for_reserved());
        assert!(!h.get_erase_after_parse());
        assert!(!h.is_hidden());
    }

    #[test]
    fn test_dht_entry_point_host_port() {
        let handlers = create_option_handlers();
        for name in ["dht-entry-point", "dht-entry-point6"] {
            let h = handler(&handlers, name);
            assert_eq!(h.get_arg_type(), ArgType::ReqArg);
            assert_eq!(h.get_default_value(), NO_DEFAULT_VALUE);
            assert_eq!(h.create_possible_values_string(), "HOST:PORT");
            assert!(h.has_tag(TAG_BITTORRENT));
        }
        // The sub-prefs written by these handlers exist in the prefs table.
        for sub in [
            "dht-entry-point-host",
            "dht-entry-point-port",
            "dht-entry-point-host6",
            "dht-entry-point-port6",
        ] {
            assert_ne!(k2p(sub).i, 0, "'{}' missing from prefs table", sub);
        }
    }

    #[test]
    fn test_dir_defaults_to_current_dir() {
        let handlers = create_option_handlers();
        let h = handler(&handlers, "dir");
        assert_eq!(h.get_default_value(), File::get_current_dir());
        assert_eq!(h.create_possible_values_string(), PATH_TO_DIR);
        assert_eq!(h.get_short_name(), 'd');
    }

    #[test]
    fn test_version_and_help() {
        let handlers = create_option_handlers();
        let v = handler(&handlers, "version");
        assert_eq!(v.get_arg_type(), ArgType::NoArg);
        assert_eq!(v.get_short_name(), 'v');
        let h = handler(&handlers, "help");
        assert_eq!(h.get_short_name(), 'h');
        assert_eq!(h.get_default_value(), str_help_tag(TAG_BASIC));
        assert_eq!(h.create_possible_values_string(), help_possible_values());
        assert!(h.has_tag(TAG_BASIC));
        assert!(h.has_tag(TAG_HELP));
    }

    #[test]
    fn test_rpc_secret_erased_and_non_empty() {
        let handlers = create_option_handlers();
        let h = handler(&handlers, "rpc-secret");
        assert!(h.has_tag(TAG_RPC));
        assert!(h.get_erase_after_parse());
        // C++ setAllowEmpty(false): an empty value must be rejected. The
        // parse-level wrapper hides the cause behind what(), so check the
        // full stack trace.
        let mut opts = Options::new();
        let err = h.parse(&mut opts, "").unwrap_err();
        assert!(err.stack_trace().contains("Empty string"));
        h.parse(&mut opts, "s3cr3t").unwrap();
        assert_eq!(opts.get_str("rpc-secret"), "s3cr3t");
    }

    #[test]
    fn test_deprecated_options() {
        let handlers = create_option_handlers();
        for name in ["enable-async-dns6", "rpc-user", "rpc-passwd"] {
            let h = handler(&handlers, name);
            assert!(h.has_tag(TAG_DEPRECATED), "{} lacks TAG_DEPRECATED", name);
        }
        // Only the RPC credentials are erased after parse in C++;
        // enable-async-dns6 is not.
        for name in ["rpc-user", "rpc-passwd"] {
            assert!(
                handler(&handlers, name).get_erase_after_parse(),
                "{} not erased after parse",
                name
            );
        }
        assert!(!handler(&handlers, "enable-async-dns6").get_erase_after_parse());
    }

    #[test]
    fn test_header_is_cumulative() {
        let handlers = create_option_handlers();
        let h = handler(&handlers, "header");
        assert!(h.get_cumulative());
        assert!(h.get_initial_option());
        assert!(h.get_change_global_option());
        assert!(h.get_change_option_for_reserved());
    }

    #[test]
    fn test_version_dependent_defaults() {
        let handlers = create_option_handlers();
        let expected_agent = format!("aria2/{}", PACKAGE_VERSION);
        assert_eq!(handler(&handlers, "user-agent").get_default_value(), expected_agent);
        assert_eq!(handler(&handlers, "peer-agent").get_default_value(), expected_agent);
        assert_eq!(handler(&handlers, "peer-id-prefix").get_default_value(), "A2-1-37-0-");
    }

    #[test]
    fn test_event_poll() {
        let handlers = create_option_handlers();
        let h = handler(&handlers, "event-poll");
        assert_eq!(h.get_default_value(), V_SELECT);
        assert_eq!(
            h.create_possible_values_string(),
            "epoll, kqueue, port, libuv, poll, select"
        );
    }

    #[test]
    fn test_file_allocation() {
        let handlers = create_option_handlers();
        let h = handler(&handlers, "file-allocation");
        assert_eq!(h.get_default_value(), V_PREALLOC);
        assert_eq!(h.create_possible_values_string(), "none, prealloc, trunc, falloc");
        assert_eq!(h.get_short_name(), 'a');
    }

    #[test]
    fn test_log_levels() {
        let handlers = create_option_handlers();
        let levels = "debug, info, notice, warn, error";
        let ll = handler(&handlers, "log-level");
        assert_eq!(ll.get_default_value(), V_DEBUG);
        assert_eq!(ll.create_possible_values_string(), levels);
        let cl = handler(&handlers, "console-log-level");
        assert_eq!(cl.get_default_value(), V_NOTICE);
        assert_eq!(cl.create_possible_values_string(), levels);
    }

    #[test]
    fn test_bt_tracker_quirks_preserved() {
        let handlers = create_option_handlers();
        // C++ passes NO_DESCRIPTION as the *default value* of these two.
        let t = handler(&handlers, "bt-tracker");
        assert_eq!(t.get_default_value(), NO_DESCRIPTION);
        assert_eq!(t.create_possible_values_string(), "URI,...");
        let e = handler(&handlers, "bt-exclude-tracker");
        assert_eq!(e.get_default_value(), NO_DESCRIPTION);
        assert_eq!(e.create_possible_values_string(), "URI,... or *");
    }

    #[test]
    fn test_optimize_concurrent_downloads_short_name_quirk() {
        let handlers = create_option_handlers();
        let h = handler(&handlers, "optimize-concurrent-downloads");
        // C++ passes OptionHandler::OPT_ARG (= 1) as the shortName argument.
        assert_eq!(h.get_short_name(), '\x01');
        assert_eq!(h.get_arg_type(), ArgType::OptArg);
    }

    #[test]
    fn test_create_option_parser() {
        let parser = create_option_parser();
        assert!(parser.find("allow-overwrite").is_some());
        // Hidden options are not exposed through find.
        assert!(parser.find("dns-timeout").is_none());
        assert_eq!(
            parser.find_by_short_name('o').map(|h| h.get_name()),
            Some("out")
        );
        assert_eq!(
            parser.find_by_short_name('V').map(|h| h.get_name()),
            Some("check-integrity")
        );
    }
}