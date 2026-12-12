use super::super::DiscoveryError;
#[test]
fn messages_name_path_and_versions() {
    let error = DiscoveryError::VersionMismatch {
        path: "C:/x/bash.exe".to_owned(),
        expected: "0.5.0".to_owned(),
        actual: "brush 0.5.0".to_owned(),
    };
    assert_eq!(
        error.to_string(),
        "shell at 'C:/x/bash.exe' reports 'brush 0.5.0', expected Brush 0.5.0"
    );
}
