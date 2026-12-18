//! Migrated from aria2 `fmt.h`.
//!
//! C-style string formatting. In the C++ original, `fmt` behaves like
//! `snprintf`: it takes a printf-style format string and variadic arguments.
//! In Rust the idiomatic equivalent is [`format!`]; this module provides a
//! thin wrapper so that existing tests can be ported mechanically.

/// Formats a string using printf-style format specifiers.
///
/// This is a simplified wrapper around Rust's `format!` macro for migration
/// purposes. The C++ original supports `%d`, `%s`, `%u`, etc.; the Rust port
/// accepts a template with `{}` placeholders and a slice of display arguments.
///
/// # Arguments
///
/// * `template` - A format string with `{}` placeholders.
/// * `args` - A slice of values to substitute into the placeholders.
///
/// # Returns
///
/// The formatted string.
pub fn fmt(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut result = String::with_capacity(template.len());
    let mut arg_iter = args.iter();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' && chars.peek() == Some(&'}') {
            chars.next(); // consume '}'
            if let Some(arg) = arg_iter.next() {
                result.push_str(&arg.to_string());
            }
        } else {
            result.push(c);
        }
    }
    result
}