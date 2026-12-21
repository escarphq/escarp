// SPDX-License-Identifier: AGPL-3.0-only

mod access;
mod invitations;
mod options;

use sqlx::PgPool;

use access::{AccessCommand, AccessCommandError};
use invitations::{InvitationCommand, InvitationCommandError};
use options::UsageError;

pub enum InstanceCommand {
    Access(AccessCommand),
    Invitation(InvitationCommand),
}

#[derive(Debug, thiserror::Error)]
pub enum InstanceCommandError {
    #[error(transparent)]
    Access(#[from] AccessCommandError),
    #[error(transparent)]
    Invitation(#[from] InvitationCommandError),
}

impl InstanceCommand {
    pub fn parse(arguments: &[String]) -> Option<Result<Self, UsageError>> {
        if let Some(parsed) = AccessCommand::parse(arguments) {
            return Some(parsed.map(Self::Access));
        }
        InvitationCommand::parse(arguments).map(|parsed| parsed.map(Self::Invitation))
    }

    pub async fn run(self, db: &PgPool, public_app_url: &str) -> Result<(), InstanceCommandError> {
        match self {
            Self::Access(command) => command.run(db).await?,
            Self::Invitation(command) => command.run(db, public_app_url).await?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(values: &[&str]) -> Option<Result<InstanceCommand, UsageError>> {
        let arguments: Vec<String> = values.iter().map(|value| (*value).to_owned()).collect();
        InstanceCommand::parse(&arguments)
    }

    #[test]
    fn dispatches_to_access_and_invitation_commands() {
        assert!(matches!(
            parse(&["admit-verified-accounts"]),
            Some(Ok(InstanceCommand::Access(_)))
        ));
        assert!(matches!(
            parse(&["list-invitations"]),
            Some(Ok(InstanceCommand::Invitation(_)))
        ));
        assert!(matches!(parse(&["admit-account"]), Some(Err(_))));
        assert!(parse(&["grant-administrator", "jane"]).is_none());
        assert!(parse(&[]).is_none());
    }
}
