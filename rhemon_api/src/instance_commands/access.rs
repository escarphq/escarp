// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_api::instance::{
    AdmissionError, InstanceAccess, RegistrationMode, SettingsChange, SettingsError,
    SettingsRecord, admit_account_by_username, admit_verified_accounts, change_settings,
    read_settings_record, withdraw_admission_by_username,
};
use sqlx::PgPool;

use super::options::{UsageError, UsageProblem, parse_value, read_only_argument, read_options};

const SHOW: &str = "show-instance-access";
const CONFIGURE: &str = "configure-instance-access";
const ADMIT: &str = "admit-account";
const ADMIT_VERIFIED: &str = "admit-verified-accounts";
const WITHDRAW: &str = "withdraw-admission";

const ACCESS_WORDS: [(InstanceAccess, &str); 2] = [
    (InstanceAccess::Private, "private"),
    (InstanceAccess::Public, "public"),
];
const REGISTRATION_WORDS: [(RegistrationMode, &str); 3] = [
    (RegistrationMode::Closed, "closed"),
    (RegistrationMode::InvitationOnly, "invitation-only"),
    (RegistrationMode::Open, "open"),
];

#[derive(Debug, PartialEq, Eq)]
pub enum AccessCommand {
    ShowInstanceAccess,
    ConfigureInstanceAccess {
        access: Option<InstanceAccess>,
        registration: Option<RegistrationMode>,
    },
    AdmitAccount {
        username: String,
    },
    AdmitVerifiedAccounts,
    WithdrawAdmission {
        username: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum AccessCommandError {
    #[error("no account has the username {0}")]
    UnknownAccount(String),
    #[error(
        "the account {0} cannot be admitted: only user accounts with a verified email address \
         can be admitted, and this account is unverified or a bot"
    )]
    AccountNotEligible(String),
    #[error("the account {0} is not admitted")]
    NotAdmitted(String),
    #[error(
        "the instance stays public: no unrestricted administrator is admitted. Run \
         `rhemon_api admit-account <username>` for an administrator first, or \
         `rhemon_api grant-administrator <username>` for an admitted account"
    )]
    NoAdmittedAdministrator,
    #[error(
        "the admission of {0} stays: no other unrestricted administrator is admitted to the \
         private instance. Admit another administrator first, or make the instance public with \
         `rhemon_api configure-instance-access --access public`"
    )]
    LastAdmittedAdministrator(String),
    #[error("failed to read or change the instance settings: {0}")]
    Settings(#[source] SettingsError),
    #[error("failed to change admissions: {0}")]
    Admission(#[source] AdmissionError),
}

impl AccessCommandError {
    fn from_settings(error: SettingsError) -> Self {
        if error.leaves_no_administrator() {
            Self::NoAdmittedAdministrator
        } else {
            Self::Settings(error)
        }
    }

    fn from_admission(error: AdmissionError, username: &str) -> Self {
        let username = username.to_owned();
        match error {
            AdmissionError::UnknownAccount => Self::UnknownAccount(username),
            AdmissionError::AccountNotEligible => Self::AccountNotEligible(username),
            AdmissionError::NotAdmitted => Self::NotAdmitted(username),
            error if error.leaves_no_administrator() => Self::LastAdmittedAdministrator(username),
            error => Self::Admission(error),
        }
    }
}

impl AccessCommand {
    pub fn parse(arguments: &[String]) -> Option<Result<Self, UsageError>> {
        let (name, arguments) = arguments.split_first()?;
        let (usage, parsed) = match name.as_str() {
            SHOW => (
                "show-instance-access",
                read_options(arguments, []).map(|[]| Self::ShowInstanceAccess),
            ),
            CONFIGURE => (
                "configure-instance-access [--access private|public] \
                 [--registration closed|invitation-only|open]",
                Self::parse_configuration(arguments),
            ),
            ADMIT => (
                "admit-account <username>",
                read_username(arguments).map(|username| Self::AdmitAccount { username }),
            ),
            ADMIT_VERIFIED => (
                "admit-verified-accounts",
                read_options(arguments, []).map(|[]| Self::AdmitVerifiedAccounts),
            ),
            WITHDRAW => (
                "withdraw-admission <username>",
                read_username(arguments).map(|username| Self::WithdrawAdmission { username }),
            ),
            _ => return None,
        };
        Some(parsed.map_err(|problem| UsageError { problem, usage }))
    }

    fn parse_configuration(arguments: &[String]) -> Result<Self, UsageProblem> {
        let [access, registration] = read_options(arguments, ["--access", "--registration"])?;
        let access = parse_value(access, "--access", "private or public", |value| {
            find_value(&ACCESS_WORDS, value)
        })?;
        let registration = parse_value(
            registration,
            "--registration",
            "closed, invitation-only or open",
            |value| find_value(&REGISTRATION_WORDS, value),
        )?;
        if access.is_none() && registration.is_none() {
            return Err(UsageProblem::MissingOption);
        }
        Ok(Self::ConfigureInstanceAccess {
            access,
            registration,
        })
    }

    pub async fn run(self, db: &PgPool) -> Result<(), AccessCommandError> {
        match self {
            Self::ShowInstanceAccess => {
                let settings = read_settings_record(db, None)
                    .await
                    .map_err(AccessCommandError::from_settings)?;
                println!("{}", describe_settings(&settings));
            }
            Self::ConfigureInstanceAccess {
                access,
                registration,
            } => {
                let change = SettingsChange {
                    access,
                    registration,
                };
                let settings = change_settings(db, None, change)
                    .await
                    .map_err(AccessCommandError::from_settings)?;
                println!("{}", describe_settings(&settings));
            }
            Self::AdmitAccount { username } => {
                let is_new = admit_account_by_username(db, &username)
                    .await
                    .map_err(|error| AccessCommandError::from_admission(error, &username))?;
                if is_new {
                    println!("the account {username} is now admitted");
                } else {
                    println!("the account {username} was already admitted");
                }
            }
            Self::AdmitVerifiedAccounts => {
                let admitted = admit_verified_accounts(db)
                    .await
                    .map_err(AccessCommandError::Admission)?;
                println!("{}", describe_bulk_admission(admitted));
            }
            Self::WithdrawAdmission { username } => {
                withdraw_admission_by_username(db, &username)
                    .await
                    .map_err(|error| AccessCommandError::from_admission(error, &username))?;
                println!(
                    "the admission of {username} was withdrawn; it applies to the next request \
                     of every session of the account"
                );
            }
        }
        Ok(())
    }
}

fn find_value<T: Copy>(words: &[(T, &str)], input: &str) -> Option<T> {
    words
        .iter()
        .find(|(_, word)| *word == input)
        .map(|(value, _)| *value)
}

fn find_word<T: PartialEq>(words: &[(T, &'static str)], value: &T) -> &'static str {
    words
        .iter()
        .find(|(candidate, _)| candidate == value)
        .map_or("unknown", |(_, word)| word)
}

fn describe_settings(settings: &SettingsRecord) -> String {
    let changed_by = settings
        .updated_by
        .as_ref()
        .map(|actor| format!(" by {}", actor.username))
        .unwrap_or_default();
    format!(
        "access:       {}\nregistration: {}\nlast changed: {}{changed_by}",
        find_word(&ACCESS_WORDS, &settings.access),
        find_word(&REGISTRATION_WORDS, &settings.registration),
        settings.updated_at,
    )
}

fn describe_bulk_admission(admitted: u64) -> String {
    match admitted {
        0 => "every verified account was already admitted".to_owned(),
        1 => "admitted 1 verified account".to_owned(),
        count => format!("admitted {count} verified accounts"),
    }
}

fn read_username(arguments: &[String]) -> Result<String, UsageProblem> {
    read_only_argument(arguments, "username").map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use rhemon_api::instance::ActorReference;

    use super::*;

    fn parse(values: &[&str]) -> Option<Result<AccessCommand, UsageProblem>> {
        let arguments: Vec<String> = values.iter().map(|value| (*value).to_owned()).collect();
        AccessCommand::parse(&arguments).map(|parsed| parsed.map_err(|error| error.problem))
    }

    #[test]
    fn parses_access_commands() {
        for (arguments, expected) in [
            (
                vec!["show-instance-access"],
                AccessCommand::ShowInstanceAccess,
            ),
            (
                vec!["configure-instance-access", "--access", "private"],
                AccessCommand::ConfigureInstanceAccess {
                    access: Some(InstanceAccess::Private),
                    registration: None,
                },
            ),
            (
                vec![
                    "configure-instance-access",
                    "--registration",
                    "invitation-only",
                    "--access",
                    "public",
                ],
                AccessCommand::ConfigureInstanceAccess {
                    access: Some(InstanceAccess::Public),
                    registration: Some(RegistrationMode::InvitationOnly),
                },
            ),
            (
                vec!["admit-account", "jane"],
                AccessCommand::AdmitAccount {
                    username: "jane".to_owned(),
                },
            ),
            (
                vec!["admit-verified-accounts"],
                AccessCommand::AdmitVerifiedAccounts,
            ),
            (
                vec!["withdraw-admission", "jane"],
                AccessCommand::WithdrawAdmission {
                    username: "jane".to_owned(),
                },
            ),
        ] {
            assert_eq!(parse(&arguments), Some(Ok(expected)), "{arguments:?}");
        }
    }

    #[test]
    fn names_the_problem_of_invalid_access_commands() {
        for (arguments, expected) in [
            (
                vec!["show-instance-access", "now"],
                UsageProblem::UnexpectedArgument("now".to_owned()),
            ),
            (
                vec!["configure-instance-access"],
                UsageProblem::MissingOption,
            ),
            (
                vec!["configure-instance-access", "--access", "secret"],
                UsageProblem::InvalidValue {
                    option: "--access",
                    expected: "private or public",
                },
            ),
            (
                vec!["configure-instance-access", "--registration", "Open"],
                UsageProblem::InvalidValue {
                    option: "--registration",
                    expected: "closed, invitation-only or open",
                },
            ),
            (
                vec!["admit-account"],
                UsageProblem::MissingArgument("username"),
            ),
            (
                vec!["admit-verified-accounts", "jane"],
                UsageProblem::UnexpectedArgument("jane".to_owned()),
            ),
            (
                vec!["withdraw-admission", "jane", "john"],
                UsageProblem::UnexpectedArgument("john".to_owned()),
            ),
        ] {
            assert_eq!(parse(&arguments), Some(Err(expected)), "{arguments:?}");
        }
    }

    #[test]
    fn leaves_other_commands_alone() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&["migrate"]), None);
    }

    #[test]
    fn describes_settings_in_the_words_of_the_flags() {
        let mut settings = SettingsRecord {
            access: InstanceAccess::Private,
            registration: RegistrationMode::InvitationOnly,
            updated_at: "2026-12-21T10:00:00Z".to_owned(),
            updated_by: None,
        };

        assert_eq!(
            describe_settings(&settings),
            "access:       private\n\
             registration: invitation-only\n\
             last changed: 2026-12-21T10:00:00Z"
        );
        settings.updated_by = Some(ActorReference {
            id: uuid::Uuid::nil(),
            username: "mona".to_owned(),
        });
        assert!(describe_settings(&settings).ends_with("10:00:00Z by mona"));
        for (value, word) in ACCESS_WORDS {
            assert_eq!(find_value(&ACCESS_WORDS, word), Some(value));
        }
        for (value, word) in REGISTRATION_WORDS {
            assert_eq!(find_value(&REGISTRATION_WORDS, word), Some(value));
        }
    }

    #[test]
    fn explains_refusals_to_the_operator() {
        let refused = AccessCommandError::NoAdmittedAdministrator;
        assert!(refused.to_string().contains("admit-account <username>"));
        let refused =
            AccessCommandError::from_admission(AdmissionError::AccountNotEligible, "jane");
        assert!(refused.to_string().contains("unverified or a bot"));
        let refused = AccessCommandError::from_admission(AdmissionError::UnknownAccount, "jane");
        assert_eq!(refused.to_string(), "no account has the username jane");
        let refused = AccessCommandError::LastAdmittedAdministrator("jane".to_owned());
        assert!(refused.to_string().contains("--access public"));
        let refused = AccessCommandError::from_admission(AdmissionError::NotAdmitted, "jane");
        assert_eq!(refused.to_string(), "the account jane is not admitted");
        assert_eq!(describe_bulk_admission(2), "admitted 2 verified accounts");
    }
}
