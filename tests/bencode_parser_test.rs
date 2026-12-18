// Migrated from aria2 ValueBaseBencodeParserTest.cc
//
// NOTE: aria2-src/test has no BencodeParserTest.cc; the C++ test that covers
// bittorrent::ValueBaseBencodeParser (src/BencodeParser.cc) is
// ValueBaseBencodeParserTest.cc, so that is what this file migrates.
//
// ValueBaseBencodeParser is implemented in aria2_rs::value_base_bencode_parser;
// it parses bencoded input into a json/value_base::ValueBase tree with the
// same observable behaviour as the C++ GenericParser<BencodeParser, ...>
// (parseFinal out parameter, 50 level nesting limit, tolerance for the non
// standard float integers that aria2 parses as 0).

use aria2_rs::value_base::ValueBase;
use aria2_rs::value_base_bencode_parser::ValueBaseBencodeParser;

#[cfg(test)]
mod tests {
    use super::*;

    /// C++ `checkDecodeError`: the input must fail to parse with a negative
    /// error code and yield no value.
    fn check_decode_error(src: &str) {
        let parser = ValueBaseBencodeParser::new();
        let (value, error) = parser.parse_final(src.as_bytes());
        assert!(value.is_none(), "expected no value for input {:?}", src);
        assert!(error < 0, "expected negative error for input {:?}", src);
    }

    fn int_of(v: &ValueBase) -> i64 {
        v.as_integer().unwrap_or_else(|| panic!("not an integer: {:?}", v))
    }

    fn str_of(v: &ValueBase) -> String {
        v.as_str().unwrap_or_else(|| panic!("not a string: {:?}", v))
            .to_string()
    }

    // CPPUNIT_TEST(testParseUpdate);
    #[test]
    fn test_parse_update() {
        let parser = ValueBaseBencodeParser::new();

        {
            // empty string
            let (s, _error) = parser.parse_final(b"0:");
            let s = s.expect("expected a value");
            assert_eq!("", str_of(&s));
        }
        {
            // integer 0
            let (s, _error) = parser.parse_final(b"i0e");
            let s = s.expect("expected a value");
            assert_eq!(0, int_of(&s));
        }
        {
            // empty dict
            let (d, _error) = parser.parse_final(b"de");
            let d = d.expect("expected a value");
            assert!(d.as_dict().unwrap().is_empty());
        }
        {
            // empty list
            let (l, _error) = parser.parse_final(b"le");
            let l = l.expect("expected a value");
            assert!(l.as_list().unwrap().is_empty());
        }
        {
            // string
            let (s, _error) = parser.parse_final(b"3:foo");
            let s = s.expect("expected a value");
            assert_eq!("foo", str_of(&s));
        }
        {
            // largest integer
            let (s, _error) = parser.parse_final(b"i9223372036854775807e");
            let s = s.expect("expected a value");
            assert_eq!(i64::MAX, int_of(&s));
        }
        {
            // float number, ignored and always 0.
            let (s, _error) = parser.parse_final(b"i+343243.342E-1333e");
            let s = s.expect("expected a value");
            assert_eq!(0, int_of(&s));
        }
        {
            // dict, size 1
            let (d, _error) = parser.parse_final(b"d3:fooi123ee");
            let d = d.expect("expected a value");
            let dict = d.as_dict().unwrap();
            assert_eq!(123, int_of(dict.get("foo").unwrap()));
        }
        {
            // dict, size 2
            let (d, _error) = parser.parse_final(b"d3:fooi123e3:bar1:ee");
            let d = d.expect("expected a value");
            let dict = d.as_dict().unwrap();
            assert_eq!(2, dict.len());
            assert_eq!(123, int_of(dict.get("foo").unwrap()));
            assert_eq!("e", str_of(dict.get("bar").unwrap()));
        }
        {
            // list, size 1
            let (l, _error) = parser.parse_final(b"l3:fooe");
            let l = l.expect("expected a value");
            let list = l.as_list().unwrap();
            assert_eq!(1, list.len());
            assert_eq!("foo", str_of(&list[0]));
        }
        {
            // list, size 2
            let (l, _error) = parser.parse_final(b"l3:fooi123ee");
            let l = l.expect("expected a value");
            let list = l.as_list().unwrap();
            assert_eq!(2, list.len());
            assert_eq!("foo", str_of(&list[0]));
            assert_eq!(123, int_of(&list[1]));
        }
        {
            // string, integer and list in dict
            let (r, _error) =
                parser.parse_final(b"d4:name5:aria24:sizei12345678900e5:filesl3:bin3:docee");
            let r = r.expect("expected a value");
            let dict = r.as_dict().unwrap();
            assert_eq!("aria2", str_of(dict.get("name").unwrap()));
            assert_eq!(12345678900, int_of(dict.get("size").unwrap()));
            let list = dict.get("files").unwrap().as_list().unwrap();
            assert_eq!(2, list.len());
            assert_eq!("bin", str_of(&list[0]));
            assert_eq!("doc", str_of(&list[1]));
        }
        {
            // dict in list
            let (r, _error) = parser.parse_final(b"ld1:ki123eee");
            let r = r.expect("expected a value");
            let list = r.as_list().unwrap();
            assert_eq!(1, list.len());
            let dict = list[0].as_dict().unwrap();
            assert_eq!(123, int_of(dict.get("k").unwrap()));
        }
        {
            // empty key is allowed
            let (_s, _error) = parser.parse_final(b"d0:1:ve");
        }
        {
            // empty encoded data yields no value.
            let (s, _error) = parser.parse_final(b"");
            assert!(s.is_none());
        }

        // integer, without ending 'e'
        check_decode_error("i3");
        // dict, without ending 'e'
        check_decode_error("d");
        // list, without ending 'e'
        check_decode_error("l");
        // string, less than the specified length.
        check_decode_error("3:ab");
        // string, but length is invalid
        check_decode_error("x:abc");
        // string with minus length
        check_decode_error("-1:a");
        // too deep structure
        check_decode_error(&format!("{}{}", "l".repeat(51), "e".repeat(51)));
        check_decode_error(&format!(
            "{}{}{}",
            "l".repeat(50),
            "d3:fooi100ee",
            "e".repeat(50)
        ));
        // float number, but including bad characters
        check_decode_error("i-1.134a+33e");
        check_decode_error("ixe");
        // empty number
        check_decode_error("ie");

        {
            // ignore trailing garbage at the end of the input.
            let (s, error) = parser.parse_final(b"5:aria2trail");
            let s = s.expect("expected a value");
            assert_eq!("aria2", str_of(&s));
            // Get trailing garbage position
            assert_eq!(7, error);
        }

        {
            // dict, empty member name
            let (d, _error) = parser.parse_final(b"d0:i123ee");
            let d = d.expect("expected a value");
            let dict = d.as_dict().unwrap();
            assert_eq!(123, int_of(dict.get("").unwrap()));
        }
    }
}