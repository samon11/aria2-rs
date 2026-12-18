// Migrated from aria2 test/RpcResponseTest.cc
//
// Tests for rpc::toJson / rpc::toJsonBatch / rpc::toXml and RpcResponse.

use aria2_rs::rpc_response::{to_json, to_json_batch, to_xml, Authorization, RpcResponse};
use aria2_rs::value_base::ValueBase;

/// Mirrors RpcResponseTest::testToJson.
#[test]
fn test_to_json() {
    // 1. Success response.
    let mut param = ValueBase::list();
    param.append(ValueBase::integer(1));
    let success = RpcResponse::new(
        0,
        Authorization::Authorized,
        param,
        ValueBase::string("9"),
    );

    assert_eq!(
        to_json(&success, "", false),
        "{\"id\":\"9\",\"jsonrpc\":\"2.0\",\"result\":[1]}"
    );
    // with callback
    assert_eq!(
        to_json(&success, "cb", false),
        "cb({\"id\":\"9\",\"jsonrpc\":\"2.0\",\"result\":[1]})"
    );

    // 2. Error response.
    let mut param = ValueBase::dict();
    param.put("code", ValueBase::integer(1));
    param.put("message", ValueBase::string("HELLO ERROR"));
    let error = RpcResponse::new(
        1,
        Authorization::Authorized,
        param,
        ValueBase::null(),
    );

    assert_eq!(
        to_json(&error, "", false),
        "{\"id\":null,\"jsonrpc\":\"2.0\",\"error\":{\"code\":1,\"message\":\"HELLO ERROR\"}}"
    );
    // with callback
    assert_eq!(
        to_json(&error, "cb", false),
        "cb({\"id\":null,\"jsonrpc\":\"2.0\",\"error\":{\"code\":1,\"message\":\"HELLO ERROR\"}})"
    );

    // 3. Batch response.
    let results = vec![success, error];
    assert_eq!(
        to_json_batch(&results, "", false),
        "[{\"id\":\"9\",\"jsonrpc\":\"2.0\",\"result\":[1]},{\"id\":null,\"jsonrpc\":\"2.0\",\"error\":{\"code\":1,\"message\":\"HELLO ERROR\"}}]"
    );
    // with callback
    assert_eq!(
        to_json_batch(&results, "cb", false),
        "cb([{\"id\":\"9\",\"jsonrpc\":\"2.0\",\"result\":[1]},{\"id\":null,\"jsonrpc\":\"2.0\",\"error\":{\"code\":1,\"message\":\"HELLO ERROR\"}}])"
    );
}

/// Mirrors RpcResponseTest::testToXml (guarded by ENABLE_XML_RPC).
#[test]
fn test_to_xml() {
    let mut param = ValueBase::dict();
    param.put("faultCode", ValueBase::integer(1));
    param.put("faultString", ValueBase::string("No such method: make.hamburger"));
    let res = RpcResponse::new(
        1,
        Authorization::Authorized,
        param,
        ValueBase::null(),
    );

    let expected = r#"<?xml version="1.0"?><methodResponse><fault><value><struct><member><name>faultCode</name><value><int>1</int></value></member><member><name>faultString</name><value><string>No such method: make.hamburger</string></value></member></struct></value></fault></methodResponse>"#;
    assert_eq!(to_xml(&res, false), expected);
}