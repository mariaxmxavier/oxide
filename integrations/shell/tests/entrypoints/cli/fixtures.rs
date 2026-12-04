use super::super::{Invocation, UsageError, parse};

pub(super) fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

pub(super) fn parsed(values: &[&str]) -> Result<Invocation, UsageError> {
    parse(&args(values))
}

pub(super) fn message(values: &[&str]) -> String {
    match parsed(values) {
        Err(UsageError(message)) => message,
        Ok(invocation) => unreachable!("expected a usage error, got {invocation:?}"),
    }
}
