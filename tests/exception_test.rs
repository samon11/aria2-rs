// Migrated from aria2 test/ExceptionTest.cc

use aria2_rs::exception::{Exception, ERROR_CODE_TIME_OUT};

/// Chained exceptions produce a stack trace listing each exception in order
/// with its source location and error code.
#[test]
fn test_stack_trace() {
    let c1 = Exception::with_error_code("ExceptionTest.cc", 31, "cause1", ERROR_CODE_TIME_OUT);
    let c2 = Exception::with_cause("ExceptionTest.cc", 32, "cause2", c1);
    let e = Exception::with_cause("ExceptionTest.cc", 34, "exception thrown", c2);

    let expected = "Exception: [ExceptionTest.cc:34] errorCode=2 exception thrown\n  -> [ExceptionTest.cc:32] errorCode=2 cause2\n  -> [ExceptionTest.cc:31] errorCode=2 cause1\n";
    assert_eq!(e.stack_trace(), expected);
}