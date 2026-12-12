use super::super::EnvironmentVariable;

#[test]
fn environment_variable_keeps_name_and_value() {
    let variable = EnvironmentVariable::new("OXIDE_TRACE_PATH", "C:/logs/t.jsonl");
    assert_eq!(variable.name(), "OXIDE_TRACE_PATH");
    assert_eq!(variable.value(), "C:/logs/t.jsonl");
}
