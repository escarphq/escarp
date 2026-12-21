// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

macro_rules! string_enum {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum $name {
            $($variant),+
        }

        impl $name {
            pub(crate) fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }

            pub(crate) fn parse(value: &str) -> Option<Self> {
                match value {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

string_enum!(ReportCategory {
    Copyright => "copyright",
    Privacy => "privacy",
    PersonalityRights => "personality_rights",
    Other => "other",
});

string_enum!(CaseStatus {
    Received => "received",
    Acknowledged => "acknowledged",
    InReview => "in_review",
    Decided => "decided",
    Closed => "closed",
});

string_enum!(Urgency {
    Normal => "normal",
    Urgent => "urgent",
});

string_enum!(Decision {
    NoAction => "no_action",
    Edited => "edited",
    MediaRemoved => "media_removed",
    TextRedacted => "text_redacted",
    RejectedUnfounded => "rejected_unfounded",
    Other => "other",
});

string_enum!(EventKind {
    Received => "received",
    Acknowledged => "acknowledged",
    Assessment => "assessment",
    UrgencySet => "urgency_set",
    Assigned => "assigned",
    Decided => "decided",
    ReporterInformed => "reporter_informed",
    AuthorsInformed => "authors_informed",
    Note => "note",
    Closed => "closed",
    Reopened => "reopened",
    CaseFileDeleted => "case_file_deleted",
});

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AffectedIds {
    #[serde(default)]
    pub(crate) articles: Vec<Uuid>,
    #[serde(default)]
    pub(crate) revisions: Vec<Uuid>,
    #[serde(default)]
    pub(crate) media: Vec<Uuid>,
}

#[derive(Serialize)]
pub(crate) struct CaseFileView {
    pub(crate) target_url: String,
    pub(crate) description: String,
    pub(crate) contact_email: String,
}

#[derive(Serialize)]
pub(crate) struct CaseView {
    pub(crate) id: Uuid,
    pub(crate) case_reference: String,
    pub(crate) category: String,
    pub(crate) status: String,
    pub(crate) urgency: Option<String>,
    pub(crate) decision: Option<String>,
    pub(crate) affected: Value,
    pub(crate) assigned_to: Option<Uuid>,
    pub(crate) assigned_username: Option<String>,
    pub(crate) received_at: String,
    pub(crate) acknowledged_at: Option<String>,
    pub(crate) assessed_at: Option<String>,
    pub(crate) decided_at: Option<String>,
    pub(crate) closed_at: Option<String>,
    pub(crate) case_file_deleted_at: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct EventView {
    pub(crate) id: Uuid,
    pub(crate) kind: String,
    pub(crate) actor_id: Option<Uuid>,
    pub(crate) actor_username: Option<String>,
    pub(crate) status_after: String,
    pub(crate) urgency: Option<String>,
    pub(crate) decision: Option<String>,
    pub(crate) assigned_to: Option<Uuid>,
    pub(crate) has_note: bool,
    pub(crate) note: Option<String>,
    pub(crate) created_at: String,
}

#[derive(Serialize)]
pub(crate) struct CaseDetail {
    pub(crate) case: CaseView,
    pub(crate) case_file: Option<CaseFileView>,
    pub(crate) events: Vec<EventView>,
}

pub(crate) struct CasePage {
    pub(crate) cases: Vec<CaseView>,
    pub(crate) next_cursor: Option<Uuid>,
}
