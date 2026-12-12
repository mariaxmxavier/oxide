use std::path::PathBuf;

pub(super) fn absolute(name: &str) -> PathBuf {
    std::env::temp_dir().join("oxide-brush").join(name)
}
