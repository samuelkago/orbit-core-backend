use std::time::Duration;

use chrono::Utc;
use serde::Deserialize;
use sqlx::{types::Json, PgPool};
use uuid::Uuid;

use super::{rules, CoachFacts, CoachMastery, CoachQuestion, CoachingContent, CoachingRecord};
use crate::{
    error::{AppError, AppResult},
    quiz::{model::QuizOutcome, service::QuizService},
};

/// The AI service is allowed this long; after that the rule-based text simply stays.
const AI_TIMEOUT: Duration = Duration::from_secs(240);
/// A `pending` upgrade older than this is assumed lost (e.g. the API restarted).
const PENDING_STALE_SECS: i64 = 600;
const MAX_ITEMS: usize = 4;
const MAX_TEXT: usize = 400;

const COLS: &str = "attempt_id, source, ai_status, content, model, updated_at";

#[derive(Clone)]
pub struct CoachingService {
    pool: PgPool,
    quizzes: QuizService,
    http: reqwest::Client,
    forge_url: Option<String>,
    service_key: Option<String>,
}

#[derive(Deserialize)]
struct ForgeResponse {
    #[serde(flatten)]
    content: CoachingContent,
    model: Option<String>,
}

impl CoachingService {
    pub fn new(pool: PgPool, quizzes: QuizService, forge_url: Option<String>, service_key: Option<String>) -> Self {
        let http = reqwest::Client::builder().timeout(AI_TIMEOUT).build().expect("reqwest client");
        Self { pool, quizzes, http, forge_url, service_key }
    }

    /// Create (once) and return the coaching for a submitted attempt of this learner.
    /// Idempotent: repeated calls return the stored row and never start a second AI job.
    pub async fn request(&self, user_id: Uuid, attempt_id: Uuid) -> AppResult<CoachingRecord> {
        if let Some(existing) = self.get(user_id, attempt_id).await? {
            return Ok(existing);
        }
        let outcome = self.quizzes.result(user_id, attempt_id).await?;
        let facts = self.facts(user_id, &outcome).await?;
        let content = rules::coach(&facts);
        let ai = self.forge_url.is_some();

        let inserted = sqlx::query(
            "INSERT INTO attempt_coaching (attempt_id, user_id, source, ai_status, content)
             VALUES ($1, $2, 'rules', $3, $4) ON CONFLICT (attempt_id) DO NOTHING",
        )
        .bind(attempt_id)
        .bind(user_id)
        .bind(if ai { "pending" } else { "none" })
        .bind(Json(&content))
        .execute(&self.pool)
        .await?
        .rows_affected()
            == 1;

        if inserted && ai {
            let svc = self.clone();
            tokio::spawn(async move { svc.upgrade_with_ai(attempt_id, facts).await });
        }
        self.get(user_id, attempt_id).await?.ok_or_else(|| AppError::Internal("coaching row vanished".into()))
    }

    /// The stored coaching, if any. Attempts of other users read as missing.
    pub async fn get(&self, user_id: Uuid, attempt_id: Uuid) -> AppResult<Option<CoachingRecord>> {
        let row = sqlx::query_as::<_, CoachingRecord>(&format!(
            "SELECT {COLS} FROM attempt_coaching WHERE attempt_id = $1 AND user_id = $2"
        ))
        .bind(attempt_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) if r.ai_status == "pending" && (Utc::now() - r.updated_at).num_seconds() > PENDING_STALE_SECS => {
                sqlx::query("UPDATE attempt_coaching SET ai_status = 'failed' WHERE attempt_id = $1 AND ai_status = 'pending'")
                    .bind(attempt_id)
                    .execute(&self.pool)
                    .await?;
                Ok(Some(CoachingRecord { ai_status: "failed".into(), ..r }))
            }
            other => Ok(other),
        }
    }

    async fn facts(&self, user_id: Uuid, o: &QuizOutcome) -> AppResult<CoachFacts> {
        let previous_best: Option<f64> = sqlx::query_scalar(
            "SELECT MAX(percentage)::float8 FROM quiz_attempts
             WHERE user_id = $1 AND quiz_id = $2 AND status = 'submitted' AND id <> $3 AND started_at < $4",
        )
        .bind(user_id)
        .bind(o.quiz.id)
        .bind(o.attempt.id)
        .bind(o.attempt.started_at)
        .fetch_one(&self.pool)
        .await?;

        let questions = o
            .review
            .iter()
            .map(|r| {
                let text_of = |id: Uuid| r.options.iter().find(|op| op.id == id).map(|op| op.option_text.clone());
                CoachQuestion {
                    concept: r.question.concept_name.clone(),
                    question: r.question.question_text.clone(),
                    correct: r.is_correct,
                    skipped: r.selected_option_id.is_none(),
                    chosen: r.selected_option_id.and_then(text_of),
                    correct_answer: r.options.iter().find(|op| op.is_correct).map(|op| op.option_text.clone()).unwrap_or_default(),
                    explanation: r.question.explanation.clone(),
                }
            })
            .collect();
        let mastery = o
            .summary
            .mastery_changes
            .iter()
            .map(|m| CoachMastery { concept: m.concept_name.clone(), before: m.before, after: m.after })
            .collect();

        Ok(CoachFacts {
            quiz_title: o.quiz.title.clone(),
            percentage: o.attempt.percentage,
            pass_percentage: o.quiz.pass_percentage,
            passed: o.passed,
            previous_best,
            questions,
            mastery,
        })
    }

    /// Runs detached. Any failure leaves the rule-based coaching in place.
    async fn upgrade_with_ai(&self, attempt_id: Uuid, facts: CoachFacts) {
        match self.call_forge(&facts).await {
            Ok((content, model)) => {
                let saved = sqlx::query(
                    "UPDATE attempt_coaching SET source = 'ai', ai_status = 'ready', content = $2, model = $3, updated_at = NOW()
                     WHERE attempt_id = $1",
                )
                .bind(attempt_id)
                .bind(Json(&content))
                .bind(model)
                .execute(&self.pool)
                .await;
                if let Err(e) = saved {
                    tracing::warn!(%attempt_id, error = %e, "could not store AI coaching");
                }
            }
            Err(reason) => {
                tracing::warn!(%attempt_id, %reason, "AI coaching unavailable; keeping rule-based coaching");
                let _ = sqlx::query("UPDATE attempt_coaching SET ai_status = 'failed', updated_at = NOW() WHERE attempt_id = $1")
                    .bind(attempt_id)
                    .execute(&self.pool)
                    .await;
            }
        }
    }

    async fn call_forge(&self, facts: &CoachFacts) -> Result<(CoachingContent, Option<String>), String> {
        let base = self.forge_url.as_deref().ok_or("FORGE_COACH_URL is not set")?;
        let mut req = self.http.post(format!("{base}/coach")).json(facts);
        if let Some(key) = &self.service_key {
            req = req.header("x-service-key", key);
        }
        let resp = req.send().await.map_err(|e| format!("request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("forge answered {}", resp.status()));
        }
        let parsed: ForgeResponse = resp.json().await.map_err(|e| format!("bad response: {e}"))?;
        let content = sanitise(parsed.content).ok_or("empty coaching returned")?;
        Ok((content, parsed.model))
    }
}

/// Never trust model output: trim, cap lengths and counts, reject empty headlines.
fn sanitise(c: CoachingContent) -> Option<CoachingContent> {
    let clean = |s: String| -> String { s.trim().chars().take(MAX_TEXT).collect() };
    let list = |v: Vec<String>| -> Vec<String> {
        v.into_iter().map(clean).filter(|s| !s.is_empty()).take(MAX_ITEMS).collect()
    };
    let out = CoachingContent {
        headline: clean(c.headline),
        strengths: list(c.strengths),
        focus_areas: list(c.focus_areas),
        tips: list(c.tips),
        next_step: clean(c.next_step),
    };
    (!out.headline.is_empty() && !out.next_step.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitise_caps_and_rejects_empty() {
        let long = "x".repeat(1000);
        let c = sanitise(CoachingContent {
            headline: format!("  {long} "),
            strengths: vec!["a".into(), "".into(), "b".into(), "c".into(), "d".into(), "e".into()],
            focus_areas: vec![],
            tips: vec![],
            next_step: "Go".into(),
        })
        .unwrap();
        assert_eq!(c.headline.chars().count(), MAX_TEXT);
        assert_eq!(c.strengths, ["a", "b", "c", "d"]);

        assert!(sanitise(CoachingContent {
            headline: " ".into(),
            strengths: vec![],
            focus_areas: vec![],
            tips: vec![],
            next_step: "Go".into()
        })
        .is_none());
    }
}
