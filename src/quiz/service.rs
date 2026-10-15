//! Quiz catalogue management and the attempt lifecycle.
//!
//! Attempt lifecycle:
//!
//! ```text
//! startQuiz ──> answerQuestion (x N, each final) ──> submitQuiz
//!   claim daily slot        validate + record            score, XP, mastery,
//!   (or resume)             immediate feedback           streak, snapshot
//! ```
//!
//! Every state change runs in one database transaction, and the attempt row is
//! locked (`FOR UPDATE`) while it is being changed, so double submits, parallel
//! tabs and retries can never double-award XP.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{model::*, repository};
use crate::{
    curriculum::repository as curriculum_repo,
    error::{AppError, AppResult},
    gamification::{repository as xp_repo, xp},
    learning::{mastery, repository as learning_repo, streak},
    question::{model::OptionRecord, repository as question_repo},
    user::repository as user_repo,
    validation,
};

/// Network latency allowance when enforcing a quiz time limit.
const EXPIRY_GRACE_SECONDS: i64 = 5;
const MAX_QUESTIONS_PER_QUIZ: usize = 100;

#[derive(Clone)]
pub struct QuizService {
    pool: PgPool,
    free_quizzes_per_day: i32,
    unlock: UnlockPolicy,
}

impl QuizService {
    pub fn new(pool: PgPool, free_quizzes_per_day: i32, unlock: UnlockPolicy) -> Self {
        Self { pool, free_quizzes_per_day, unlock }
    }

    // =============================================================================
    // Catalogue
    // =============================================================================

    /// Quizzes the learner may see now: published, and unlocked by their progress.
    pub async fn list_published(
        &self,
        user_id: Uuid,
        filter: QuizFilter,
        limit: i64,
        offset: i64,
    ) -> AppResult<Vec<QuizRecord>> {
        repository::list_unlocked_quizzes(&self.pool, user_id, self.unlock, &filter, limit, offset).await
    }

    /// Per-subject unlock state for the learner's grade, for "N more quizzes unlock when you finish one" hints.
    pub async fn unlock_summary(&self, user_id: Uuid) -> AppResult<(UnlockPolicy, Vec<SubjectUnlockRecord>)> {
        let Some(profile) = user_repo::learning_profile(&self.pool, user_id).await? else {
            return Ok((self.unlock, Vec::new()));
        };
        let rows =
            repository::unlock_summary(&self.pool, user_id, self.unlock, profile.grade_id, &profile.subject_ids).await?;
        Ok((self.unlock, rows))
    }

    pub async fn list_admin(&self, filter: QuizFilter, limit: i64, offset: i64) -> AppResult<Vec<QuizRecord>> {
        repository::list_quizzes(&self.pool, &filter, limit, offset).await
    }

    pub async fn count_admin(&self, filter: QuizFilter) -> AppResult<i64> {
        repository::count_quizzes(&self.pool, &filter).await
    }

    pub async fn get_published(&self, id: Uuid) -> AppResult<QuizRecord> {
        repository::get_quiz(&self.pool, id)
            .await?
            .filter(|q| q.is_published && q.archived_at.is_none())
            .ok_or(AppError::NotFound("quiz"))
    }

    /// A published quiz, but only if this learner has unlocked it. Locked quizzes look
    /// exactly like missing ones so the catalogue cannot be probed.
    pub async fn get_unlocked(&self, user_id: Uuid, id: Uuid) -> AppResult<QuizRecord> {
        let quiz = self.get_published(id).await?;
        if !repository::is_quiz_unlocked(&self.pool, user_id, self.unlock, id).await? {
            return Err(AppError::NotFound("quiz"));
        }
        Ok(quiz)
    }

    pub async fn get_any(&self, id: Uuid) -> AppResult<QuizRecord> {
        repository::get_quiz(&self.pool, id).await?.ok_or(AppError::NotFound("quiz"))
    }

    /// Questions of a quiz with their options. The records carry `is_correct`;
    /// callers serving learners MUST map them to types that omit it.
    pub async fn questions_with_options(&self, quiz_id: Uuid) -> AppResult<Vec<QuestionWithOptions>> {
        let questions = repository::list_quiz_questions(&self.pool, quiz_id).await?;
        let ids: Vec<Uuid> = questions.iter().map(|q| q.question_id).collect();
        let mut options = group_options(question_repo::options_for_questions(&self.pool, &ids).await?);
        Ok(questions
            .into_iter()
            .map(|q| {
                let opts = options.remove(&q.question_id).unwrap_or_default();
                QuestionWithOptions { question: q, options: opts }
            })
            .collect())
    }

    pub async fn create(&self, admin_id: Uuid, cmd: CreateQuizCmd) -> AppResult<QuizRecord> {
        let title = validation::required_text("title", &cmd.title, 255)?;
        let description = validation::optional_text("description", cmd.description.as_deref(), 5000)?;
        let pass = validation::int_in_range("passPercentage", cmd.pass_percentage.unwrap_or(50), 0, 100)?;
        let time_limit =
            cmd.time_limit_seconds.map(|s| validation::int_in_range("timeLimitSeconds", s, 10, 86_400)).transpose()?;

        if cmd.question_ids.is_empty() || cmd.question_ids.len() > MAX_QUESTIONS_PER_QUIZ {
            return Err(AppError::validation(format!("a quiz needs between 1 and {MAX_QUESTIONS_PER_QUIZ} questions")));
        }
        let unique: HashSet<_> = cmd.question_ids.iter().collect();
        if unique.len() != cmd.question_ids.len() {
            return Err(AppError::validation("questionIds contains duplicates"));
        }
        if !curriculum_repo::is_subject_in_grade(&self.pool, cmd.grade_id, cmd.subject_id).await? {
            return Err(AppError::validation("this subject is not offered in this grade"));
        }

        let mut tx = self.pool.begin().await?;
        let quiz_id = repository::insert_quiz(
            &mut *tx,
            &title,
            description.as_deref(),
            cmd.grade_id,
            cmd.subject_id,
            cmd.topic_id,
            cmd.difficulty.as_str(),
            cmd.is_free,
            time_limit,
            pass,
            admin_id,
        )
        .await
        .map_err(|e| match e {
            AppError::Validation(_) => AppError::validation("the topic does not belong to this grade and subject"),
            other => other,
        })?;

        let inserted = repository::insert_quiz_questions(&mut *tx, quiz_id, &cmd.question_ids).await?;
        if inserted as usize != cmd.question_ids.len() {
            return Err(AppError::validation("one or more questions do not exist"));
        }
        if cmd.publish {
            ensure_publishable(&mut tx, quiz_id).await?;
            repository::set_quiz_published(&mut *tx, quiz_id).await?;
        }
        tx.commit().await?;
        self.get_any(quiz_id).await
    }

    pub async fn publish(&self, quiz_id: Uuid) -> AppResult<QuizRecord> {
        let mut tx = self.pool.begin().await?;
        if repository::get_quiz(&mut *tx, quiz_id).await?.is_none() {
            return Err(AppError::NotFound("quiz"));
        }
        ensure_publishable(&mut tx, quiz_id).await?;
        repository::set_quiz_published(&mut *tx, quiz_id).await?;
        tx.commit().await?;
        self.get_any(quiz_id).await
    }

    // =============================================================================
    // Attempts
    // =============================================================================

    /// Start a quiz, or resume the learner's in-progress attempt for it.
    /// Resuming does not consume a daily free-quiz slot.
    pub async fn start(&self, user_id: Uuid, quiz_id: Uuid) -> AppResult<AttemptRecord> {
        let quiz = self.get_unlocked(user_id, quiz_id).await?;
        let user = user_repo::find_by_id(&self.pool, user_id).await?.ok_or(AppError::NotFound("user"))?;
        let profile = user_repo::learning_profile(&self.pool, user_id)
            .await?
            .ok_or_else(|| AppError::Forbidden("complete learner onboarding before starting a quiz".into()))?;
        if quiz.grade_id != profile.grade_id || !profile.subject_ids.contains(&quiz.subject_id) {
            return Err(AppError::Forbidden("this quiz is outside the learner's curriculum".into()));
        }
        if !quiz.is_free && user.account_tier == "free" {
            return Err(AppError::Forbidden("this quiz requires a subscription".into()));
        }
        if quiz.question_count == 0 {
            return Err(AppError::validation("this quiz has no questions"));
        }

        // Phase 1: an in-progress attempt whose time ran out is closed (and scored) first.
        if quiz.time_limit_seconds.is_some() {
            self.close_expired_attempt(user_id, &quiz).await?;
        }

        // Phase 2: resume, or claim a slot and create.
        let mut tx = self.pool.begin().await?;
        if let Some(existing) = repository::find_in_progress(&mut *tx, user_id, quiz_id).await? {
            tx.commit().await?;
            return Ok(existing);
        }

        if user.account_tier == "free" {
            let today = Utc::now().date_naive();
            let claimed = self.free_quizzes_per_day > 0
                && repository::claim_quiz_slot(&mut *tx, user_id, today, self.free_quizzes_per_day).await?;
            if !claimed {
                return Err(AppError::LimitReached(format!(
                    "daily free quiz limit ({}) reached; come back tomorrow",
                    self.free_quizzes_per_day
                )));
            }
        }

        match repository::insert_attempt(&mut *tx, quiz_id, user_id, quiz.question_count as i32).await? {
            Some(attempt) => {
                tx.commit().await?;
                Ok(attempt)
            }
            None => {
                // Lost a race with a parallel start of the same quiz: undo our slot claim
                // and return the attempt that won.
                tx.rollback().await?;
                repository::find_in_progress(&self.pool, user_id, quiz_id)
                    .await?
                    .ok_or_else(|| AppError::Conflict("could not start quiz, please retry".into()))
            }
        }
    }

    /// Record an answer. Answers are final (one per question per attempt), which is
    /// what makes it safe to reveal the correct option immediately.
    pub async fn answer(&self, user_id: Uuid, cmd: AnswerCmd) -> AppResult<AnswerOutcome> {
        let time_spent =
            cmd.time_spent_seconds.map(|s| validation::int_in_range("timeSpentSeconds", s, 0, 3600)).transpose()?;

        let now = Utc::now();
        let mut tx = self.pool.begin().await?;

        let attempt = owned_attempt_for_update(&mut tx, user_id, cmd.attempt_id).await?;
        if attempt.is_submitted() {
            return Err(AppError::Conflict("this quiz has already been submitted".into()));
        }
        let quiz = repository::get_quiz(&mut *tx, attempt.quiz_id).await?.ok_or(AppError::NotFound("quiz"))?;
        if is_expired(attempt.started_at, quiz.time_limit_seconds, now) {
            return Err(AppError::Conflict("time limit exceeded; please submit the quiz".into()));
        }

        let question = repository::get_quiz_question(&mut *tx, attempt.quiz_id, cmd.question_id)
            .await?
            .ok_or_else(|| AppError::validation("this question is not part of the quiz"))?;
        let is_correct = repository::option_belongs_to_question(&mut *tx, cmd.option_id, cmd.question_id)
            .await?
            .ok_or_else(|| AppError::validation("this option does not belong to the question"))?;
        let correct_option_id = repository::correct_option_id(&mut *tx, cmd.question_id)
            .await?
            .ok_or_else(|| AppError::Internal(format!("question {} has no correct option", cmd.question_id)))?;

        let points = if is_correct { question.points } else { 0 };
        repository::insert_answer(
            &mut *tx,
            attempt.id,
            cmd.question_id,
            Some(cmd.option_id),
            is_correct,
            points,
            time_spent,
        )
        .await?
        .ok_or_else(|| AppError::Conflict("this question has already been answered".into()))?;

        let answered = repository::increment_answered(&mut *tx, attempt.id).await?;
        repository::add_questions_answered(&mut *tx, user_id, now.date_naive()).await?;
        tx.commit().await?;

        Ok(AnswerOutcome {
            question_id: cmd.question_id,
            selected_option_id: Some(cmd.option_id),
            is_correct,
            correct_option_id,
            explanation: question.explanation,
            points_awarded: points,
            answered_questions: answered,
            total_questions: attempt.total_questions,
        })
    }

    /// Skip one question. A skip is final and is recorded as an incorrect,
    /// zero-point response so progress and scoring remain deterministic.
    pub async fn skip(&self, user_id: Uuid, attempt_id: Uuid, question_id: Uuid) -> AppResult<AnswerOutcome> {
        let now = Utc::now();
        let mut tx = self.pool.begin().await?;
        let attempt = owned_attempt_for_update(&mut tx, user_id, attempt_id).await?;
        if attempt.is_submitted() {
            return Err(AppError::Conflict("this quiz has already been submitted".into()));
        }
        let quiz = repository::get_quiz(&mut *tx, attempt.quiz_id).await?.ok_or(AppError::NotFound("quiz"))?;
        if is_expired(attempt.started_at, quiz.time_limit_seconds, now) {
            return Err(AppError::Conflict("time limit exceeded; please submit the quiz".into()));
        }
        let question = repository::get_quiz_question(&mut *tx, attempt.quiz_id, question_id)
            .await?
            .ok_or_else(|| AppError::validation("this question is not part of the quiz"))?;
        let correct_option_id = repository::correct_option_id(&mut *tx, question_id)
            .await?
            .ok_or_else(|| AppError::Internal(format!("question {question_id} has no correct option")))?;
        repository::insert_answer(&mut *tx, attempt.id, question_id, None, false, 0, None)
            .await?
            .ok_or_else(|| AppError::Conflict("this question has already been answered".into()))?;
        let answered = repository::increment_answered(&mut *tx, attempt.id).await?;
        repository::add_questions_answered(&mut *tx, user_id, now.date_naive()).await?;
        tx.commit().await?;
        Ok(AnswerOutcome {
            question_id,
            selected_option_id: None,
            is_correct: false,
            correct_option_id,
            explanation: question.explanation,
            points_awarded: 0,
            answered_questions: answered,
            total_questions: attempt.total_questions,
        })
    }

    /// Score the attempt and apply XP, mastery and streak. Idempotent: submitting an
    /// already-submitted attempt returns the stored result without awarding anything.
    pub async fn submit(&self, user_id: Uuid, attempt_id: Uuid) -> AppResult<QuizOutcome> {
        let mut tx = self.pool.begin().await?;
        let attempt = owned_attempt_for_update(&mut tx, user_id, attempt_id).await?;
        let quiz = repository::get_quiz(&mut *tx, attempt.quiz_id).await?.ok_or(AppError::NotFound("quiz"))?;

        let attempt = if attempt.is_submitted() { attempt } else { finalize(&mut tx, &attempt).await? };
        tx.commit().await?;
        self.build_outcome(attempt, quiz).await
    }

    /// The stored result of a submitted attempt.
    pub async fn result(&self, user_id: Uuid, attempt_id: Uuid) -> AppResult<QuizOutcome> {
        let attempt = self.get_attempt(user_id, attempt_id).await?;
        if !attempt.is_submitted() {
            return Err(AppError::Conflict("this quiz has not been submitted yet".into()));
        }
        let quiz = self.get_any(attempt.quiz_id).await?;
        self.build_outcome(attempt, quiz).await
    }

    /// Fetch an attempt; attempts of other users are reported as not found.
    pub async fn get_attempt(&self, user_id: Uuid, attempt_id: Uuid) -> AppResult<AttemptRecord> {
        repository::get_attempt(&self.pool, attempt_id)
            .await?
            .filter(|a| a.user_id == user_id)
            .ok_or(AppError::NotFound("attempt"))
    }

    pub async fn progress(&self, user_id: Uuid) -> AppResult<Vec<QuizProgressRecord>> {
        repository::latest_progress_by_quiz(&self.pool, user_id).await
    }

    /// Answers already given in an attempt (used to resume a quiz in the UI).
    pub async fn answers_for_attempt(&self, attempt: &AttemptRecord) -> AppResult<Vec<AnswerOutcome>> {
        let answers = repository::list_answers(&self.pool, attempt.id).await?;
        if answers.is_empty() {
            return Ok(vec![]);
        }
        let questions: HashMap<Uuid, QuizQuestionRecord> = repository::list_quiz_questions(&self.pool, attempt.quiz_id)
            .await?
            .into_iter()
            .map(|q| (q.question_id, q))
            .collect();
        let ids: Vec<Uuid> = answers.iter().map(|a| a.question_id).collect();
        let correct: HashMap<Uuid, Uuid> = question_repo::options_for_questions(&self.pool, &ids)
            .await?
            .into_iter()
            .filter(|o| o.is_correct)
            .map(|o| (o.question_id, o.id))
            .collect();

        Ok(answers
            .into_iter()
            .filter_map(|a| {
                let q = questions.get(&a.question_id)?;
                Some(AnswerOutcome {
                    question_id: a.question_id,
                    selected_option_id: a.selected_option_id,
                    is_correct: a.is_correct.unwrap_or(false),
                    correct_option_id: *correct.get(&a.question_id)?,
                    explanation: q.explanation.clone(),
                    points_awarded: a.points_awarded,
                    answered_questions: attempt.answered_questions,
                    total_questions: attempt.total_questions,
                })
            })
            .collect())
    }

    // =============================================================================
    // Internals
    // =============================================================================

    async fn close_expired_attempt(&self, user_id: Uuid, quiz: &QuizRecord) -> AppResult<()> {
        let mut tx = self.pool.begin().await?;
        if let Some(attempt) = repository::find_in_progress(&mut *tx, user_id, quiz.id).await? {
            if is_expired(attempt.started_at, quiz.time_limit_seconds, Utc::now()) {
                finalize(&mut tx, &attempt).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    async fn build_outcome(&self, attempt: AttemptRecord, quiz: QuizRecord) -> AppResult<QuizOutcome> {
        let summary = attempt
            .result_summary
            .as_ref()
            .map(|j| j.0.clone())
            .ok_or_else(|| AppError::Internal(format!("submitted attempt {} has no result summary", attempt.id)))?;

        let questions = repository::list_quiz_questions(&self.pool, attempt.quiz_id).await?;
        let answers: HashMap<Uuid, AnswerRecord> =
            repository::list_answers(&self.pool, attempt.id).await?.into_iter().map(|a| (a.question_id, a)).collect();
        let ids: Vec<Uuid> = questions.iter().map(|q| q.question_id).collect();
        let mut options = group_options(question_repo::options_for_questions(&self.pool, &ids).await?);

        let review = questions
            .into_iter()
            .map(|q| {
                let answer = answers.get(&q.question_id);
                ReviewItem {
                    options: options.remove(&q.question_id).unwrap_or_default(),
                    selected_option_id: answer.and_then(|a| a.selected_option_id),
                    is_correct: answer.and_then(|a| a.is_correct).unwrap_or(false),
                    points_awarded: answer.map(|a| a.points_awarded).unwrap_or(0),
                    question: q,
                }
            })
            .collect();

        let passed = attempt.percentage >= f64::from(quiz.pass_percentage);
        Ok(QuizOutcome { attempt, quiz, passed, summary, review })
    }
}

// ================================================================================
// Free functions (transaction-scoped helpers and pure logic)
// ================================================================================

/// Time-limit check. A missing limit never expires; a small grace covers latency.
pub fn is_expired(started_at: DateTime<Utc>, time_limit_seconds: Option<i32>, now: DateTime<Utc>) -> bool {
    match time_limit_seconds {
        Some(limit) => now > started_at + Duration::seconds(i64::from(limit) + EXPIRY_GRACE_SECONDS),
        None => false,
    }
}

fn group_options(options: Vec<OptionRecord>) -> HashMap<Uuid, Vec<OptionRecord>> {
    let mut map: HashMap<Uuid, Vec<OptionRecord>> = HashMap::new();
    for o in options {
        map.entry(o.question_id).or_default().push(o);
    }
    map
}

async fn ensure_publishable(conn: &mut PgConnection, quiz_id: Uuid) -> AppResult<()> {
    let (total, unpublished) = repository::question_publish_state(&mut *conn, quiz_id).await?;
    if total == 0 {
        return Err(AppError::validation("a quiz needs at least one question before it can be published"));
    }
    if unpublished > 0 {
        return Err(AppError::validation(format!("{unpublished} question(s) in this quiz are not published yet")));
    }
    Ok(())
}

async fn owned_attempt_for_update(
    conn: &mut PgConnection,
    user_id: Uuid,
    attempt_id: Uuid,
) -> AppResult<AttemptRecord> {
    repository::get_attempt_for_update(&mut *conn, attempt_id)
        .await?
        .filter(|a| a.user_id == user_id)
        .ok_or(AppError::NotFound("attempt"))
}

/// Score an attempt and apply every side effect. Must run inside the caller's
/// transaction with the attempt row already locked.
async fn finalize(conn: &mut PgConnection, attempt: &AttemptRecord) -> AppResult<AttemptRecord> {
    let user_id = attempt.user_id;

    let questions = repository::list_quiz_questions(&mut *conn, attempt.quiz_id).await?;
    let answers = repository::list_answers(&mut *conn, attempt.id).await?;
    let answer_correct: HashMap<Uuid, bool> =
        answers.iter().map(|a| (a.question_id, a.is_correct == Some(true))).collect();

    // ---- scoring ----------------------------------------------------------------
    let total_questions = questions.len() as i32;
    let total_points: i32 = questions.iter().map(|q| q.points).sum();
    let score: i32 = answers.iter().map(|a| a.points_awarded).sum();
    let correct = answers.iter().filter(|a| a.is_correct == Some(true)).count() as i32;
    let percentage =
        if total_points > 0 { mastery::round2(f64::from(score) / f64::from(total_points) * 100.0) } else { 0.0 };

    // ---- XP ledger + user totals ---------------------------------------------------
    let breakdown = xp::calculate(correct, total_questions);
    let mut awarded = 0;
    for (event, amount, label) in [
        (xp::EVENT_CORRECT_ANSWER, breakdown.correct_answers_xp, format!("{correct} correct answers")),
        (xp::EVENT_QUIZ_COMPLETED, breakdown.completion_bonus, "Quiz completed".to_string()),
        (xp::EVENT_PERFECT_QUIZ, breakdown.perfect_bonus, "Perfect quiz".to_string()),
    ] {
        if amount > 0 && xp_repo::record_xp(&mut *conn, user_id, event, attempt.id, amount, &label).await? {
            awarded += amount;
        }
    }
    let (xp_before, xp_after) = user_repo::apply_xp(&mut *conn, user_id, i64::from(awarded)).await?;

    // ---- mastery, per concept ------------------------------------------------------
    // BTreeMap => concepts are locked in a stable order, avoiding deadlocks between
    // concurrent submissions that touch the same concepts.
    let mut per_concept: BTreeMap<Uuid, (String, i32, i32)> = BTreeMap::new();
    for q in &questions {
        let entry = per_concept.entry(q.concept_id).or_insert_with(|| (q.concept_name.clone(), 0, 0));
        entry.1 += 1;
        if answer_correct.get(&q.question_id).copied().unwrap_or(false) {
            entry.2 += 1;
        }
    }
    let mut mastery_changes = Vec::with_capacity(per_concept.len());
    for (concept_id, (name, asked, right)) in per_concept {
        let latest = mastery::round2(f64::from(right) / f64::from(asked) * 100.0);
        let before = learning_repo::lock_mastery(&mut *conn, user_id, concept_id).await?;
        let after = mastery::update(before, latest);
        learning_repo::upsert_mastery(&mut *conn, user_id, concept_id, after, latest, asked, right).await?;
        mastery_changes.push(MasteryChange { concept_id, concept_name: name, before, after });
    }
    mastery_changes.sort_by(|a, b| a.concept_name.cmp(&b.concept_name));

    // ---- streak --------------------------------------------------------------------
    let today = Utc::now().date_naive();
    let previous = learning_repo::lock_streak(&mut *conn, user_id).await?;
    let updated = streak::record_activity(previous, today);
    if updated != previous {
        learning_repo::save_streak(&mut *conn, user_id, updated).await?;
    }

    // ---- snapshot ---------------------------------------------------------------------
    let summary = ResultSummary {
        xp: xp::XpBreakdown { total: awarded, ..breakdown },
        level_before: crate::gamification::level::level_for_xp(xp_before),
        level_after: crate::gamification::level::level_for_xp(xp_after),
        total_xp_after: xp_after,
        streak_current: updated.current,
        streak_longest: updated.longest,
        mastery_changes,
    };
    repository::finalize_attempt(&mut *conn, attempt.id, correct, score, percentage, awarded, &summary).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + secs, 0).unwrap()
    }

    #[test]
    fn no_limit_never_expires() {
        assert!(!is_expired(t(0), None, t(999_999)));
    }

    #[test]
    fn expiry_respects_limit_and_grace() {
        // 60s limit + 5s grace
        assert!(!is_expired(t(0), Some(60), t(60)));
        assert!(!is_expired(t(0), Some(60), t(65)));
        assert!(is_expired(t(0), Some(60), t(66)));
    }
}
