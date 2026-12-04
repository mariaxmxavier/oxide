use super::super::DiscoveryError;
#[test]
fn messages_name_path_and_versions() {
    let error = DiscoveryError::VersionMismatch {
        path: "C:/x/bash.exe".to_owned(),
        expected: "0.6.4".to_owned(),
        actual: "sill 0.6.3".to_owned(),
    };
    assert_eq!(
        error.to_string(),
        "shell at 'C:/x/bash.exe' reports 'sill 0.6.3', expected Sill 0.6.4"
    );
}
