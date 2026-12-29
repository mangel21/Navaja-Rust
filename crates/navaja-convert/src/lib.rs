pub mod archive;
pub mod data;
pub mod doc;

pub use archive::{ZipCreateResult, ZipExtractResult, zip_create, zip_extract};
pub use data::{
    ConvertFileResult, DATA_TARGETS, TableData, TableSummary, TextBatch, convert_data_file,
    describe_table, detect_delimiter, parse_delimited, parse_html_table, parse_json_table,
    parse_markdown_table, read_table, write_delimited, write_html_table, write_json_table,
    write_markdown_table,
};
pub use doc::{
    DOC_TARGETS, convert_doc_file, html_to_markdown, html_to_text, markdown_to_html,
    markdown_to_text,
};
