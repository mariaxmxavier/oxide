use super::super::EnvironmentVariable;

#[test]
fn environment_variable_keeps_name_and_value() {
    let variable = EnvironmentVariable::new("SILL_TRACE", "C:/logs/t.jsonl");
    assert_eq!(variable.name(), "SILL_TRACE");
    assert_eq!(variable.value(), "C:/logs/t.jsonl");
}
