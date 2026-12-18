//! Migrated from aria2 src/OptionHandler.h, src/AbstractOptionHandler.h/.cc
//! and src/OptionHandlerImpl.h/.cc.
//!
//! This module provides the [`OptionHandler`] trait (the C++ `OptionHandler`
//! interface), the shared [`AbstractOptionHandler`] base state (the C++
//! `AbstractOptionHandler` class), and the family of concrete handlers from
//! `OptionHandlerImpl`: [`BooleanOptionHandler`], [`IntegerRangeOptionHandler`],
//! [`NumberOptionHandler`], [`UnitNumberOptionHandler`],
//! [`FloatNumberOptionHandler`], [`DefaultOptionHandler`],
//! [`CumulativeOptionHandler`], [`IndexOutOptionHandler`],
//! [`ChecksumOptionHandler`], [`ParameterOptionHandler`],
//! [`HttpProxyOptionHandler`], [`PrioritizePieceOptionHandler`] and
//! [`OptimizeConcurrentDownloadsOptionHandler`], plus the delegating wrapper
//! [`DeprecatedOptionHandler`].
//!
//! C++ exceptions become `Err(Exception)` and out-params become return
//! values. The C++ inheritance hierarchy is expressed as composition: each
//! concrete handler embeds an `AbstractOptionHandler` (or, for
//! `UnitNumberOptionHandler`, a `NumberOptionHandler`) and the trait's
//! default methods delegate to it.
//!
//! Not yet migrated (their C++ dependencies are not available in this
//! crate yet): `HostPortOptionHandler` (needs `Request::setUri`) and
//! `LocalFilePathOptionHandler` (needs `util::getHomeDir`, `DEV_STDIN` and
//! `File::exists` with an error out-param).

use crate::exception::Exception;
use crate::help_tags::{str_help_tag, MAX_HELP_TAG, TAG_DEPRECATED};
use crate::message_digest::MessageDigest;
use crate::option::{
    Options, A2_V_FALSE, A2_V_TRUE, PREF_OPTIMIZE_CONCURRENT_DOWNLOADS_COEFFA,
    PREF_OPTIMIZE_CONCURRENT_DOWNLOADS_COEFFB,
};
use crate::uri;
use crate::util;

/// C++ `NO_DESCRIPTION`.
pub const NO_DESCRIPTION: &str = "";
/// C++ `NO_DEFAULT_VALUE`.
pub const NO_DEFAULT_VALUE: &str = "";

/// Mirrors the C++ `OptionHandler::ARG_TYPE` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgType {
    /// C++ `REQ_ARG`: the argument is required.
    ReqArg,
    /// C++ `OPT_ARG`: the argument is optional.
    OptArg,
    /// C++ `NO_ARG`: the argument is not allowed.
    NoArg,
}

// C++ `AbstractOptionHandler::Flag` values.
const FLAG_HIDDEN: u8 = 1;
const FLAG_ERASE_AFTER_PARSE: u8 = 1 << 1;
const FLAG_INITIAL_OPTION: u8 = 1 << 2;
const FLAG_CHANGE_OPTION: u8 = 1 << 3;
const FLAG_CHANGE_OPTION_FOR_RESERVED: u8 = 1 << 4;
const FLAG_CHANGE_GLOBAL_OPTION: u8 = 1 << 5;
const FLAG_CUMULATIVE: u8 = 1 << 6;

/// Shared handler state, mirroring the C++ `AbstractOptionHandler` class
/// (the parts of the `OptionHandler` interface that do not depend on the
/// concrete handler kind).
pub struct AbstractOptionHandler {
    /// The preference this handler is bound to (C++ `pref_`; its keyword is
    /// also the option name returned by `get_name`).
    pref: String,
    description: String,
    default_value: String,
    arg_type: ArgType,
    /// C++ `shortName_`; `'\0'` means "no short name".
    short_name: char,
    /// Bitwise OR of `(1 << tag)` for all added help tags.
    tags: u32,
    /// Bitwise OR of the `FLAG_*` values above.
    flags: u8,
}

impl AbstractOptionHandler {
    pub fn new(
        pref: &str,
        description: &str,
        default_value: &str,
        arg_type: ArgType,
        short_name: char,
    ) -> Self {
        Self {
            pref: pref.to_string(),
            description: description.to_string(),
            default_value: default_value.to_string(),
            arg_type,
            short_name,
            tags: 0,
            flags: 0,
        }
    }

    /// C++ `AbstractOptionHandler::getName` returns `pref_->k`.
    pub fn get_name(&self) -> &str {
        &self.pref
    }

    pub fn get_description(&self) -> &str {
        &self.description
    }

    pub fn get_default_value(&self) -> &str {
        &self.default_value
    }

    pub fn get_pref(&self) -> &str {
        &self.pref
    }

    pub fn get_arg_type(&self) -> ArgType {
        self.arg_type
    }

    pub fn get_short_name(&self) -> char {
        self.short_name
    }

    pub fn has_tag(&self, tag: u32) -> bool {
        match 1u32.checked_shl(tag) {
            Some(bit) => self.tags & bit != 0,
            None => false,
        }
    }

    pub fn add_tag(&mut self, tag: u32) {
        if let Some(bit) = 1u32.checked_shl(tag) {
            self.tags |= bit;
        }
    }

    pub fn to_tag_string(&self) -> String {
        let mut s = String::new();
        for i in 0..MAX_HELP_TAG {
            if self.has_tag(i) {
                s.push_str(str_help_tag(i));
                s.push_str(", ");
            }
        }
        if !s.is_empty() {
            s.truncate(s.len() - 2);
        }
        s
    }

    fn update_flags(&mut self, flag: u8, val: bool) {
        if val {
            self.flags |= flag;
        } else {
            self.flags &= !flag;
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.flags & FLAG_HIDDEN != 0
    }

    pub fn hide(&mut self) {
        self.update_flags(FLAG_HIDDEN, true);
    }

    pub fn get_erase_after_parse(&self) -> bool {
        self.flags & FLAG_ERASE_AFTER_PARSE != 0
    }

    pub fn set_erase_after_parse(&mut self, f: bool) {
        self.update_flags(FLAG_ERASE_AFTER_PARSE, f);
    }

    pub fn get_initial_option(&self) -> bool {
        self.flags & FLAG_INITIAL_OPTION != 0
    }

    pub fn set_initial_option(&mut self, f: bool) {
        self.update_flags(FLAG_INITIAL_OPTION, f);
    }

    pub fn get_change_option(&self) -> bool {
        self.flags & FLAG_CHANGE_OPTION != 0
    }

    pub fn set_change_option(&mut self, f: bool) {
        self.update_flags(FLAG_CHANGE_OPTION, f);
    }

    pub fn get_change_option_for_reserved(&self) -> bool {
        self.flags & FLAG_CHANGE_OPTION_FOR_RESERVED != 0
    }

    pub fn set_change_option_for_reserved(&mut self, f: bool) {
        self.update_flags(FLAG_CHANGE_OPTION_FOR_RESERVED, f);
    }

    pub fn get_change_global_option(&self) -> bool {
        self.flags & FLAG_CHANGE_GLOBAL_OPTION != 0
    }

    pub fn set_change_global_option(&mut self, f: bool) {
        self.update_flags(FLAG_CHANGE_GLOBAL_OPTION, f);
    }

    pub fn get_cumulative(&self) -> bool {
        self.flags & FLAG_CUMULATIVE != 0
    }

    pub fn set_cumulative(&mut self, f: bool) {
        self.update_flags(FLAG_CUMULATIVE, f);
    }
}

/// The handler interface, mirroring the C++ `OptionHandler` class.
///
/// Concrete handlers implement [`parse`](OptionHandler::parse) (normally by
/// delegating to an inherent `parse_arg` method and wrapping failures with
/// [`wrap_option_handler_exception`], mirroring C++
/// `AbstractOptionHandler::parse`) plus their
/// [`create_possible_values_string`](OptionHandler::create_possible_values_string);
/// all remaining methods have default implementations that delegate to the
/// embedded [`AbstractOptionHandler`] state.
pub trait OptionHandler {
    /// C++ `OptionHandler::parse`.
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception>;

    /// C++ `OptionHandler::createPossibleValuesString`.
    fn create_possible_values_string(&self) -> String;

    /// Accessor for the embedded shared state. Required because C++ uses
    /// inheritance while Rust uses composition; the default method
    /// implementations below delegate to it.
    fn base(&self) -> &AbstractOptionHandler;
    fn base_mut(&mut self) -> &mut AbstractOptionHandler;

    // The following mirror AbstractOptionHandler's implementations.

    fn has_tag(&self, tag: u32) -> bool {
        self.base().has_tag(tag)
    }

    fn add_tag(&mut self, tag: u32) {
        self.base_mut().add_tag(tag);
    }

    fn to_tag_string(&self) -> String {
        self.base().to_tag_string()
    }

    fn get_name(&self) -> &str {
        self.base().get_name()
    }

    fn get_description(&self) -> &str {
        self.base().get_description()
    }

    fn get_default_value(&self) -> &str {
        self.base().get_default_value()
    }

    fn is_hidden(&self) -> bool {
        self.base().is_hidden()
    }

    fn hide(&mut self) {
        self.base_mut().hide();
    }

    fn get_pref(&self) -> &str {
        self.base().get_pref()
    }

    fn get_arg_type(&self) -> ArgType {
        self.base().get_arg_type()
    }

    fn get_short_name(&self) -> char {
        self.base().get_short_name()
    }

    fn get_erase_after_parse(&self) -> bool {
        self.base().get_erase_after_parse()
    }

    fn set_erase_after_parse(&mut self, f: bool) {
        self.base_mut().set_erase_after_parse(f);
    }

    fn get_initial_option(&self) -> bool {
        self.base().get_initial_option()
    }

    fn set_initial_option(&mut self, f: bool) {
        self.base_mut().set_initial_option(f);
    }

    fn get_change_option(&self) -> bool {
        self.base().get_change_option()
    }

    fn set_change_option(&mut self, f: bool) {
        self.base_mut().set_change_option(f);
    }

    fn get_change_option_for_reserved(&self) -> bool {
        self.base().get_change_option_for_reserved()
    }

    fn set_change_option_for_reserved(&mut self, f: bool) {
        self.base_mut().set_change_option_for_reserved(f);
    }

    fn get_change_global_option(&self) -> bool {
        self.base().get_change_global_option()
    }

    fn set_change_global_option(&mut self, f: bool) {
        self.base_mut().set_change_global_option(f);
    }

    fn get_cumulative(&self) -> bool {
        self.base().get_cumulative()
    }

    fn set_cumulative(&mut self, f: bool) {
        self.base_mut().set_cumulative(f);
    }
}

/// Mirrors C++ `AbstractOptionHandler::parse`, which re-throws exceptions
/// from `parseArg` as `OptionHandlerException`.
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

// ---------------------------------------------------------------------------
// BooleanOptionHandler
// ---------------------------------------------------------------------------

/// Accepts only `true`/`false`. Mirrors the C++ `BooleanOptionHandler`.
pub struct BooleanOptionHandler {
    base: AbstractOptionHandler,
}

impl BooleanOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(pref, NO_DESCRIPTION, NO_DEFAULT_VALUE, ArgType::ReqArg, '\0')
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        arg_type: ArgType,
        short_name: char,
    ) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                default_value,
                arg_type,
                short_name,
            ),
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        if optarg == A2_V_TRUE
            || ((self.base.get_arg_type() == ArgType::OptArg
                || self.base.get_arg_type() == ArgType::NoArg)
                && optarg.is_empty())
        {
            option.put(&self.base.get_pref(), A2_V_TRUE);
        } else if optarg == A2_V_FALSE {
            option.put(&self.base.get_pref(), A2_V_FALSE);
        } else {
            return Err(Exception::new(
                "OptionHandlerImpl.cc",
                0,
                format!(
                    "{} must be either 'true' or 'false'.",
                    self.base.get_pref()
                ),
            ));
        }
        Ok(())
    }
}

impl OptionHandler for BooleanOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        "true, false".to_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// IntegerRangeOptionHandler
// ---------------------------------------------------------------------------

/// Accepts comma-separated integer segments, each within `[min, max]`.
/// Mirrors the C++ `IntegerRangeOptionHandler`.
pub struct IntegerRangeOptionHandler {
    base: AbstractOptionHandler,
    min: i32,
    max: i32,
}

impl IntegerRangeOptionHandler {
    pub fn new(pref: &str, description: &str, default_value: &str, min: i32, max: i32) -> Self {
        Self::new_with_args(pref, description, default_value, min, max, '\0')
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        min: i32,
        max: i32,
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
            min,
            max,
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        let mut sgl = util::parse_int_segments(optarg)
            .map_err(|e| Exception::new("OptionHandlerImpl.cc", 0, e))?;
        sgl.normalize_i32();
        while sgl.has_next() {
            let v = sgl.next_i32();
            if v < self.min || self.max < v {
                return Err(Exception::new(
                    "OptionHandlerImpl.cc",
                    0,
                    format!(
                        "{} must be between {} and {}.",
                        self.base.get_pref(),
                        self.min,
                        self.max
                    ),
                ));
            }
            option.put(&self.base.get_pref(), optarg);
        }
        Ok(())
    }
}

impl OptionHandler for IntegerRangeOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        format!("{}-{}", self.min, self.max)
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// NumberOptionHandler
// ---------------------------------------------------------------------------

/// Accepts a 64-bit integer within `[min, max]`; `min == -1` / `max == -1`
/// mean "unbounded". Mirrors the C++ `NumberOptionHandler`.
pub struct NumberOptionHandler {
    base: AbstractOptionHandler,
    min: i64,
    max: i64,
}

impl NumberOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(pref, NO_DESCRIPTION, NO_DEFAULT_VALUE, -1, -1, '\0')
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        min: i64,
        max: i64,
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
            min,
            max,
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        match util::parse_ll_int_no_throw(optarg) {
            Some(number) => self.parse_arg_number(option, number),
            None => Err(Exception::new(
                "OptionHandlerImpl.cc",
                0,
                format!("Bad number {}", optarg),
            )),
        }
    }

    /// C++ `NumberOptionHandler::parseArg(Option&, int64_t)`.
    fn parse_arg_number(&self, option: &mut Options, number: i64) -> Result<(), Exception> {
        if (self.min == -1 || self.min <= number) && (self.max == -1 || number <= self.max) {
            option.put(&self.base.get_pref(), &util::itos(number, false));
            return Ok(());
        }

        let msg = if self.min == -1 && self.max != -1 {
            format!(
                "{} must be smaller than or equal to {}.",
                self.base.get_pref(),
                self.max
            )
        } else if self.min != -1 && self.max != -1 {
            format!(
                "{} must be between {} and {}.",
                self.base.get_pref(),
                self.min,
                self.max
            )
        } else if self.min != -1 && self.max == -1 {
            format!(
                "{} must be greater than or equal to {}.",
                self.base.get_pref(),
                self.min
            )
        } else {
            format!("{} must be a number.", self.base.get_pref())
        };
        Err(Exception::new("OptionHandlerImpl.cc", 0, msg))
    }
}

impl OptionHandler for NumberOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        let mut values = String::new();
        if self.min == -1 {
            values.push('*');
        } else {
            values.push_str(&util::itos(self.min, false));
        }
        values.push('-');
        if self.max == -1 {
            values.push('*');
        } else {
            values.push_str(&util::itos(self.max, false));
        }
        values
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// UnitNumberOptionHandler
// ---------------------------------------------------------------------------

/// Like [`NumberOptionHandler`], but the value may carry a `K`/`M` unit
/// suffix expanded via `util::get_real_size`. Mirrors the C++
/// `UnitNumberOptionHandler`, which derives from `NumberOptionHandler`.
pub struct UnitNumberOptionHandler {
    number: NumberOptionHandler,
}

impl UnitNumberOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(pref, NO_DESCRIPTION, NO_DEFAULT_VALUE, -1, -1, '\0')
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        min: i64,
        max: i64,
        short_name: char,
    ) -> Self {
        Self {
            number: NumberOptionHandler::new_with_args(
                pref,
                description,
                default_value,
                min,
                max,
                short_name,
            ),
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        let num =
            util::get_real_size(optarg).map_err(|e| Exception::new("util.cc", 0, e))?;
        self.number.parse_arg_number(option, num)
    }
}

impl OptionHandler for UnitNumberOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base().get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        self.number.create_possible_values_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        self.number.base()
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        self.number.base_mut()
    }
}

// ---------------------------------------------------------------------------
// FloatNumberOptionHandler
// ---------------------------------------------------------------------------

/// Accepts a floating point number within `[min, max]`; a negative `min`/
/// `max` means "unbounded". Mirrors the C++ `FloatNumberOptionHandler`.
pub struct FloatNumberOptionHandler {
    base: AbstractOptionHandler,
    min: f64,
    max: f64,
}

impl FloatNumberOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(pref, NO_DESCRIPTION, NO_DEFAULT_VALUE, -1.0, -1.0, '\0')
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        min: f64,
        max: f64,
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
            min,
            max,
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        // C++ uses strtod, which never fails: unparseable input yields 0.0.
        // Mirror that with a lenient parse.
        let number = util::parse_double_no_throw(optarg).unwrap_or(0.0);
        if (self.min < 0.0 || self.min <= number) && (self.max < 0.0 || number <= self.max) {
            option.put(&self.base.get_pref(), optarg);
        } else {
            let msg = if self.min < 0.0 && self.max >= 0.0 {
                format!(
                    "{} must be smaller than or equal to {:.1}.",
                    self.base.get_pref(),
                    self.max
                )
            } else if self.min >= 0.0 && self.max >= 0.0 {
                format!(
                    "{} must be between {:.1} and {:.1}.",
                    self.base.get_pref(),
                    self.min,
                    self.max
                )
            } else if self.min >= 0.0 && self.max < 0.0 {
                format!(
                    "{} must be greater than or equal to {:.1}.",
                    self.base.get_pref(),
                    self.min
                )
            } else {
                format!("{} must be a number.", self.base.get_pref())
            };
            return Err(Exception::new("OptionHandlerImpl.cc", 0, msg));
        }
        Ok(())
    }
}

impl OptionHandler for FloatNumberOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        let mut values_string = String::new();
        if self.min < 0.0 {
            values_string.push('*');
        } else {
            values_string.push_str(&format!("{:.1}", self.min));
        }
        values_string.push('-');
        if self.max < 0.0 {
            values_string.push('*');
        } else {
            values_string.push_str(&format!("{:.1}", self.max));
        }
        values_string
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// DefaultOptionHandler
// ---------------------------------------------------------------------------

/// Accepts any string (empty included, unless [`set_allow_empty`] disables
/// it). Mirrors the C++ `DefaultOptionHandler`.
pub struct DefaultOptionHandler {
    base: AbstractOptionHandler,
    possible_values_string: String,
    allow_empty: bool,
}

impl DefaultOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(
            pref,
            NO_DESCRIPTION,
            NO_DEFAULT_VALUE,
            "",
            ArgType::ReqArg,
            '\0',
        )
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        possible_values_string: &str,
        arg_type: ArgType,
        short_name: char,
    ) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                default_value,
                arg_type,
                short_name,
            ),
            possible_values_string: possible_values_string.to_string(),
            allow_empty: true,
        }
    }

    /// C++ `DefaultOptionHandler::setAllowEmpty`.
    pub fn set_allow_empty(&mut self, allow: bool) {
        self.allow_empty = allow;
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        if !self.allow_empty && optarg.is_empty() {
            return Err(Exception::new(
                "OptionHandlerImpl.cc",
                0,
                "Empty string is not allowed",
            ));
        }
        option.put(&self.base.get_pref(), optarg);
        Ok(())
    }
}

impl OptionHandler for DefaultOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        self.possible_values_string.clone()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// CumulativeOptionHandler
// ---------------------------------------------------------------------------

/// Appends the new value to the current one, separated by `delim`. Mirrors
/// the C++ `CumulativeOptionHandler`.
pub struct CumulativeOptionHandler {
    base: AbstractOptionHandler,
    delim: String,
    possible_values_string: String,
}

impl CumulativeOptionHandler {
    pub fn new(
        pref: &str,
        description: &str,
        default_value: &str,
        delim: &str,
    ) -> Self {
        Self::new_with_args(pref, description, default_value, delim, "", ArgType::ReqArg, '\0')
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        delim: &str,
        possible_values_string: &str,
        arg_type: ArgType,
        short_name: char,
    ) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                default_value,
                arg_type,
                short_name,
            ),
            delim: delim.to_string(),
            possible_values_string: possible_values_string.to_string(),
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        let mut value = option.get_str(&self.base.get_pref());
        value.push_str(optarg);
        value.push_str(&self.delim);
        option.put(&self.base.get_pref(), &value);
        Ok(())
    }
}

impl OptionHandler for CumulativeOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        self.possible_values_string.clone()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// IndexOutOptionHandler
// ---------------------------------------------------------------------------

/// Accumulates `INDEX=PATH` lines. Mirrors the C++ `IndexOutOptionHandler`.
pub struct IndexOutOptionHandler {
    base: AbstractOptionHandler,
}

impl IndexOutOptionHandler {
    pub fn new(pref: &str, description: &str) -> Self {
        Self::new_with_args(pref, description, '\0')
    }

    pub fn new_with_args(pref: &str, description: &str, short_name: char) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                NO_DEFAULT_VALUE,
                ArgType::ReqArg,
                short_name,
            ),
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        // See optarg is in the format of "INDEX=PATH". The parsed values are
        // discarded; the call validates the syntax.
        util::parse_index_path(optarg)
            .map_err(|e| Exception::new("OptionHandlerImpl.cc", 0, e))?;
        let mut value = option.get_str(&self.base.get_pref());
        value.push_str(optarg);
        value.push('\n');
        option.put(&self.base.get_pref(), &value);
        Ok(())
    }
}

impl OptionHandler for IndexOutOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        "INDEX=PATH".to_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// ChecksumOptionHandler
// ---------------------------------------------------------------------------

/// Validates `HASH_TYPE=HEX_DIGEST` arguments. Mirrors the C++
/// `ChecksumOptionHandler`.
pub struct ChecksumOptionHandler {
    base: AbstractOptionHandler,
    /// Message digest types acceptable for this option. Empty means that it
    /// accepts all supported types.
    acceptable_types: Vec<String>,
}

impl ChecksumOptionHandler {
    pub fn new(pref: &str, description: &str) -> Self {
        Self::new_with_args(pref, description, '\0')
    }

    pub fn new_with_args(pref: &str, description: &str, short_name: char) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                NO_DEFAULT_VALUE,
                ArgType::ReqArg,
                short_name,
            ),
            acceptable_types: Vec::new(),
        }
    }

    pub fn new_with_acceptable_types(
        pref: &str,
        description: &str,
        acceptable_types: Vec<String>,
        short_name: char,
    ) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                NO_DEFAULT_VALUE,
                ArgType::ReqArg,
                short_name,
            ),
            acceptable_types,
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        let (mut hash_type, hex_digest) = util::divide(optarg, b'=', true);
        if !self.acceptable_types.is_empty()
            && !self
                .acceptable_types
                .iter()
                .any(|t| t == &hash_type)
        {
            return Err(Exception::new(
                "OptionHandlerImpl.cc",
                0,
                format!("Checksum type {} is not acceptable", hash_type),
            ));
        }
        util::lowercase(&mut hash_type);
        let mut hex_digest = hex_digest;
        util::lowercase(&mut hex_digest);
        if !MessageDigest::is_valid_hash(&hash_type, &hex_digest) {
            return Err(Exception::new(
                "OptionHandlerImpl.cc",
                0,
                "Unrecognized checksum",
            ));
        }
        option.put(&self.base.get_pref(), optarg);
        Ok(())
    }
}

impl OptionHandler for ChecksumOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        "HASH_TYPE=HEX_DIGEST".to_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// ParameterOptionHandler
// ---------------------------------------------------------------------------

/// Accepts only values from a fixed list. Mirrors the C++
/// `ParameterOptionHandler`.
pub struct ParameterOptionHandler {
    base: AbstractOptionHandler,
    valid_param_values: Vec<String>,
}

impl ParameterOptionHandler {
    pub fn new(pref: &str, valid_param_values: Vec<String>) -> Self {
        Self::new_with_args(
            pref,
            NO_DESCRIPTION,
            NO_DEFAULT_VALUE,
            valid_param_values,
            '\0',
        )
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        valid_param_values: Vec<String>,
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
            valid_param_values,
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        if !self.valid_param_values.iter().any(|v| v == optarg) {
            let mut msg = format!("{} must be one of the following:", self.base.get_pref());
            if self.valid_param_values.is_empty() {
                msg.push_str("''");
            } else {
                for p in &self.valid_param_values {
                    msg.push('\'');
                    msg.push_str(p);
                    msg.push_str("' ");
                }
            }
            return Err(Exception::new("OptionHandlerImpl.cc", 0, msg));
        }
        option.put(&self.base.get_pref(), optarg);
        Ok(())
    }
}

impl OptionHandler for ParameterOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        let mut s = String::new();
        for p in &self.valid_param_values {
            s.push_str(p);
            s.push_str(", ");
        }
        util::strip_with(&s, b", ")
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// HttpProxyOptionHandler
// ---------------------------------------------------------------------------

/// Normalizes proxy URLs: a missing scheme becomes `http://`, the protocol
/// is forced to `http`, and the result is re-constructed via the URI
/// machinery. Mirrors the C++ `HttpProxyOptionHandler`.
pub struct HttpProxyOptionHandler {
    base: AbstractOptionHandler,
    // C++ resolves `option::k2p(<pref>-user)` / `option::k2p(<pref>-passwd)`
    // here but never reads them again; keep the derived keys for parity.
    #[allow(dead_code)]
    proxy_user_pref: String,
    #[allow(dead_code)]
    proxy_passwd_pref: String,
}

impl HttpProxyOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(pref, NO_DESCRIPTION, NO_DEFAULT_VALUE, '\0')
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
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
            proxy_user_pref: format!("{}-user", pref),
            proxy_passwd_pref: format!("{}-passwd", pref),
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        if optarg.is_empty() {
            option.put(&self.base.get_pref(), optarg);
        } else {
            let uri_str;
            if util::starts_with(optarg, "http://")
                || util::starts_with(optarg, "https://")
                || util::starts_with(optarg, "ftp://")
            {
                uri_str = optarg.to_string();
            } else {
                uri_str = format!("http://{}", optarg);
            }
            let mut us = uri::UriStruct::new();
            if !uri::parse(&mut us, &uri_str) {
                return Err(Exception::new(
                    "OptionHandlerImpl.cc",
                    0,
                    "unrecognized proxy format",
                ));
            }
            us.protocol = "http".to_string();
            option.put(&self.base.get_pref(), &uri::construct(&us));
        }
        Ok(())
    }
}

impl OptionHandler for HttpProxyOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        "[http://][USER:PASSWORD@]HOST[:PORT]".to_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// PrioritizePieceOptionHandler
// ---------------------------------------------------------------------------

/// Validates `head`/`tail` piece-range specifications. Mirrors the C++
/// `PrioritizePieceOptionHandler`.
pub struct PrioritizePieceOptionHandler {
    base: AbstractOptionHandler,
}

impl PrioritizePieceOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(pref, NO_DESCRIPTION, NO_DEFAULT_VALUE, '\0')
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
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
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        // Parse optarg against empty FileEntry list to detect syntax error.
        // C++ passes pieceLength=1024 and relies on the defaultSize=1MiB
        // default of util::parsePrioritizePieceRange.
        let mut result: Vec<usize> = Vec::new();
        util::parse_prioritize_piece_range(&mut result, optarg, &[], 1024, 1048576)
            .map_err(|e| Exception::new("OptionHandlerImpl.cc", 0, e))?;
        option.put(&self.base.get_pref(), optarg);
        Ok(())
    }
}

impl OptionHandler for PrioritizePieceOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        "head[=SIZE], tail[=SIZE]".to_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// OptimizeConcurrentDownloadsOptionHandler
// ---------------------------------------------------------------------------

/// Accepts `true`, `false` or an `A:B` coefficient pair (stored in the
/// separate coeffA/coeffB prefs). Mirrors the C++
/// `OptimizeConcurrentDownloadsOptionHandler`.
pub struct OptimizeConcurrentDownloadsOptionHandler {
    base: AbstractOptionHandler,
}

impl OptimizeConcurrentDownloadsOptionHandler {
    pub fn new(pref: &str) -> Self {
        Self::new_with_args(pref, NO_DESCRIPTION, NO_DEFAULT_VALUE, '\0')
    }

    pub fn new_with_args(
        pref: &str,
        description: &str,
        default_value: &str,
        short_name: char,
    ) -> Self {
        Self {
            base: AbstractOptionHandler::new(
                pref,
                description,
                default_value,
                ArgType::OptArg,
                short_name,
            ),
        }
    }

    fn parse_arg(&self, option: &mut Options, optarg: &str) -> Result<(), Exception> {
        if optarg == A2_V_TRUE || optarg.is_empty() {
            option.put(&self.base.get_pref(), A2_V_TRUE);
        } else if optarg == A2_V_FALSE {
            option.put(&self.base.get_pref(), A2_V_FALSE);
        } else {
            let (coeff_a, coeff_b) = util::divide(optarg, b':', true);

            if coeff_b.is_empty() {
                return Err(Exception::new(
                    "OptionHandlerImpl.cc",
                    0,
                    format!(
                        "{} must be either 'true', 'false' or a pair numeric coefficients A and B under the form 'A:B'.",
                        self.base.get_pref()
                    ),
                ));
            }

            for (pref_key, coeff) in [
                (
                    PREF_OPTIMIZE_CONCURRENT_DOWNLOADS_COEFFA,
                    coeff_a.as_str(),
                ),
                (
                    PREF_OPTIMIZE_CONCURRENT_DOWNLOADS_COEFFB,
                    coeff_b.as_str(),
                ),
            ] {
                // C++ validates with strtod: errno must stay 0 and the whole
                // string must be consumed. Note strtod("") leaves end ==
                // start, so an empty coefficient passes the C++ check.
                if !coeff.is_empty() && coeff.parse::<f64>().is_err() {
                    return Err(Exception::new(
                        "OptionHandlerImpl.cc",
                        0,
                        format!("Bad number '{}'", coeff),
                    ));
                }
                option.put(pref_key, coeff);
            }
            option.put(&self.base.get_pref(), A2_V_TRUE);
        }
        Ok(())
    }
}

impl OptionHandler for OptimizeConcurrentDownloadsOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        self.parse_arg(option, arg)
            .map_err(|e| wrap_option_handler_exception(self.base.get_name(), e))
    }

    fn create_possible_values_string(&self) -> String {
        "true, false, A:B".to_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// DeprecatedOptionHandler
// ---------------------------------------------------------------------------

/// This class is used to deprecate an option and optionally handle its
/// option value using a replacing option. Mirrors the C++
/// `DeprecatedOptionHandler`, which derives directly from `OptionHandler`
/// and delegates every method to the wrapped deprecated handler.
pub struct DeprecatedOptionHandler {
    // Identity mirror of the wrapped handler; all trait methods below
    // delegate to `dep_opt_handler`, so this is only ever read through the
    // required `base`/`base_mut` accessors.
    base: AbstractOptionHandler,
    dep_opt_handler: Box<dyn OptionHandler>,
    rep_opt_handler: Option<Box<dyn OptionHandler>>,
    still_work: bool,
    // C++ appends this to its A2_LOG_WARN deprecation notices; there is no
    // logger in this crate yet, so the field is stored but unused.
    #[allow(dead_code)]
    additional_message: String,
}

impl DeprecatedOptionHandler {
    pub fn new(dep_opt_handler: Box<dyn OptionHandler>) -> Self {
        Self::new_with_args(dep_opt_handler, None, false, String::new())
    }

    /// `dep_opt_handler` is the deprecated option and `rep_opt_handler` is
    /// the replacing new option. If there is no replacing option, specify
    /// `None`. If there is no replacing option, but the option still lives,
    /// give `true` to `still_work`.
    pub fn new_with_args(
        dep_opt_handler: Box<dyn OptionHandler>,
        rep_opt_handler: Option<Box<dyn OptionHandler>>,
        still_work: bool,
        additional_message: String,
    ) -> Self {
        let mut dep = dep_opt_handler;
        // C++ constructor tags the deprecated handler.
        dep.add_tag(TAG_DEPRECATED);
        let base = AbstractOptionHandler::new(
            dep.get_name(),
            dep.get_description(),
            dep.get_default_value(),
            dep.get_arg_type(),
            dep.get_short_name(),
        );
        Self {
            base,
            dep_opt_handler: dep,
            rep_opt_handler,
            still_work,
            additional_message,
        }
    }
}

impl OptionHandler for DeprecatedOptionHandler {
    fn parse(&self, option: &mut Options, arg: &str) -> Result<(), Exception> {
        if let Some(rep) = &self.rep_opt_handler {
            // C++: A2_LOG_WARN("--<dep> option is deprecated. Use --<rep> option instead. <msg>")
            rep.parse(option, arg)
        } else if self.still_work {
            // C++: A2_LOG_WARN("--<dep> option will be deprecated in the future release. <msg>")
            self.dep_opt_handler.parse(option, arg)
        } else {
            // C++: A2_LOG_WARN("--<dep> option is deprecated. <msg>") - the
            // value is discarded.
            Ok(())
        }
    }

    fn create_possible_values_string(&self) -> String {
        self.dep_opt_handler.create_possible_values_string()
    }

    fn base(&self) -> &AbstractOptionHandler {
        &self.base
    }

    fn base_mut(&mut self) -> &mut AbstractOptionHandler {
        &mut self.base
    }

    fn has_tag(&self, tag: u32) -> bool {
        self.dep_opt_handler.has_tag(tag)
    }

    fn add_tag(&mut self, tag: u32) {
        self.dep_opt_handler.add_tag(tag);
    }

    fn to_tag_string(&self) -> String {
        self.dep_opt_handler.to_tag_string()
    }

    fn get_name(&self) -> &str {
        self.dep_opt_handler.get_name()
    }

    fn get_description(&self) -> &str {
        self.dep_opt_handler.get_description()
    }

    fn get_default_value(&self) -> &str {
        self.dep_opt_handler.get_default_value()
    }

    fn is_hidden(&self) -> bool {
        self.dep_opt_handler.is_hidden()
    }

    fn hide(&mut self) {
        self.dep_opt_handler.hide();
    }

    fn get_pref(&self) -> &str {
        self.dep_opt_handler.get_pref()
    }

    fn get_arg_type(&self) -> ArgType {
        self.dep_opt_handler.get_arg_type()
    }

    fn get_short_name(&self) -> char {
        self.dep_opt_handler.get_short_name()
    }

    fn get_erase_after_parse(&self) -> bool {
        self.dep_opt_handler.get_erase_after_parse()
    }

    fn set_erase_after_parse(&mut self, erase_after_parse: bool) {
        self.dep_opt_handler
            .set_erase_after_parse(erase_after_parse);
    }

    fn get_initial_option(&self) -> bool {
        self.dep_opt_handler.get_initial_option()
    }

    fn set_initial_option(&mut self, f: bool) {
        self.dep_opt_handler.set_initial_option(f);
    }

    fn get_change_option(&self) -> bool {
        self.dep_opt_handler.get_change_option()
    }

    fn set_change_option(&mut self, f: bool) {
        self.dep_opt_handler.set_change_option(f);
    }

    fn get_change_option_for_reserved(&self) -> bool {
        self.dep_opt_handler.get_change_option_for_reserved()
    }

    fn set_change_option_for_reserved(&mut self, f: bool) {
        self.dep_opt_handler.set_change_option_for_reserved(f);
    }

    fn get_change_global_option(&self) -> bool {
        self.dep_opt_handler.get_change_global_option()
    }

    fn set_change_global_option(&mut self, f: bool) {
        self.dep_opt_handler.set_change_global_option(f);
    }

    fn get_cumulative(&self) -> bool {
        self.dep_opt_handler.get_cumulative()
    }

    fn set_cumulative(&mut self, f: bool) {
        self.dep_opt_handler.set_cumulative(f);
    }
}
