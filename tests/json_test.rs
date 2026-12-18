// Migrated from aria2-src/test/JsonTest.cc
//
// Tests for the json helper layer (json.h): json::encode for serializing
// json::ValueBase trees to JSON text, and json::decodeGetParams for
// decoding JSON-RPC HTTP GET parameters (base64+percent-encoded "params",
// "method", "id", "jsoncallback").

use aria2_rs::base64;
use aria2_rs::json;
use aria2_rs::value_base::ValueBase;

/// Mirrors JsonTest::testEncode.
///
/// json::encode serializes ValueBase trees:
/// - A Dict with keys name="aria2", loc=80000, files=["aria2c"],
///   attrs={"license":"GPL"} encodes (keys sorted) to
///   {"attrs":{"license":"GPL"},"files":["aria2c"],"loc":80000,"name":"aria2"}.
/// - A List with the string "\"\/\b\f\n\r\t (backslash, quote, slash,
///   control chars) encodes to ["\"\\\/\b\f\n\r\t"] with proper escaping.
/// - A string containing byte 0x1F encodes as ["\u001F"].
/// - Bools and null encode to [true,false,null].
#[test]
fn test_encode() {
    {
        let mut dict = ValueBase::dict();
        dict.put("name", ValueBase::string("aria2"));
        dict.put("loc", ValueBase::integer(80000));
        let mut files = ValueBase::list();
        files.append(ValueBase::string("aria2c"));
        dict.put("files", files);
        let mut attrs = ValueBase::dict();
        attrs.put("license", ValueBase::string("GPL"));
        dict.put("attrs", attrs);

        assert_eq!(
            json::encode(&dict),
            "{\"attrs\":{\"license\":\"GPL\"},\"files\":[\"aria2c\"],\"loc\":80000,\"name\":\"aria2\"}"
        );
    }
    {
        // Input string characters: " \ / <0x08> <0x0C> <0x0A> <0x0D> <0x09>
        let input: Vec<u8> = vec![b'"', b'\\', b'/', 0x08, 0x0C, 0x0A, 0x0D, 0x09];
        let mut list = ValueBase::list();
        list.append(ValueBase::string_bytes(&input));

        // Each byte is escaped: " -> \"  \ -> \\  / -> \/  and the control
        // bytes -> \b \f \n \r \t.
        let expected = "[\"\\\"\\\\\\/\\b\\f\\n\\r\\t\"]";
        assert_eq!(json::encode(&list), expected);
    }
    {
        let mut list = ValueBase::list();
        list.append(ValueBase::string_bytes(&[0x1F]));
        assert_eq!(json::encode(&list), "[\"\\u001F\"]");
    }
    {
        let mut list = ValueBase::list();
        list.append(ValueBase::boolean(true));
        list.append(ValueBase::boolean(false));
        list.append(ValueBase::null());
        assert_eq!(json::encode(&list), "[true,false,null]");
    }
}

/// Mirrors JsonTest::testDecodeGetParams.
///
/// json::decodeGetParams parses a JSON-RPC HTTP GET query string into
/// JsonGetParam { request, callback }:
/// - "?params=<percent-encoded base64 of [1,2,3]>&method=sum&id=300&jsoncallback=cb"
///   decodes params to [1,2,3] and yields request
///   {"method":"sum","id":"300","params":[1,2,3]} with callback "cb".
/// - "?params=<base64 of [{}]>&jsoncallback=cb" yields request "[{}]"
///   with callback "cb".
/// - "?method=sum&id=300" (no params) yields request
///   {"method":"sum","id":"300"} with an empty callback.
#[test]
fn test_decode_get_params() {
    {
        let s = "[1,2,3]";
        let param = json::percent_encode(&base64::encode(s.as_bytes()));
        let query = format!("?params={}&method=sum&id=300&jsoncallback=cb", param);
        let gparam = json::decode_get_params(&query);
        assert_eq!(
            gparam.request,
            "{\"method\":\"sum\",\"id\":\"300\",\"params\":[1,2,3]}"
        );
        assert_eq!(gparam.callback, "cb");
    }
    {
        let s = "[{}]";
        let param = json::percent_encode(&base64::encode(s.as_bytes()));
        let query = format!("?params={}&jsoncallback=cb", param);
        let gparam = json::decode_get_params(&query);
        assert_eq!(gparam.request, "[{}]");
        assert_eq!(gparam.callback, "cb");
    }
    {
        let query = "?method=sum&id=300";
        let gparam = json::decode_get_params(query);
        assert_eq!(gparam.request, "{\"method\":\"sum\",\"id\":\"300\"}");
        assert_eq!(gparam.callback, "");
    }
}