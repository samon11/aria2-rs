pub mod entry;
pub mod resource;
pub mod metaurl;
pub mod metalinker;
pub mod parser_controller;
pub mod helper;
pub mod state_machine;
pub mod util;
pub mod metalink2_request_group;
pub mod metalink_post_download_handler;

pub use entry::MetalinkEntry;
pub use resource::{MetalinkResource, ResourceType};
pub use metaurl::MetalinkMetaurl;
pub use metalinker::Metalinker;
pub use parser_controller::MetalinkParserController;
pub use helper::{
    parse_file, parse_file_with_base_uri, parse_binary_stream,
    parse_binary_stream_with_base_uri, parse_and_query, parse_and_query_with_base_uri,
    parse_and_query_binary_stream, group_entry_by_metaurl_name,
};
pub use metalink2_request_group::Metalink2RequestGroup;
pub use metalink_post_download_handler::MetalinkPostDownloadHandler;