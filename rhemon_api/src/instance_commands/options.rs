// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_api::instance::InvitationInputError;

const OPTION_PREFIX: &str = "--";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{problem}\nusage: rhemon_api {usage}")]
pub struct UsageError {
    pub(super) problem: UsageProblem,
    pub(super) usage: &'static str,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum UsageProblem {
    #[error("unexpected argument: {0}")]
    UnexpectedArgument(String),
    #[error("a {0} is required")]
    MissingArgument(&'static str),
    #[error("{0} needs a value")]
    MissingValue(&'static str),
    #[error("{0} was given more than once")]
    RepeatedOption(&'static str),
    #[error("at least one option is required")]
    MissingOption,
    #[error("{option} must be {expected}")]
    InvalidValue {
        option: &'static str,
        expected: &'static str,
    },
    #[error("{0}")]
    Invitation(#[from] InvitationInputError),
}

pub(super) fn read_options<'a, const N: usize>(
    arguments: &'a [String],
    names: [&'static str; N],
) -> Result<[Option<&'a str>; N], UsageProblem> {
    let mut values = [None; N];
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        let position = names
            .iter()
            .position(|name| name == argument)
            .ok_or_else(|| UsageProblem::UnexpectedArgument(argument.clone()))?;
        let value = remaining
            .next()
            .filter(|value| !value.starts_with(OPTION_PREFIX))
            .ok_or(UsageProblem::MissingValue(names[position]))?;
        if values[position].replace(value.as_str()).is_some() {
            return Err(UsageProblem::RepeatedOption(names[position]));
        }
    }
    Ok(values)
}

pub(super) fn read_only_argument<'a>(
    arguments: &'a [String],
    name: &'static str,
) -> Result<&'a str, UsageProblem> {
    match arguments {
        [] => Err(UsageProblem::MissingArgument(name)),
        [argument] => Ok(argument),
        [_, unexpected, ..] => Err(UsageProblem::UnexpectedArgument(unexpected.clone())),
    }
}

pub(super) fn parse_value<T>(
    value: Option<&str>,
    option: &'static str,
    expected: &'static str,
    parse: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<T>, UsageProblem> {
    value
        .map(|value| parse(value).ok_or(UsageProblem::InvalidValue { option, expected }))
        .transpose()
}
