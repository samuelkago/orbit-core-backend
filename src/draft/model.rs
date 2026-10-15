use async_graphql::Enum;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::{types::Json, FromRow};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

// ---- status state machine ------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
pub enum DraftStatus {
    PendingReview,
    Approved,
    Rejected,
    NeedsEdit,
}

impl DraftStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PendingReview => "pending_review",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::NeedsEdit => "needs_edit",
        }
    }

    pub fn from_db(s: &str) -> AppResult<Self> {
        match s {
            "pending_review" => Ok(Self::PendingReview),
            "approved" => Ok(Self::Approved),
            "rejected" => Ok(Self::Rejected),
            "needs_edit" => Ok(Self::NeedsEdit),
            other => Err(AppError::Internal(format!("unknown draft status in database: {other}"))),
        }
    }

    /// `pending_review -> approved | rejected | needs_edit`, `needs_edit -> pending_review`
    /// (resubmit) or `rejected`. Approved and rejected drafts are final.
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::PendingReview, Self::Approved | Self::Rejected | Self::NeedsEdit)
                | (Self::NeedsEdit, Self::PendingReview | Self::Rejected)
        )
    }

    /// Questions may only be edited while the draft is still open.
    pub fn is_editable(self) -> bool {
        matches!(self, Self::PendingReview | Self::NeedsEdit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[graphql(name = "DraftReviewAction")]
pub enum ReviewAction {
    Approve,
    Reject,
    NeedsEdit,
    Resubmit,
}

impl ReviewAction {
    pub fn target(self) -> DraftStatus {
        match self {
            Self::Approve => DraftStatus::Approved,
            Self::Reject => DraftStatus::Rejected,
            Self::NeedsEdit => DraftStatus::NeedsEdit,
            Self::Resubmit => DraftStatus::PendingReview,
        }
    }
}

// ---- records ---------------------------------------------------------------------

#[derive(Debug, Clone, FromRow)]
pub struct DraftRecord {
    pub id: Uuid,
    pub batch_id: Option<Uuid>,
    pub grade_id: Uuid,
    pub grade_name: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub strand: String,
    pub sub_strand: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub difficulty: String,
    pub status: String,
    pub generator: Json<serde_json::Value>,
    pub reviewer_id: Option<Uuid>,
    pub reviewer_notes: Option<String>,
    pub reviewed_at: Option<DateTime<Utc>>,
    pub published_quiz_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub question_count: i64,
    pub flagged_count: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct DraftQuestionRecord {
    pub id: Uuid,
    pub draft_id: Uuid,
    pub position: i32,
    pub question_text: String,
    pub options: Json<Vec<String>>,
    pub correct_index: i32,
    pub explanation: Option<String>,
    pub hint: Option<String>,
    pub difficulty: String,
    pub bloom_level: Option<String>,
    pub learning_outcome_ref: Option<String>,
    pub concept_name: Option<String>,
    pub source_refs: Json<serde_json::Value>,
    pub checks: Json<serde_json::Value>,
    pub excluded: bool,
    pub review_rating: Option<String>,
    pub review_comment: Option<String>,
    pub feedback_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DraftEventRecord {
    pub from_status: Option<String>,
    pub to_status: String,
    pub actor_id: Option<Uuid>,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct DraftFilter {
    pub status: Option<DraftStatus>,
    pub grade_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
}

// ---- commands ----------------------------------------------------------------------

/// Payload posted by the forge service.
#[derive(Debug, Clone, Deserialize)]
pub struct IngestDraft {
    pub batch_id: Option<Uuid>,
    pub grade_code: String,
    pub subject_code: String,
    pub strand: String,
    pub sub_strand: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub difficulty: String,
    #[serde(default)]
    pub generator: serde_json::Value,
    pub questions: Vec<IngestQuestion>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IngestQuestion {
    pub question_text: String,
    pub options: Vec<String>,
    pub correct_index: i32,
    pub explanation: Option<String>,
    pub hint: Option<String>,
    pub difficulty: Option<String>,
    pub bloom_level: Option<String>,
    pub learning_outcome_ref: Option<String>,
    pub concept: Option<String>,
    #[serde(default)]
    pub source_refs: serde_json::Value,
    #[serde(default)]
    pub checks: serde_json::Value,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct IngestResult {
    pub draft_id: Uuid,
    pub created: bool,
}

#[derive(Debug, Clone, Default)]
pub struct QuestionPatch {
    pub question_text: Option<String>,
    pub options: Option<Vec<String>>,
    pub correct_index: Option<i32>,
    pub explanation: Option<String>,
    pub hint: Option<String>,
    pub excluded: Option<bool>,
    /// `up` or `down` — clears when omitted on a feedback-only save if explicitly set null via empty.
    pub review_rating: Option<String>,
    pub review_comment: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct FeedbackLesson {
    pub rating: Option<String>,
    pub comment: Option<String>,
    pub question_text: String,
    pub concept_name: Option<String>,
    pub grade_code: String,
    pub subject_code: String,
}

#[derive(Debug, Clone)]
pub struct ReviewCmd {
    pub action: ReviewAction,
    pub notes: Option<String>,
    pub is_free: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use DraftStatus::*;

    #[test]
    fn legal_transitions() {
        assert!(PendingReview.can_transition_to(Approved));
        assert!(PendingReview.can_transition_to(Rejected));
        assert!(PendingReview.can_transition_to(NeedsEdit));
        assert!(NeedsEdit.can_transition_to(PendingReview));
        assert!(NeedsEdit.can_transition_to(Rejected));
    }

    #[test]
    fn illegal_transitions() {
        assert!(!Approved.can_transition_to(PendingReview));
        assert!(!Approved.can_transition_to(Rejected));
        assert!(!Rejected.can_transition_to(Approved));
        assert!(!Rejected.can_transition_to(PendingReview));
        assert!(!NeedsEdit.can_transition_to(Approved), "must be resubmitted before approval");
        assert!(!PendingReview.can_transition_to(PendingReview));
    }

    #[test]
    fn status_round_trip() {
        for s in [PendingReview, Approved, Rejected, NeedsEdit] {
            assert_eq!(DraftStatus::from_db(s.as_str()).unwrap(), s);
        }
        assert!(DraftStatus::from_db("bogus").is_err());
    }
}
