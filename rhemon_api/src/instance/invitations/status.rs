// SPDX-License-Identifier: AGPL-3.0-only

macro_rules! redeemed_by_expired_registration {
    () => {
        concat!(
            "(EXISTS (
                 SELECT 1
                 FROM users
                 JOIN instance_admissions
                   ON instance_admissions.identity_id = users.id
                  AND instance_admissions.invitation_id = instance_invitations.id
                 WHERE users.id = instance_invitations.redeemed_by
                   AND ",
            $crate::accounts::registration_is_expired!(),
            "))"
        )
    };
}

macro_rules! invitation_status {
    () => {
        concat!(
            "(CASE
                 WHEN instance_invitations.revoked_at IS NOT NULL THEN 'revoked'
                 WHEN instance_invitations.redeemed_at IS NOT NULL AND NOT ",
            $crate::instance::invitations::status::redeemed_by_expired_registration!(),
            " THEN CASE
                     WHEN EXISTS (
                         SELECT 1 FROM users
                         WHERE users.id = instance_invitations.redeemed_by
                           AND users.verification_deadline IS NOT NULL
                     ) THEN 'pending_verification'
                     ELSE 'redeemed'
                 END
                 WHEN instance_invitations.expires_at <= now() THEN 'expired'
                 ELSE 'active'
             END)"
        )
    };
}

pub(super) use invitation_status;
pub(super) use redeemed_by_expired_registration;
