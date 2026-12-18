// Migrated from aria2 XmlRpcRequestParserControllerTest.cc
//
// Tests for rpc::XmlRpcRequestParserController (the frame stack used while
// building the XML-RPC / JSON value tree).

use aria2_rs::value_base::ValueBase;
use aria2_rs::xml_rpc_request_parser_controller::XmlRpcRequestParserController;

#[cfg(test)]
mod tests {
    use super::*;

    // setUp() / tearDown() are no-ops in the C++ suite.
    //
    // CPPUNIT_TEST(testPopStructFrame);
    #[test]
    fn test_pop_struct_frame() {
        let mut controller = XmlRpcRequestParserController::new();
        controller.set_current_frame_value(ValueBase::dict());
        controller.push_frame();
        controller.set_current_frame_value(ValueBase::string("Hello, aria2"));
        controller.set_current_frame_name("greeting");
        controller.pop_struct_frame();
        let struct_value = controller.current_frame_value().unwrap();
        let dict = struct_value.as_dict().unwrap();
        assert_eq!(1, dict.len());
        assert_eq!(
            "Hello, aria2",
            dict.get("greeting").unwrap().as_str().unwrap()
        );
    }

    // CPPUNIT_TEST(testPopStructFrame_noName);
    #[test]
    fn test_pop_struct_frame_no_name() {
        let mut controller = XmlRpcRequestParserController::new();
        controller.set_current_frame_value(ValueBase::dict());
        controller.push_frame();
        controller.set_current_frame_value(ValueBase::string("Hello, aria2"));
        controller.pop_struct_frame();
        let struct_value = controller.current_frame_value().unwrap();
        // no name -> value is dropped
        assert!(struct_value.as_dict().unwrap().is_empty());
    }

    // CPPUNIT_TEST(testPopStructFrame_noValue);
    #[test]
    fn test_pop_struct_frame_no_value() {
        let mut controller = XmlRpcRequestParserController::new();
        controller.set_current_frame_value(ValueBase::dict());
        controller.push_frame();
        controller.set_current_frame_name("greeting");
        controller.pop_struct_frame();
        let struct_value = controller.current_frame_value().unwrap();
        // no value -> nothing inserted
        assert!(struct_value.as_dict().unwrap().is_empty());
    }

    // CPPUNIT_TEST(testPopArrayFrame);
    #[test]
    fn test_pop_array_frame() {
        let mut controller = XmlRpcRequestParserController::new();
        controller.set_current_frame_value(ValueBase::list());
        controller.push_frame();
        controller.set_current_frame_value(ValueBase::integer(100));
        controller.pop_array_frame();
        let array = controller.current_frame_value().unwrap();
        let list = array.as_list().unwrap();
        assert_eq!(1, list.len());
        assert_eq!(100, list[0].as_integer().unwrap());
    }

    // CPPUNIT_TEST(testPopArrayFrame_noValue);
    #[test]
    fn test_pop_array_frame_no_value() {
        let mut controller = XmlRpcRequestParserController::new();
        controller.set_current_frame_value(ValueBase::list());
        controller.push_frame();
        controller.pop_array_frame();
        let array = controller.current_frame_value().unwrap();
        // no value -> nothing appended
        assert!(array.as_list().unwrap().is_empty());
    }

    // CPPUNIT_TEST(testPopArrayFrame_compound);
    #[test]
    fn test_pop_array_frame_compound() {
        // Builds the following nested structure ([] = array, {key:value} = dict):
        //   [ { "uris":["http://example.org/aria2","http://aria2.sf.net/"],
        //       "options":{ "timeout":120 } },
        //     [ "jp","us" ] ]
        let mut controller = XmlRpcRequestParserController::new();
        controller.set_current_frame_value(ValueBase::list());
        controller.push_frame();

        controller.set_current_frame_value(ValueBase::dict());
        controller.push_frame();

        controller.set_current_frame_name("uris");
        controller.set_current_frame_value(ValueBase::list());
        controller.push_frame();

        controller.set_current_frame_value(ValueBase::string("http://example.org/aria2"));
        controller.pop_array_frame();
        controller.push_frame();

        controller.set_current_frame_value(ValueBase::string("http://aria2.sf.net/"));
        controller.pop_array_frame();

        controller.pop_struct_frame();
        controller.push_frame();

        controller.set_current_frame_name("options");
        controller.set_current_frame_value(ValueBase::dict());
        controller.push_frame();

        controller.set_current_frame_name("timeout");
        controller.set_current_frame_value(ValueBase::integer(120));
        controller.pop_struct_frame();

        controller.pop_struct_frame();

        controller.pop_array_frame();
        controller.push_frame();

        controller.set_current_frame_value(ValueBase::list());
        controller.push_frame();

        controller.set_current_frame_value(ValueBase::string("jp"));
        controller.pop_array_frame();
        controller.push_frame();

        controller.set_current_frame_value(ValueBase::string("us"));
        controller.pop_array_frame();

        controller.pop_array_frame();

        let result = controller.current_frame_value().unwrap();
        let result_list = result.as_list().unwrap();
        let dict = result_list[0].as_dict().unwrap();
        let uris = dict.get("uris").unwrap().as_list().unwrap();
        let options = dict.get("options").unwrap().as_dict().unwrap();
        let country_list = result_list[1].as_list().unwrap();
        assert_eq!("http://aria2.sf.net/", uris[1].as_str().unwrap());
        assert_eq!(120, options.get("timeout").unwrap().as_integer().unwrap());
        assert_eq!("jp", country_list[0].as_str().unwrap());
    }
}