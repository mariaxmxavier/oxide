use super::super::LogStream;

#[test]
fn streams_map_to_adr_file_names() {
    assert_eq!(LogStream::Installation.file_name(), "installation.jsonl");
    assert_eq!(LogStream::Configuration.file_name(), "configuration.jsonl");
    assert_eq!(LogStream::Runtime.file_name(), "runtime.jsonl");
}
