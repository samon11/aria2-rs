//! Migrated from aria2 `Exception.h` / `Exception.cc`.
//!
//! In C++, exceptions carry a source location (`file`/`line`), an optional
//! low-level system error number, a message, an application-level error code,
//! and an optional wrapped "cause" exception. `stackTrace()` renders the whole
//! chain. In Rust we model this as a plain data structure and a
//! [`Exception::stack_trace`] method rather than using the unwinding machinery.

/// Mirrors `aria2::error_code::TIME_OUT`.
pub const ERROR_CODE_TIME_OUT: i32 = 2;

/// A source-located exception with an optional cause chain.
#[derive(Debug, Clone)]
pub struct Exception {
    /// Source file name (e.g. `"ExceptionTest.cc"`).
    pub file: String,
    /// Source line number.
    pub line: i32,
    /// Low-level system error number (errno); `0` when unset.
    pub err_num: i32,
    /// Human readable message.
    pub msg: String,
    /// Application-level error code.
    pub error_code: i32,
    /// The exception this one wraps (normally the root cause).
    pub cause: Option<Box<Exception>>,
}

impl Exception {
    /// Creates an exception with no cause and error code
    /// `ERROR_CODE_UNKNOWN_ERROR` (1), matching the C++ default constructor.
    pub fn new(file: impl Into<String>, line: i32, msg: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            line,
            err_num: 0,
            msg: msg.into(),
            error_code: 1,
            cause: None,
        }
    }

    /// Creates an exception with an explicit application error code.
    pub fn with_error_code(
        file: impl Into<String>,
        line: i32,
        msg: impl Into<String>,
        error_code: i32,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            err_num: 0,
            msg: msg.into(),
            error_code,
            cause: None,
        }
    }

    /// Creates an exception that wraps `cause`, inheriting the cause's error
    /// code (mirrors the C++ `Exception(file, line, msg, cause)` ctor).
    pub fn with_cause(
        file: impl Into<String>,
        line: i32,
        msg: impl Into<String>,
        cause: Exception,
    ) -> Self {
        let error_code = cause.error_code;
        Self {
            file: file.into(),
            line,
            err_num: 0,
            msg: msg.into(),
            error_code,
            cause: Some(Box::new(cause)),
        }
    }

    /// Creates an exception that wraps `cause` with an explicit error code.
    pub fn with_cause_and_error_code(
        file: impl Into<String>,
        line: i32,
        msg: impl Into<String>,
        error_code: i32,
        cause: Exception,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            err_num: 0,
            msg: msg.into(),
            error_code,
            cause: Some(Box::new(cause)),
        }
    }

    /// The message (equivalent of C++ `what()`).
    pub fn what(&self) -> &str {
        &self.msg
    }

    /// Renders the exception chain, mirroring C++ `Exception::stackTrace()`.
    pub fn stack_trace(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!("Exception: [{}:{}] ", self.file, self.line));
        if self.err_num != 0 {
            s.push_str(&format!("errNum={} ", self.err_num));
        }
        s.push_str(&format!("errorCode={} ", self.error_code));
        s.push_str(&self.msg);
        s.push('\n');
        let mut e = self.cause.as_deref();
        while let Some(cur) = e {
            s.push_str(&format!("  -> [{}:{}] ", cur.file, cur.line));
            if cur.err_num != 0 {
                s.push_str(&format!("errNum={} ", cur.err_num));
            }
            s.push_str(&format!("errorCode={} ", cur.error_code));
            s.push_str(&cur.msg);
            s.push('\n');
            e = cur.cause.as_deref();
        }
        s
    }
}

/// A `DownloadFailureException`, modelled as an [`Exception`] (the C++ class
/// only adds a `copy()` implementation for the cause chain). Provided so the
/// migrated test reads similarly to the C++ original.
pub type DownloadFailureException = Exception;