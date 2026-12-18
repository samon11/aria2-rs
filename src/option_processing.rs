//! Migrated from aria2 src/option_processing.cc.
//!
//! [`option_processing`] is the entry point that turns a command line (and
//! an optional key/value list, as used by the RPC/launcher layers) into an
//! [`Options`] instance. It mirrors the C++ function of the same name:
//!
//! 1. **First pass** over the command line into a throwaway option set to
//!    evaluate `--no-conf` / `--conf-path`, and - in standalone mode - to
//!    handle `--version` / `--help` early (C++ calls `exit(FINISHED)` there;
//!    this port returns [`OptionProcessing::EarlyExit`] instead, see below).
//! 2. **Defaults + config file**: default values are applied to a parent
//!    option set; unless `--no-conf` is set, the config file named by
//!    `--conf-path` (or the `conf-path` handler default) is read and parsed
//!    into that parent set. A missing explicitly requested config file is
//!    an error; a missing default config file is not.
//! 3. **Environment overrides**: `http_proxy`, `https_proxy`, `ftp_proxy`,
//!    `all_proxy` and `no_proxy` override the config values.
//! 4. **Final pass**: the caller's option set gets the config option set as
//!    parent, then the command line and the key/value list are parsed into
//!    it (key/value list last, so it wins).
//! 5. **Guards**: `--stderr` redirects stdout to stderr, standalone mode
//!    requires at least one URI unless RPC/torrent/metalink/input-file
//!    inputs are present, `--daemon` daemonizes the process, and
//!    `--deferred-input` combined with `--save-session` disables the former.
//!
//! # Sibling module dependencies
//!
//! - `crate::version_usage` (migrated): [`show_version`],
//!   [`show_usage`] and [`write_option_handler`] take a `std::io::Write`.
//!   The C++ `Console` routing is preserved: `--version`/`--help` output
//!   goes to stdout (`global::cout()`), error-path usage goes to stderr
//!   (`global::cerr()`).
//! - `crate::usage_text` (migrated): holds the `TEXT_*` option-description
//!   strings; it does not provide the `Message.h` macros this module needs,
//!   so `MSG_URI_REQUIRED` / `MSG_DAEMON_FAILED` are defined locally.
//! - `crate::option_handler_factory::create_option_parser() -> OptionParser`
//!   (**assumed**, not yet migrated at the time of writing): builds the
//!   fully populated parser (mirrors the C++ `OptionParser::getInstance()`
//!   backed by `OptionHandlerFactory`). The only dependency on it is
//!   funnelled through [`option_processing`], so landing the real module
//!   only requires that signature.
//!
//! # Deviations from C++
//!
//! - **No `exit()` in a library**: `--version`/`--help` in standalone mode
//!   are reported via [`OptionProcessing::EarlyExit`]; the plain
//!   [`option_processing`] wrapper returns `FINISHED` for them, matching the
//!   C++ `exit(error_code::FINISHED)` process behavior. Callers that continue
//!   after a `FINISHED` return should use [`option_processing_with_parser`]
//!   to distinguish the cases.
//! - **No console layer**: C++ `global::cerr()` messages go to stderr via
//!   `eprintln!`/`eprint!`. `global::redirectStdoutToStderr()` (which swaps
//!   the global cout console with cerr) is represented by a process-wide
//!   flag queryable through [`stdout_redirected_to_stderr`]; callers route
//!   their own stdout output accordingly.
//! - **No typed exceptions**: C++ distinguishes `OptionHandlerException`,
//!   `UnknownOptionException` and generic `Exception` by type. The Rust
//!   `OptionParser`/`OptionHandler` layers report failures as plain
//!   [`Exception`]s, so the exception kinds are recognized by their message
//!   shape (see [`extract_option_handler_pref`] / [`extract_unknown_option`]).
//!   Handler and unknown-option failures map to `OPTION_ERROR` (28), as the
//!   C++ exceptions do; note the Rust `OptionHandlerException` stand-in
//!   currently carries error code 1, hence the explicit remapping.
//! - **`args` mirrors `argv`**: `args[0]` is the program name (the C++
//!   `argv[0]`); pass an empty slice for the C++ `argc == 0` case. The
//!   erase-after-parse scrubbing of secret values therefore applies to a
//!   private copy of the argument vector, not to the caller's slice.
//! - **`--daemon`**: C++ calls `daemon(0, 0)`. No daemon module exists in
//!   this crate yet, so [`daemonize`] is a successful no-op and daemonization
//!   is delegated to the caller (which should honor `MSG_DAEMON_FAILED` /
//!   `UNKNOWN_ERROR` if its own daemonization fails).
//! - **`A2_LOG_WARN` for the deferred-input/`--save-session` conflict**:
//!   printed to stderr unless `quiet` is set (approximating the C++ console
//!   log level behavior).
//! - **Candidate ordering**: C++ sorts equal-cost suggestions by `PrefPtr`
//!   address (arbitrary). This port sorts by (cost, keyword), which is
//!   deterministic.
//! - **Unregistered handler in env override**: C++ dereferences
//!   `find(pref)` unconditionally (null-deref if unregistered); this port
//!   skips the override instead.
//!
//! [`show_version`]: version_usage::show_version
//! [`show_usage`]: version_usage::show_usage
//! [`write_option_handler`]: version_usage::write_option_handler
//! [`extract_option_handler_pref`]: fn.extract_option_handler_pref.html
//! [`extract_unknown_option`]: fn.extract_unknown_option.html

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::buffered_file::BufferedFile;
use crate::cli_error;
use crate::exception::Exception;
use crate::file::File;
use crate::help_tags::{str_help_tag, TAG_BASIC, TAG_HELP};
use crate::io_file::IOFile;
use crate::option::{Options, A2_V_TRUE, PREF_DAEMON, PREF_ENABLE_RPC, PREF_HTTP_PROXY};
use crate::option_handler_factory;
use crate::option_parser::OptionParser;
use crate::prefs::{count_option, i2p};
use crate::version_usage;

// Preference keys not (yet) exported from crate::option::option; the values
// mirror the keywords in aria2 src/prefs.cc.
const PREF_NO_CONF: &str = "no-conf";
const PREF_CONF_PATH: &str = "conf-path";
const PREF_VERSION: &str = "version";
const PREF_HELP: &str = "help";
const PREF_STDERR: &str = "stderr";
const PREF_SAVE_SESSION: &str = "save-session";
const PREF_DEFERRED_INPUT: &str = "deferred-input";
const PREF_TORRENT_FILE: &str = "torrent-file";
const PREF_METALINK_FILE: &str = "metalink-file";
const PREF_INPUT_FILE: &str = "input-file";
const PREF_QUIET: &str = "quiet";
const PREF_HTTPS_PROXY: &str = "https-proxy";
const PREF_FTP_PROXY: &str = "ftp-proxy";
const PREF_ALL_PROXY: &str = "all-proxy";
const PREF_NO_PROXY: &str = "no-proxy";

// Message.h macros used by the C++ option_processing (crate::usage_text
// holds the TEXT_* option strings only, so these live here).
const MSG_URI_REQUIRED: &str = "Specify at least one URL.";
const MSG_DAEMON_FAILED: &str = "daemon failed.";

// Message shapes used by the Rust OptionParser/OptionHandler layers to
// stand in for the C++ typed exceptions (see module docs).
//
// `AbstractOptionHandler::parse` wraps failures as:
//   "We encountered a problem while processing the option '--<pref>'."
// (C++ `OptionHandlerException`), and `OptionParser::parse_arg` reports
// unknown options as:
//   "Unknown option '<token>'"
// (C++ `UnknownOptionException`).
const OPTION_HANDLER_MSG_PREFIX: &str =
    "We encountered a problem while processing the option '--";
const UNKNOWN_OPTION_MSG_PREFIX: &str = "Unknown option '";

/// Set by `--stderr` processing in standalone mode; C++ implements the same
/// intent by swapping the global cout console with cerr.
static STDOUT_TO_STDERR: AtomicBool = AtomicBool::new(false);

/// Result of a standalone option processing run.
///
/// C++ `option_processing` never returns on `--version`/`--help`: it calls
/// `exit(error_code::FINISHED)` after printing. A Rust library function must
/// return, so the early-exit state is reported explicitly through this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionProcessing {
    /// Parsing finished; the payload is the exit code to use (`FINISHED` on
    /// success, an error code otherwise). Proceed with `option`/`uris`.
    Completed(i32),
    /// `--version`/`--help` was handled in standalone mode. The caller must
    /// exit with the payload (C++ `exit(FINISHED)`) instead of continuing.
    EarlyExit(i32),
}

impl OptionProcessing {
    /// The exit code carried by this outcome.
    pub fn code(&self) -> i32 {
        match self {
            OptionProcessing::Completed(code) | OptionProcessing::EarlyExit(code) => *code,
        }
    }

    /// Returns `true` if `--version`/`--help` caused an early exit.
    pub fn is_early_exit(&self) -> bool {
        matches!(self, OptionProcessing::EarlyExit(_))
    }
}

/// Returns whether stdout output should be routed to stderr. This is set
/// when `--stderr` is processed in standalone mode (C++:
/// `global::redirectStdoutToStderr()`); this crate has no console layer, so
/// callers are responsible for honoring the flag in their own output.
pub fn stdout_redirected_to_stderr() -> bool {
    STDOUT_TO_STDERR.load(Ordering::SeqCst)
}

/// Mirrors C++ `option_processing`.
///
/// Parses `args` (an `argv`-style vector whose element 0 is the program
/// name; an empty slice plays the role of `argc == 0`) and `key_vals` into
/// `option`, collecting non-option arguments (URIs) into `uris`. On success
/// the return code is [`cli_error::FINISHED`]; `option` ends up with the
/// config/environment-derived parent option set attached (see
/// [`option_processing_with_parser`]).
///
/// # Standalone early exits
///
/// With `standalone == true`, `--version`/`--help` print their output and
/// the function returns [`cli_error::FINISHED`] without touching `option`
/// or `uris` (C++ calls `exit(FINISHED)` there). A caller that would
/// otherwise continue to the download stage after a `FINISHED` return
/// cannot distinguish that case through this wrapper; use
/// [`option_processing_with_parser`] and match on [`OptionProcessing`].
pub fn option_processing(
    option: &mut Options,
    standalone: bool,
    uris: &mut Vec<String>,
    args: &[String],
    key_vals: &[(String, String)],
) -> i32 {
    let oparser = option_handler_factory::create_option_parser();
    option_processing_with_parser(option, standalone, uris, args, key_vals, &oparser).code()
}

/// Like [`option_processing`], but takes an explicit parser (for tests and
/// for callers that already hold one) and returns the full
/// [`OptionProcessing`] outcome so standalone `--version`/`--help` early
/// exits are distinguishable from a normal completion.
pub fn option_processing_with_parser(
    option: &mut Options,
    standalone: bool,
    uris: &mut Vec<String>,
    args: &[String],
    key_vals: &[(String, String)],
    oparser: &OptionParser,
) -> OptionProcessing {
    // ------------------------------------------------------------------
    // First pass: evaluate --no-conf / --conf-path (and --version/--help
    // in standalone mode) into a throwaway option set. Mirrors the scoped
    // block at the top of the C++ try block.
    // ------------------------------------------------------------------
    let mut prelim = Options::new();
    // C++ uses a stringstream here; the final pass re-parses the same
    // content, so the command-line "NAME=VALUE" lines are kept in a String.
    let mut cmdstream = String::new();
    let mut early_exit = false;

    let first_pass = (|| -> Result<(), Exception> {
        if args.is_empty() {
            // C++ argc == 0: only the key/value list is available.
            oparser.parse_key_vals(&mut prelim, key_vals)?;
        } else {
            // C++ scrubs the real argv after parsing (erase-after-parse);
            // this port works on a copy because `args` is shared.
            let mut argv: Vec<String> = args.to_vec();
            oparser.parse_arg(&mut cmdstream, uris, &mut argv)?;
            oparser.parse_lines(&mut prelim, &cmdstream)?;
        }
        if standalone {
            if prelim.defined(PREF_VERSION) {
                // C++: showVersion(); exit(FINISHED) - to global::cout().
                version_usage::show_version(&mut std::io::stdout());
                early_exit = true;
            } else if prelim.defined(PREF_HELP) {
                let keyword = help_keyword(&prelim.get_str(PREF_HELP));
                version_usage::show_usage(&keyword, oparser, &mut std::io::stdout());
                early_exit = true;
            }
        }
        Ok(())
    })();

    if let Err(e) = first_pass {
        return handle_parse_exception(e, oparser);
    }
    if early_exit {
        // C++: exit(error_code::FINISHED). The caller's `option` and `uris`
        // are deliberately untouched, mirroring C++ (the first pass parsed
        // into a separate local option).
        return OptionProcessing::EarlyExit(cli_error::FINISHED);
    }

    // ------------------------------------------------------------------
    // Second pass: defaults, config file, environment overrides, then the
    // final parse into the caller's option set. Still inside the C++ try
    // block, so failures funnel through `handle_parse_exception` (except
    // the config-file errors, which C++ reports and returns directly).
    // ------------------------------------------------------------------
    let mut conf_option = Options::new();
    let second_pass = (|| -> Result<(), PhaseError> {
        oparser
            .parse_default_values(&mut conf_option)
            .map_err(PhaseError::Exception)?;

        let no_conf = prelim.get_as_bool(PREF_NO_CONF);
        let ucfname = prelim.get_str(PREF_CONF_PATH);

        if !no_conf {
            let default_cfname = oparser
                .find(PREF_CONF_PATH)
                .map(|h| h.get_default_value().to_string())
                .unwrap_or_default();
            let cfname = if ucfname.is_empty() {
                default_cfname
            } else {
                ucfname.clone()
            };

            if File::new(&cfname).is_file() {
                // C++ transfers the file into a stringstream; an unreadable
                // file leaves the stream empty (and parsing is a no-op).
                if let Some(contents) = read_file_contents(&cfname) {
                    if let Err(e) = oparser.parse_lines(&mut conf_option, &contents) {
                        // C++ inner catch: report and return directly,
                        // bypassing the outer handlers.
                        eprintln!("Parse error in {}", cfname);
                        eprint!("\n{}", e.stack_trace());
                        if let Some(pref_name) = extract_option_handler_pref(&e.msg) {
                            if let Some(h) = oparser.find(pref_name) {
                                eprintln!("Usage:");
                                eprintln!("{}", h.get_description());
                                // C++ OptionHandlerException::getErrorCode()
                                // is OPTION_ERROR.
                                return Err(PhaseError::Direct(cli_error::OPTION_ERROR));
                            }
                        }
                        return Err(PhaseError::Direct(e.error_code));
                    }
                }
            } else if !ucfname.is_empty() {
                eprintln!("Configuration file {} is not found.", cfname);
                // C++: showUsage(strHelpTag(TAG_HELP), oparser, global::cerr())
                version_usage::show_usage(
                    str_help_tag(TAG_HELP),
                    oparser,
                    &mut std::io::stderr(),
                );
                return Err(PhaseError::Direct(cli_error::UNKNOWN_ERROR));
            }
        }

        // Override configuration with environment variables.
        override_with_env(
            &mut conf_option,
            oparser,
            PREF_HTTP_PROXY,
            "http_proxy",
        );
        override_with_env(
            &mut conf_option,
            oparser,
            PREF_HTTPS_PROXY,
            "https_proxy",
        );
        override_with_env(&mut conf_option, oparser, PREF_FTP_PROXY, "ftp_proxy");
        override_with_env(&mut conf_option, oparser, PREF_ALL_PROXY, "all_proxy");
        override_with_env(&mut conf_option, oparser, PREF_NO_PROXY, "no_proxy");

        if !standalone {
            // For non-standalone mode, set PREF_QUIET to true to suppress
            // output. The caller can override this by including PREF_QUIET
            // in the key_vals argument (parsed last, into the child set).
            conf_option.put(PREF_QUIET, A2_V_TRUE);
        }

        // Finally let's parse and store command-line options. The config
        // option set becomes the parent, so command-line values shadow
        // (but do not destroy) config values.
        option.set_parent(Rc::new(RefCell::new(conf_option)));
        oparser
            .parse_lines(option, &cmdstream)
            .map_err(PhaseError::Exception)?;
        oparser
            .parse_key_vals(option, key_vals)
            .map_err(PhaseError::Exception)?;
        Ok(())
    })();

    match second_pass {
        Ok(()) => {}
        Err(PhaseError::Exception(e)) => return handle_parse_exception(e, oparser),
        Err(PhaseError::Direct(code)) => return OptionProcessing::Completed(code),
    }

    // ------------------------------------------------------------------
    // Post-parse guards (outside the C++ try block).
    // ------------------------------------------------------------------
    if standalone && option.get_as_bool(PREF_STDERR) {
        // C++: global::redirectStdoutToStderr().
        STDOUT_TO_STDERR.store(true, Ordering::SeqCst);
    }

    if standalone
        && !option.get_as_bool(PREF_ENABLE_RPC)
        && option.blank(PREF_TORRENT_FILE)
        && option.blank(PREF_METALINK_FILE)
        && option.blank(PREF_INPUT_FILE)
    {
        if uris.is_empty() {
            // C++: printf(MSG_URI_REQUIRED); printf("\n");
            // showUsage("", oparser, global::cerr());
            eprint!("{}", MSG_URI_REQUIRED);
            eprintln!();
            version_usage::show_usage("", oparser, &mut std::io::stderr());
            return OptionProcessing::Completed(cli_error::UNKNOWN_ERROR);
        }
    }

    if standalone && option.get_as_bool(PREF_DAEMON) {
        // C++: daemon(0, 0); on failure perror(MSG_DAEMON_FAILED) and
        // return UNKNOWN_ERROR. See `daemonize` for the migration status.
        if let Err(reason) = daemonize() {
            eprintln!("{}: {}", MSG_DAEMON_FAILED, reason);
            return OptionProcessing::Completed(cli_error::UNKNOWN_ERROR);
        }
    }

    if option.get_as_bool(PREF_DEFERRED_INPUT) && option.defined(PREF_SAVE_SESSION) {
        // C++: A2_LOG_WARN("--deferred-input is disabled because of the
        // presence of --save-session"); op.remove(PREF_DEFERRED_INPUT);
        // The warning goes through the logging system there; here it goes
        // to stderr unless quiet mode suppresses console output.
        if !option.get_as_bool(PREF_QUIET) {
            eprintln!(
                "--deferred-input is disabled because of the presence of --save-session"
            );
        }
        option.remove(PREF_DEFERRED_INPUT);
    }

    OptionProcessing::Completed(cli_error::FINISHED)
}

/// Error of the second pass. `Exception` propagates to the outer
/// exception handling (the C++ catch blocks); `Direct` was already reported
/// and must be returned as-is (the C++ inner config-file catch blocks).
enum PhaseError {
    Exception(Exception),
    Direct(i32),
}

/// Mirrors the catch blocks at the end of the C++ `option_processing`
/// try block. The C++ exception types are recognized by message shape
/// (see module docs); handler and unknown-option failures return
/// `OPTION_ERROR`, matching `OptionHandlerException::getErrorCode()` and
/// `UnknownOptionException::getErrorCode()`.
fn handle_parse_exception(e: Exception, oparser: &OptionParser) -> OptionProcessing {
    if let Some(pref_name) = extract_option_handler_pref(&e.msg) {
        // C++: catch (OptionHandlerException& e) - stack trace, then
        // "Usage:" + write(global::cerr(), *h).
        eprint!("{}", e.stack_trace());
        if let Some(h) = oparser.find(pref_name) {
            eprintln!("Usage:");
            version_usage::write_option_handler(h, &mut std::io::stderr());
        }
        return OptionProcessing::Completed(cli_error::OPTION_ERROR);
    }
    if let Some(unknown) = extract_unknown_option(&e.msg) {
        // C++: catch (UnknownOptionException& e)
        version_usage::show_usage("", oparser, &mut std::io::stderr());
        show_candidates(unknown, oparser);
        return OptionProcessing::Completed(cli_error::OPTION_ERROR);
    }
    // C++: catch (Exception& e)
    eprint!("{}", e.stack_trace());
    version_usage::show_usage("", oparser, &mut std::io::stderr());
    OptionProcessing::Completed(e.error_code)
}

/// Extracts the option name from an `OptionHandlerException`-shaped message
/// ("We encountered a problem while processing the option '--<pref>'.").
fn extract_option_handler_pref(msg: &str) -> Option<&str> {
    let rest = msg.strip_prefix(OPTION_HANDLER_MSG_PREFIX)?;
    let end = rest.find('\'')?;
    Some(&rest[..end])
}

/// Extracts the offending token from an `UnknownOptionException`-shaped
/// message ("Unknown option '<token>'").
fn extract_unknown_option(msg: &str) -> Option<&str> {
    let rest = msg.strip_prefix(UNKNOWN_OPTION_MSG_PREFIX)?;
    let end = rest.find('\'')?;
    Some(&rest[..end])
}

/// Derives the usage keyword from the `--help` option value. Mirrors C++:
/// an empty value selects `#basic`; a leading `--` is stripped; the keyword
/// is cut at the first `=`.
fn help_keyword(help_value: &str) -> String {
    if help_value.is_empty() {
        return str_help_tag(TAG_BASIC).to_string();
    }
    let mut keyword = help_value.to_string();
    if let Some(rest) = keyword.strip_prefix("--") {
        keyword = rest.to_string();
    }
    if let Some(eq) = keyword.find('=') {
        keyword.truncate(eq);
    }
    keyword
}

/// Mirrors the C++ anonymous-namespace `overrideWithEnv`: if the environment
/// variable is set, parse its value with the handler registered for `pref`
/// and store the result in `option`. Parse failures are reported but not
/// fatal.
fn override_with_env(option: &mut Options, oparser: &OptionParser, pref: &str, env_name: &str) {
    if let Ok(value) = std::env::var(env_name) {
        // C++ dereferences find(pref) unconditionally; every proxy handler
        // is registered in practice. Skip instead of null-dereferencing.
        if let Some(h) = oparser.find(pref) {
            if let Err(e) = h.parse(option, &value) {
                eprintln!(
                    "Caught Error while parsing environment variable '{}'",
                    env_name
                );
                eprint!("\n{}\n", e.stack_trace());
            }
        }
    }
}

/// Reads the whole file, mirroring the C++ `BufferedFile::transfer` into a
/// stringstream. Returns `None` when the file cannot be opened (C++ leaves
/// the stringstream empty then, making the subsequent parse a no-op).
fn read_file_contents(path: &str) -> Option<String> {
    let mut fp = BufferedFile::new(path, "rb");
    if !fp.is_open() {
        return None;
    }
    let mut bytes: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = fp.read(&mut buf);
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Mirrors C++ `daemon(0, 0)`. This crate has no daemon module yet
/// (fork-based daemonization is platform-specific and not migrated), so
/// daemonization is delegated to the caller: this currently always succeeds.
/// If the caller's own daemonization fails it should print
/// `MSG_DAEMON_FAILED` and return `UNKNOWN_ERROR`.
fn daemonize() -> Result<(), &'static str> {
    Ok(())
}

/// Calculates the Damerau-Levenshtein distance between `a` and `b` with
/// given costs. `swapcost`, `subcost`, `addcost` and `delcost` are the cost
/// to swap 2 adjacent characters, substitute characters, add characters and
/// delete characters respectively. Mirrors the C++ anonymous-namespace
/// `levenshtein`, including its rolling 3-row DP table (rows are rotated so
/// that row `i-2` stays reachable for transpositions).
fn levenshtein(a: &str, b: &str, swapcost: i32, subcost: i32, addcost: i32, delcost: i32) -> i32 {
    // C++ operates on bytes (const char*); option keywords are ASCII, but
    // stay byte-exact for parity with arbitrary command-line tokens.
    let a = a.as_bytes();
    let b = b.as_bytes();
    let alen = a.len();
    let blen = b.len();
    let mut dp = vec![vec![0i32; blen + 1]; 3];
    for i in 0..=blen {
        dp[1][i] = i as i32 * addcost;
    }
    for i in 1..=alen {
        dp[0][0] = i as i32 * delcost;
        for j in 1..=blen {
            let mut val = dp[1][j - 1] + if a[i - 1] == b[j - 1] { 0 } else { subcost };
            if i >= 2
                && j >= 2
                && a[i - 1] != b[j - 1]
                && a[i - 2] == b[j - 1]
                && a[i - 1] == b[j - 2]
            {
                val = val.min(dp[2][j - 2] + swapcost);
            }
            val = val.min((dp[1][j] + delcost).min(dp[0][j - 1] + addcost));
            dp[0][j] = val;
        }
        // C++: std::rotate(dp.begin(), dp.begin() + 2, dp.end())
        dp.rotate_left(2);
    }
    dp[1][blen]
}

/// Computes the sorted "did you mean" candidates for an unknown option:
/// `(cost, keyword)` pairs, ascending. Mirrors the collection half of the
/// C++ `showCandidates`; leading `-` characters are stripped before
/// matching, a prefix match costs 0, otherwise the git/help.c costs
/// (swap 0, sub 2, add 1, del 3) apply. Hidden handlers are skipped.
///
/// C++ breaks ties by `PrefPtr` address (arbitrary); this port breaks them
/// by keyword so results are deterministic.
fn suggestion_candidates(unknown_option: &str, parser: &OptionParser) -> Vec<(i32, &'static str)> {
    let optstr = unknown_option.trim_start_matches('-');
    if optstr.is_empty() {
        return Vec::new();
    }
    let mut cands: Vec<(i32, &'static str)> = Vec::new();
    for id in 1..count_option() {
        let Some(pref) = i2p(id) else { continue };
        let Some(h) = parser.find(pref.k) else { continue };
        if h.is_hidden() {
            continue;
        }
        // Use cost 0 for prefix match
        if pref.k.starts_with(optstr) {
            cands.push((0, pref.k));
        } else {
            // cost values are borrowed from git, help.c.
            let sim = levenshtein(optstr, pref.k, 0, 2, 1, 3);
            cands.push((sim, pref.k));
        }
    }
    cands.sort();
    cands
}

/// Mirrors C++ `showCandidates`: prints "Did you mean:" suggestions for an
/// unknown option. Only candidates sharing the minimum cost are printed,
/// and nothing is printed when the best cost exceeds the magic threshold
/// of 12. Returns the candidates that were printed (empty when nothing was).
fn show_candidates(unknown_option: &str, parser: &OptionParser) -> Vec<(i32, &'static str)> {
    let cands = suggestion_candidates(unknown_option, parser);
    if cands.is_empty() {
        return Vec::new();
    }
    let threshold = cands[0].0;
    // threshold value 12 is a magic value.
    if threshold > 12 {
        return Vec::new();
    }
    eprintln!();
    eprintln!("Did you mean:");
    let mut printed = Vec::new();
    for (cost, name) in &cands {
        if *cost > threshold {
            break;
        }
        eprintln!("\t--{}", name);
        printed.push((*cost, *name));
    }
    printed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::option_handler::{
        ArgType, BooleanOptionHandler, DefaultOptionHandler, HttpProxyOptionHandler,
    };
    use std::sync::Mutex;

    /// Serializes the tests that mutate process-global environment
    /// variables (std::env::set_var/remove_var are process-wide).
    static ENV_TEST_LOCK: Mutex<()> = Mutex::new(());

    /// Builds a parser with a representative subset of the real handler
    /// set, mirroring what `option_handler_factory::create_option_parser()`
    /// will register. Defaults are chosen so `parse_default_values` leaves
    /// observable parent values (e.g. `timeout=60`).
    fn create_test_parser() -> OptionParser {
        let mut p = OptionParser::new();
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_VERSION,
            "show version",
            "",
            "",
            ArgType::NoArg,
            'v',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_HELP,
            "show help",
            str_help_tag(TAG_BASIC),
            "",
            ArgType::OptArg,
            'h',
        )));
        p.add_option_handler(Box::new(BooleanOptionHandler::new_with_args(
            PREF_NO_CONF,
            "disable config file",
            "false",
            ArgType::OptArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_CONF_PATH,
            "config file path",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            "out",
            "output file name",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            "dir",
            "directory to store files",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            "timeout",
            "timeout in seconds",
            "60",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(BooleanOptionHandler::new_with_args(
            PREF_DEFERRED_INPUT,
            "read input-file lazily",
            "false",
            ArgType::OptArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_SAVE_SESSION,
            "save session",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(BooleanOptionHandler::new_with_args(
            PREF_STDERR,
            "write to stderr",
            "false",
            ArgType::OptArg,
            '\0',
        )));
        p.add_option_handler(Box::new(BooleanOptionHandler::new_with_args(
            PREF_ENABLE_RPC,
            "enable RPC",
            "false",
            ArgType::OptArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_TORRENT_FILE,
            "torrent file",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_METALINK_FILE,
            "metalink file",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_INPUT_FILE,
            "input file",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p.add_option_handler(Box::new(BooleanOptionHandler::new_with_args(
            PREF_DAEMON,
            "run as daemon",
            "false",
            ArgType::OptArg,
            '\0',
        )));
        p.add_option_handler(Box::new(BooleanOptionHandler::new_with_args(
            PREF_QUIET,
            "quiet mode",
            "false",
            ArgType::OptArg,
            '\0',
        )));
        for proxy in [
            PREF_HTTP_PROXY,
            PREF_HTTPS_PROXY,
            PREF_FTP_PROXY,
            PREF_ALL_PROXY,
        ] {
            p.add_option_handler(Box::new(HttpProxyOptionHandler::new(proxy)));
        }
        p.add_option_handler(Box::new(DefaultOptionHandler::new_with_args(
            PREF_NO_PROXY,
            "no proxy hosts",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        )));
        p
    }

    /// A temporary config file, removed when the guard is dropped.
    struct TempConfig {
        path: String,
    }

    impl TempConfig {
        fn new(contents: &str) -> Self {
            use std::sync::atomic::AtomicU32;
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let id = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "aria2_rs_option_processing_test_{}_{}.conf",
                std::process::id(),
                id
            ));
            std::fs::write(&path, contents).expect("write temp config");
            TempConfig {
                path: path.to_string_lossy().into_owned(),
            }
        }

        fn path(&self) -> &str {
            &self.path
        }
    }

    impl Drop for TempConfig {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn arg_list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    // ------------------------------------------------------------------
    // levenshtein / suggestion candidates
    // ------------------------------------------------------------------

    #[test]
    fn test_levenshtein() {
        // Identical strings.
        assert_eq!(levenshtein("abc", "abc", 0, 2, 1, 3), 0);
        // Empty strings: "" -> b costs blen*addcost; a -> "" costs alen*delcost.
        assert_eq!(levenshtein("", "", 0, 2, 1, 3), 0);
        assert_eq!(levenshtein("", "abc", 0, 2, 1, 3), 3);
        assert_eq!(levenshtein("abc", "", 0, 2, 1, 3), 9);
        // Single substitution.
        assert_eq!(levenshtein("abc", "abd", 0, 2, 1, 3), 2);
        // Transposition with swapcost 0 (the cost used at the C++ call site).
        assert_eq!(levenshtein("abcd", "abdc", 0, 2, 1, 3), 0);
        // The classic kitten/sitting with unit costs is 3.
        assert_eq!(levenshtein("kitten", "sitting", 1, 1, 1, 1), 3);
    }

    #[test]
    fn test_suggestion_candidates() {
        let parser = create_test_parser();
        // Prefix match costs 0.
        let cands = suggestion_candidates("--out", &parser);
        assert!(cands.iter().any(|(cost, name)| *cost == 0 && *name == "out"));
        // A one-insertion typo ranks conf-path at cost 1 (addcost).
        let cands = suggestion_candidates("con-path", &parser);
        assert!(cands
            .iter()
            .any(|(cost, name)| *cost == 1 && *name == "conf-path"));
        assert_eq!(cands[0].0, 1);
        // Candidates are sorted by cost ascending.
        for w in cands.windows(2) {
            assert!(w[0].0 <= w[1].0);
        }
        // Leading dashes are stripped; a bare "-" yields nothing.
        assert!(suggestion_candidates("-", &parser).is_empty());
        assert!(suggestion_candidates("--", &parser).is_empty());
    }

    #[test]
    fn test_show_candidates_threshold() {
        let parser = create_test_parser();
        // Best cost 0 -> only the minimum-cost candidates are printed.
        let printed = show_candidates("--out", &parser);
        assert!(!printed.is_empty());
        assert!(printed.iter().all(|(cost, _)| *cost == 0));
        // A far-away token exceeds the magic threshold of 12 -> nothing.
        let printed = show_candidates("qqqqqqqqqqqqqqqqqqqqqq", &parser);
        assert!(printed.is_empty());
    }

    // ------------------------------------------------------------------
    // help keyword derivation
    // ------------------------------------------------------------------

    #[test]
    fn test_help_keyword() {
        assert_eq!(help_keyword(""), "#basic");
        assert_eq!(help_keyword("--http"), "http");
        assert_eq!(help_keyword("http"), "http");
        assert_eq!(help_keyword("--http=foo"), "http");
        assert_eq!(help_keyword("http=foo"), "http");
        assert_eq!(help_keyword("#all"), "#all");
    }

    // ------------------------------------------------------------------
    // exception classification
    // ------------------------------------------------------------------

    #[test]
    fn test_extract_option_handler_pref() {
        let msg = "We encountered a problem while processing the option '--deferred-input'.";
        assert_eq!(
            extract_option_handler_pref(msg),
            Some("deferred-input")
        );
        assert_eq!(extract_option_handler_pref("Unknown option '--x'"), None);
    }

    #[test]
    fn test_extract_unknown_option() {
        assert_eq!(
            extract_unknown_option("Unknown option '--no-such-option'"),
            Some("--no-such-option")
        );
        assert_eq!(
            extract_unknown_option("We encountered a problem while processing the option '--x'."),
            None
        );
    }

    // ------------------------------------------------------------------
    // early exits (standalone --version / --help)
    // ------------------------------------------------------------------

    #[test]
    fn test_version_early_exit_standalone() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--version"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome, OptionProcessing::EarlyExit(cli_error::FINISHED));
        // The caller's option/uris are untouched (C++ parsed into a local).
        assert!(option.empty_local());
        assert!(option.get_parent().is_none());
        assert!(uris.is_empty());
    }

    #[test]
    fn test_help_early_exit_standalone() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--help"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome, OptionProcessing::EarlyExit(cli_error::FINISHED));
        assert!(option.empty_local());
        assert!(option.get_parent().is_none());

        // --help=<keyword> takes the same early-exit path.
        let mut option2 = Options::new();
        let mut uris2 = Vec::new();
        let args2 = arg_list(&["aria2c", "--help=http"]);
        let outcome2 =
            option_processing_with_parser(&mut option2, true, &mut uris2, &args2, &[], &parser);
        assert_eq!(outcome2, OptionProcessing::EarlyExit(cli_error::FINISHED));
    }

    #[test]
    fn test_version_not_early_exit_non_standalone() {
        // In non-standalone mode --version is just another parsed option.
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--version"]);
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &args, &[], &parser);
        assert_eq!(outcome, OptionProcessing::Completed(cli_error::FINISHED));
        assert_eq!(option.get_str(PREF_VERSION), "");
    }

    #[test]
    fn test_version_early_exit_non_standalone_key_vals() {
        // argc == 0: key_vals drive the first pass; early exit still only
        // happens in standalone mode.
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let kv = vec![("version".to_string(), String::new())];
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &[], &kv, &parser);
        assert_eq!(outcome, OptionProcessing::Completed(cli_error::FINISHED));
        assert_eq!(option.get_str(PREF_VERSION), "");
    }

    // ------------------------------------------------------------------
    // basic parsing + parent chaining
    // ------------------------------------------------------------------

    #[test]
    fn test_basic_parse() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&[
            "aria2c",
            "--out",
            "result.bin",
            "--dir",
            "/tmp/downloads",
            "http://example.com/file",
        ]);
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert_eq!(uris, vec!["http://example.com/file".to_string()]);
        assert_eq!(option.get_str("out"), "result.bin");
        assert_eq!(option.get_str("dir"), "/tmp/downloads");

        // Defaults and the non-standalone QUIET live in the parent set.
        let parent = option.get_parent().expect("parent set");
        assert_eq!(parent.borrow().get_str("timeout"), "60");
        assert_eq!(parent.borrow().get_str(PREF_QUIET), "true");
    }

    #[test]
    fn test_key_vals_override_command_line() {
        // The key/value list is parsed last, so it wins over the command
        // line (C++ parse order: cmdstream, then options).
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--out", "cli.bin"]);
        let kv = vec![("out".to_string(), "kv.bin".to_string())];
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &args, &kv, &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert_eq!(option.get_str("out"), "kv.bin");
    }

    #[test]
    fn test_key_vals_quiet_override_non_standalone() {
        // Non-standalone forces quiet=true in the parent, but the caller
        // can override it via key_vals.
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let kv = vec![(PREF_QUIET.to_string(), "false".to_string())];
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &[], &kv, &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert!(!option.get_as_bool(PREF_QUIET));
        // The parent still says true.
        let parent = option.get_parent().unwrap();
        assert_eq!(parent.borrow().get_str(PREF_QUIET), "true");
    }

    #[test]
    fn test_empty_args_uses_key_vals_only() {
        // args empty (C++ argc == 0): the first pass sees the key_vals, so
        // --conf-path from key_vals is honored.
        let conf = TempConfig::new("out=kv-conf.bin\n");
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let kv = vec![("conf-path".to_string(), conf.path().to_string())];
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &[], &kv, &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert_eq!(option.get_str("out"), "kv-conf.bin");
        assert!(uris.is_empty());
    }

    // ------------------------------------------------------------------
    // config file handling
    // ------------------------------------------------------------------

    #[test]
    fn test_conf_path_loading() {
        let conf = TempConfig::new(
            "out=conf-out.bin\ndir=/tmp/data\n# comment line\nunknown-key-xyz=ignored\n",
        );
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&[
            "aria2c",
            "--conf-path",
            conf.path(),
            "http://example.com/f",
        ]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert_eq!(uris, vec!["http://example.com/f".to_string()]);
        // Config values live in the parent, not the child.
        assert!(!option.defined_local("out"));
        assert_eq!(option.get_str("out"), "conf-out.bin");
        assert_eq!(option.get_str("dir"), "/tmp/data");
    }

    #[test]
    fn test_cli_overrides_conf_value() {
        let conf = TempConfig::new("out=conf.bin\ndir=/conf/dir\n");
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&[
            "aria2c",
            "--conf-path",
            conf.path(),
            "--out",
            "cli.bin",
            "http://example.com/f",
        ]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        // Command line wins locally; the config value remains in the parent.
        assert_eq!(option.get_str("out"), "cli.bin");
        assert!(option.defined_local("out"));
        let parent = option.get_parent().unwrap();
        assert_eq!(parent.borrow().get_str("out"), "conf.bin");
    }

    #[test]
    fn test_no_conf_skips_config_file() {
        let conf = TempConfig::new("out=should-not-appear.bin\n");
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&[
            "aria2c",
            "--no-conf",
            "--conf-path",
            conf.path(),
            "http://example.com/f",
        ]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert_eq!(option.get_str("out"), "");
        let parent = option.get_parent().unwrap();
        assert!(!parent.borrow().defined_local("out"));
    }

    #[test]
    fn test_missing_explicit_conf_path_is_error() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let missing = std::env::temp_dir()
            .join(format!(
                "aria2_rs_missing_conf_{}.conf",
                std::process::id()
            ))
            .to_string_lossy()
            .into_owned();
        let _ = std::fs::remove_file(&missing);
        let args = arg_list(&["aria2c", "--conf-path", &missing]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::UNKNOWN_ERROR);
    }

    #[test]
    fn test_missing_default_conf_path_is_not_error() {
        // The test parser's conf-path default is "" (no default config
        // file), which must not trigger the "not found" error path.
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "http://example.com/f"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
    }

    #[test]
    fn test_conf_parse_error() {
        // deferred-input is a boolean handler; "maybe" must fail.
        let conf = TempConfig::new("deferred-input=maybe\n");
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--conf-path", conf.path()]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::OPTION_ERROR);
    }

    // ------------------------------------------------------------------
    // parse errors
    // ------------------------------------------------------------------

    #[test]
    fn test_unknown_option_error() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        // "--con-path" is neither an exact nor a unique-prefix match, so
        // parse_arg reports it as unknown (C++: UnknownOptionException).
        let args = arg_list(&["aria2c", "--con-path", "/tmp/x"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::OPTION_ERROR);
        // The suggestion machinery ranks conf-path at cost 1.
        let cands = suggestion_candidates("con-path", &parser);
        assert!(cands
            .iter()
            .any(|(cost, name)| *cost == 1 && *name == "conf-path"));
    }

    #[test]
    fn test_option_handler_parse_error() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        // BooleanOptionHandler rejects "maybe" (C++:
        // OptionHandlerException -> OPTION_ERROR + handler usage).
        let args = arg_list(&["aria2c", "--deferred-input=maybe", "http://example.com/f"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::OPTION_ERROR);
    }

    // ------------------------------------------------------------------
    // URI-required guard
    // ------------------------------------------------------------------

    #[test]
    fn test_uri_required_guard() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::UNKNOWN_ERROR);

        // --enable-rpc disables the guard.
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--enable-rpc"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);

        // A torrent file also disables the guard.
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--torrent-file=some.torrent"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);

        // An existing input file disables the guard.
        let input = TempConfig::new("");
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", &format!("--input-file={}", input.path())]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
    }

    #[test]
    fn test_uri_guard_non_standalone() {
        // The guard only applies in standalone mode.
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c"]);
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
    }

    // ------------------------------------------------------------------
    // deferred-input / save-session conflict
    // ------------------------------------------------------------------

    #[test]
    fn test_deferred_input_removed_with_save_session() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&[
            "aria2c",
            "--deferred-input=true",
            "--save-session=session.json",
            "http://example.com/f",
        ]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert!(!option.defined(PREF_DEFERRED_INPUT));
        assert_eq!(option.get_str(PREF_SAVE_SESSION), "session.json");
    }

    #[test]
    fn test_deferred_input_kept_without_save_session() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--deferred-input=true", "http://example.com/f"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert!(option.get_as_bool(PREF_DEFERRED_INPUT));
    }

    #[test]
    fn test_deferred_input_from_conf_removed_with_save_session() {
        // The conflict check is parent-aware: deferred-input set in the
        // config file is removed from the parent too.
        let conf = TempConfig::new("deferred-input=true\n");
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&[
            "aria2c",
            "--conf-path",
            conf.path(),
            "--save-session=session.json",
            "http://example.com/f",
        ]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert!(!option.defined(PREF_DEFERRED_INPUT));
        let parent = option.get_parent().unwrap();
        assert!(!parent.borrow().defined_local(PREF_DEFERRED_INPUT));
    }

    // ------------------------------------------------------------------
    // --stderr
    // ------------------------------------------------------------------

    #[test]
    fn test_stderr_sets_redirect_flag() {
        // Only this test manipulates the global flag; other tests never
        // read it, so leaving it set afterwards is harmless.
        STDOUT_TO_STDERR.store(false, Ordering::SeqCst);
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--stderr=true", "http://example.com/f"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        assert!(stdout_redirected_to_stderr());
    }

    // ------------------------------------------------------------------
    // proxy environment overrides
    // ------------------------------------------------------------------

    #[test]
    fn test_env_proxy_override() {
        let _lock = ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("http_proxy", "http://proxy.example.com:8080");
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "http://example.com/f"]);
        let outcome =
            option_processing_with_parser(&mut option, false, &mut uris, &args, &[], &parser);
        assert_eq!(outcome.code(), cli_error::FINISHED);
        let parent = option.get_parent().unwrap();
        // HttpProxyOptionHandler re-constructs the URI via uri::construct,
        // which appends the (empty) path as "/".
        assert_eq!(
            parent.borrow().get_str(PREF_HTTP_PROXY),
            "http://proxy.example.com:8080/"
        );
        std::env::remove_var("http_proxy");
    }

    #[test]
    fn test_env_proxy_unset_leaves_option_untouched() {
        let _lock = ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // A variable that is certainly unset exercises the not-set path
        // without mutating the process environment.
        let parser = create_test_parser();
        let mut conf_option = Options::new();
        override_with_env(
            &mut conf_option,
            &parser,
            PREF_HTTP_PROXY,
            "__ARIA2_RS_DEFINITELY_UNSET_VAR__",
        );
        assert!(!conf_option.defined_local(PREF_HTTP_PROXY));
    }

    #[test]
    fn test_override_with_env_unregistered_handler() {
        // An unregistered pref must be skipped instead of panicking
        // (C++ would null-dereference here).
        let parser = create_test_parser();
        let mut conf_option = Options::new();
        override_with_env(&mut conf_option, &parser, "no-such-pref-registered", "http_proxy");
        assert!(conf_option.empty_local());
    }

    // ------------------------------------------------------------------
    // daemon guard (no-op daemonize)
    // ------------------------------------------------------------------

    #[test]
    fn test_daemon_flag_accepted() {
        let parser = create_test_parser();
        let mut option = Options::new();
        let mut uris = Vec::new();
        let args = arg_list(&["aria2c", "--daemon=true", "http://example.com/f"]);
        let outcome =
            option_processing_with_parser(&mut option, true, &mut uris, &args, &[], &parser);
        // daemonize() is a successful no-op until a daemon module exists.
        assert_eq!(outcome.code(), cli_error::FINISHED);
    }
}