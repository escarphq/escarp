// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_api::instance::{
    CreatedInvitation, Invitation, InvitationError, InvitationExpiry, InvitationFilter,
    InvitationKind, InvitationStatus, NewInvitation, PageRequest, create_invitation,
    list_invitations, revoke_invitation,
};
use sqlx::PgPool;
use uuid::Uuid;

use super::options::{UsageError, UsageProblem, parse_value, read_only_argument, read_options};

const CREATE: &str = "create-invitation";
const LIST: &str = "list-invitations";
const REVOKE: &str = "revoke-invitation";
const NEVER: &str = "never";

pub enum InvitationCommand {
    Create(NewInvitation),
    List { status: Option<InvitationStatus> },
    Revoke { id: Uuid },
}

#[derive(Debug, thiserror::Error)]
pub enum InvitationCommandError {
    #[error("failed to create the invitation: {0}")]
    Create(#[source] InvitationError),
    #[error("failed to list the invitations: {0}")]
    List(#[source] InvitationError),
    #[error("failed to revoke the invitation: {0}")]
    Revoke(#[source] InvitationError),
}

impl InvitationCommand {
    pub fn parse(arguments: &[String]) -> Option<Result<Self, UsageError>> {
        let (name, arguments) = arguments.split_first()?;
        let (usage, parsed) = match name.as_str() {
            CREATE => (
                "create-invitation [--email <address>] [--expires-in-days <n>] [--note <text>]",
                Self::parse_creation(arguments),
            ),
            LIST => (
                "list-invitations \
                 [--status active|pending-verification|redeemed|expired|revoked]",
                Self::parse_listing(arguments),
            ),
            REVOKE => ("revoke-invitation <id>", Self::parse_revocation(arguments)),
            _ => return None,
        };
        Some(parsed.map_err(|problem| UsageError { problem, usage }))
    }

    fn parse_creation(arguments: &[String]) -> Result<Self, UsageProblem> {
        let [email, days, note] =
            read_options(arguments, ["--email", "--expires-in-days", "--note"])?;
        let days = parse_value(
            days,
            "--expires-in-days",
            "a number from 1 to 3650",
            |value| value.parse().ok(),
        )?;
        let expiry = days.map_or(InvitationExpiry::Never, InvitationExpiry::AfterDays);
        Ok(Self::Create(NewInvitation::parse(email, expiry, note)?))
    }

    fn parse_listing(arguments: &[String]) -> Result<Self, UsageProblem> {
        let [status] = read_options(arguments, ["--status"])?;
        let status = parse_value(
            status,
            "--status",
            "active, pending-verification, redeemed, expired or revoked",
            |value| InvitationStatus::parse(&value.replace('-', "_")),
        )?;
        Ok(Self::List { status })
    }

    fn parse_revocation(arguments: &[String]) -> Result<Self, UsageProblem> {
        let id = read_only_argument(arguments, "invitation id")?;
        let id = Uuid::try_parse(id).map_err(|_| UsageProblem::InvalidValue {
            option: "the invitation id",
            expected: "an id from list-invitations",
        })?;
        Ok(Self::Revoke { id })
    }

    pub async fn run(
        self,
        db: &PgPool,
        public_app_url: &str,
    ) -> Result<(), InvitationCommandError> {
        match self {
            Self::Create(invitation) => {
                let created = create_invitation(db, public_app_url, None, invitation)
                    .await
                    .map_err(InvitationCommandError::Create)?;
                println!("{}", describe_creation(&created));
            }
            Self::List { status } => print_invitations(db, status)
                .await
                .map_err(InvitationCommandError::List)?,
            Self::Revoke { id } => {
                let revoked = revoke_invitation(db, None, id)
                    .await
                    .map_err(InvitationCommandError::Revoke)?;
                println!("invitation {} was revoked", revoked.id);
            }
        }
        Ok(())
    }
}

async fn print_invitations(
    db: &PgPool,
    status: Option<InvitationStatus>,
) -> Result<(), InvitationError> {
    let filter = InvitationFilter { status, kind: None };
    let mut before = None;
    let mut is_empty = true;
    loop {
        let page = list_invitations(db, None, filter, PageRequest::largest(before)).await?;
        if is_empty && !page.invitations.is_empty() {
            println!("{}", list_header());
            is_empty = false;
        }
        for invitation in &page.invitations {
            println!("{}", describe_invitation(invitation));
        }
        before = page.next_cursor;
        if before.is_none() {
            break;
        }
    }
    if is_empty {
        println!("no invitations found");
    }
    Ok(())
}

fn describe_creation(created: &CreatedInvitation) -> String {
    let invitation = &created.invitation;
    let holder = match (invitation.kind, &invitation.email) {
        (InvitationKind::Personal, Some(email)) => {
            format!("only an account with the address {email} can use it")
        }
        _ => "anyone who has the code can use it once".to_owned(),
    };
    format!(
        "invitation {id} was created; {holder}\n\
         expires: {expires_at}\n\
         code:    {code}\n\
         link:    {link}\n\
         The code cannot be shown again. If it is lost, revoke the invitation and create a new \
         one.",
        id = invitation.id,
        expires_at = invitation.expires_at.as_deref().unwrap_or(NEVER),
        code = created.code,
        link = created.link,
    )
}

fn list_header() -> String {
    describe_columns("ID", "STATUS", "KIND", "CREATED", "EXPIRES", "DETAILS")
}

fn describe_invitation(invitation: &Invitation) -> String {
    let account = invitation
        .account
        .as_ref()
        .map(|account| account.username.as_str());
    let details: Vec<String> = [
        ("email", invitation.email.as_deref()),
        ("account", account),
        ("note", invitation.note.as_deref()),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some(format!("{label}: {}", value?.replace('\n', " "))))
    .collect();
    describe_columns(
        &invitation.id.to_string(),
        invitation.status.key(),
        invitation.kind.key(),
        &invitation.created_at,
        invitation.expires_at.as_deref().unwrap_or(NEVER),
        &details.join(", "),
    )
}

fn describe_columns(
    id: &str,
    status: &str,
    kind: &str,
    created_at: &str,
    expires_at: &str,
    details: &str,
) -> String {
    format!("{id:<36}  {status:<20}  {kind:<12}  {created_at:<20}  {expires_at:<20}  {details}")
        .trim_end()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use rhemon_api::instance::{ActorReference, InvitationInputError};

    use super::*;

    const ID: &str = "019b4c3e-0000-7000-8000-000000000001";
    const CODE: &str = "RHMN-0123A-BCDEF-GHJKM-NPQRS";

    fn parse(values: &[&str]) -> Option<Result<InvitationCommand, UsageError>> {
        let arguments: Vec<String> = values.iter().map(|value| (*value).to_owned()).collect();
        InvitationCommand::parse(&arguments)
    }

    fn invitation(email: Option<&str>) -> Invitation {
        Invitation {
            id: ID.parse().unwrap(),
            kind: if email.is_some() {
                InvitationKind::Personal
            } else {
                InvitationKind::Transferable
            },
            status: InvitationStatus::PendingVerification,
            email: email.map(str::to_owned),
            note: Some("First\nSecond".to_owned()),
            created_at: "2026-12-21T10:00:00Z".to_owned(),
            created_by: None,
            expires_at: None,
            redeemed_at: Some("2026-12-22T10:00:00Z".to_owned()),
            account: Some(ActorReference {
                id: ID.parse().unwrap(),
                username: "jane".to_owned(),
            }),
            revoked_at: None,
            revoked_by: None,
            personal_data_erased_at: None,
        }
    }

    #[test]
    fn parses_invitation_commands() {
        for arguments in [
            vec!["create-invitation"],
            vec!["create-invitation", "--expires-in-days", "14"],
            vec![
                "create-invitation",
                "--note",
                "For the club",
                "--email",
                "jane@example.com",
            ],
        ] {
            assert!(
                matches!(parse(&arguments), Some(Ok(InvitationCommand::Create(_)))),
                "{arguments:?}"
            );
        }
        assert!(matches!(
            parse(&["list-invitations"]),
            Some(Ok(InvitationCommand::List { status: None }))
        ));
        assert!(matches!(
            parse(&["list-invitations", "--status", "pending-verification"]),
            Some(Ok(InvitationCommand::List {
                status: Some(InvitationStatus::PendingVerification)
            }))
        ));
        assert!(matches!(
            parse(&["revoke-invitation", ID]),
            Some(Ok(InvitationCommand::Revoke { id })) if id.to_string() == ID
        ));
        assert!(parse(&[]).is_none());
        assert!(parse(&["migrate"]).is_none());
    }

    #[test]
    fn names_the_problem_of_invalid_invitation_commands() {
        let days = UsageProblem::InvalidValue {
            option: "--expires-in-days",
            expected: "a number from 1 to 3650",
        };
        for (arguments, expected) in [
            (
                vec!["create-invitation", "jane@example.com"],
                UsageProblem::UnexpectedArgument("jane@example.com".to_owned()),
            ),
            (
                vec!["create-invitation", "--email"],
                UsageProblem::MissingValue("--email"),
            ),
            (
                vec!["create-invitation", "--note", "--email", "a@example.com"],
                UsageProblem::MissingValue("--note"),
            ),
            (
                vec!["create-invitation", "--note", "a", "--note", "b"],
                UsageProblem::RepeatedOption("--note"),
            ),
            (vec!["create-invitation", "--expires-in-days", "soon"], days),
            (
                vec!["create-invitation", "--expires-in-days", "0"],
                UsageProblem::Invitation(InvitationInputError::ValidityDays),
            ),
            (
                vec!["create-invitation", "--note", " "],
                UsageProblem::Invitation(InvitationInputError::Note),
            ),
            (
                vec!["list-invitations", "--status", "used"],
                UsageProblem::InvalidValue {
                    option: "--status",
                    expected: "active, pending-verification, redeemed, expired or revoked",
                },
            ),
            (
                vec!["revoke-invitation"],
                UsageProblem::MissingArgument("invitation id"),
            ),
            (
                vec!["revoke-invitation", ID, ID],
                UsageProblem::UnexpectedArgument(ID.to_owned()),
            ),
            (
                vec!["revoke-invitation", "first"],
                UsageProblem::InvalidValue {
                    option: "the invitation id",
                    expected: "an id from list-invitations",
                },
            ),
        ] {
            let error = parse(&arguments).unwrap().err().unwrap();
            assert_eq!(error.problem, expected, "{arguments:?}");
        }
    }

    #[test]
    fn usage_errors_show_the_usage_of_the_command() {
        let error = parse(&["create-invitation", "--email", "jane"])
            .unwrap()
            .err()
            .unwrap();

        assert_eq!(
            error.to_string(),
            "email address is invalid\n\
             usage: rhemon_api create-invitation [--email <address>] [--expires-in-days <n>] \
             [--note <text>]"
        );
    }

    #[test]
    fn a_created_invitation_shows_the_code_and_warns_that_it_is_lost() {
        let created = CreatedInvitation {
            invitation: invitation(Some("jane@example.com")),
            code: CODE.to_owned(),
            link: format!("https://rhemon.example/invite#code={CODE}"),
        };

        let output = describe_creation(&created);

        assert!(output.contains("only an account with the address jane@example.com can use it"));
        assert!(output.contains(&format!("code:    {CODE}\n")));
        assert!(output.contains(&format!(
            "link:    https://rhemon.example/invite#code={CODE}\n"
        )));
        assert!(output.contains("The code cannot be shown again."));
    }

    #[test]
    fn lists_an_invitation_on_one_line() {
        let line = describe_invitation(&invitation(None));

        assert!(line.starts_with(ID));
        assert!(line.contains("pending_verification  transferable"));
        assert!(line.contains(NEVER));
        assert!(line.ends_with("account: jane, note: First Second"));
        assert_eq!(line.lines().count(), 1);
    }
}
