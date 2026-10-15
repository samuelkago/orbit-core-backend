//! Read-model for the learner home screen. Aggregates data from several domains;
//! owns no tables of its own.

use chrono::{Datelike, Duration, NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    gamification::level::{self, LevelProgress},
    learning::{
        model::{MasteryDetail, SubjectMastery},
        repository as learning_repo,
        streak::{self, StreakState},
    },
    quiz::{
        model::{AttemptRecord, QuizRecord},
        repository as quiz_repo,
    },
    user::{model::UserRecord, repository as user_repo},
};

#[derive(Debug, Clone)]
pub struct TodayStats {
    pub questions_answered: i64,
    pub correct_answers: i64,
    pub accuracy_percent: f64,
    pub quizzes_started: i32,
    pub quizzes_remaining: i32,
}

#[derive(Debug, Clone)]
pub struct StreakView {
    pub current: i32,
    pub longest: i32,
    pub active_today: bool,
    pub last_activity_date: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct WeeklyGoal {
    pub completed: i32,
    pub target: i32,
}

#[derive(Debug, Clone)]
pub struct ContinueLearning {
    pub quiz: QuizRecord,
    /// Present when the learner has an unfinished attempt to resume.
    pub attempt: Option<AttemptRecord>,
}

#[derive(Debug, Clone)]
pub struct Dashboard {
    pub user: UserRecord,
    pub roles: Vec<String>,
    pub level: LevelProgress,
    pub streak: StreakView,
    pub weekly_goal: WeeklyGoal,
    pub today: TodayStats,
    pub subjects: Vec<SubjectMastery>,
    pub continue_learning: Option<ContinueLearning>,
}

pub fn streak_view(state: StreakState, today: NaiveDate) -> StreakView {
    StreakView {
        current: streak::effective_current(state, today),
        longest: state.longest,
        active_today: state.last_activity == Some(today),
        last_activity_date: state.last_activity,
    }
}

#[derive(Clone)]
pub struct DashboardService {
    pool: PgPool,
    free_quizzes_per_day: i32,
    unlock: crate::quiz::model::UnlockPolicy,
}

impl DashboardService {
    pub fn new(pool: PgPool, free_quizzes_per_day: i32, unlock: crate::quiz::model::UnlockPolicy) -> Self {
        Self { pool, free_quizzes_per_day, unlock }
    }

    pub async fn dashboard(&self, user_id: Uuid) -> AppResult<Dashboard> {
        let user = user_repo::find_by_id(&self.pool, user_id).await?.ok_or(AppError::NotFound("user"))?;
        let roles = user_repo::roles_for_user(&self.pool, user_id).await?;

        let now = Utc::now();
        let today = now.date_naive();
        let day_start = today.and_hms_opt(0, 0, 0).expect("midnight is valid").and_utc();
        let day_end = day_start + Duration::days(1);
        let week_start = day_start - Duration::days(today.weekday().num_days_from_monday() as i64);
        let week_end = week_start + Duration::days(7);

        let streak_state = learning_repo::get_streak(&self.pool, user_id).await?;
        let (answered, correct) = quiz_repo::answer_counts_between(&self.pool, user_id, day_start, day_end).await?;
        let started = quiz_repo::quizzes_started_on(&self.pool, user_id, today).await?;
        let completed_this_week =
            quiz_repo::completed_quizzes_between(&self.pool, user_id, week_start, week_end).await?;
        let subjects = learning_repo::subject_mastery(&self.pool, user_id).await?;
        let continue_learning = self.continue_learning(user_id).await?;

        Ok(Dashboard {
            level: level::progress(user.total_xp),
            streak: streak_view(streak_state, today),
            weekly_goal: WeeklyGoal { completed: completed_this_week.min(i32::MAX as i64) as i32, target: 5 },
            today: TodayStats {
                questions_answered: answered,
                correct_answers: correct,
                accuracy_percent: if answered > 0 {
                    ((correct as f64 / answered as f64) * 10_000.0).round() / 100.0
                } else {
                    0.0
                },
                quizzes_started: started,
                quizzes_remaining: if user.account_tier != "free" {
                    -1
                } else {
                    (self.free_quizzes_per_day - started).max(0)
                },
            },
            subjects,
            continue_learning,
            user,
            roles,
        })
    }

    pub async fn mastery(&self, user_id: Uuid) -> AppResult<Vec<MasteryDetail>> {
        learning_repo::list_mastery(&self.pool, user_id).await
    }

    /// Resume the unfinished attempt if any, else suggest the next quiz not yet completed,
    /// else fall back to the first published quiz.
    async fn continue_learning(&self, user_id: Uuid) -> AppResult<Option<ContinueLearning>> {
        let Some(profile) = user_repo::learning_profile(&self.pool, user_id).await? else {
            return Ok(None);
        };
        if let Some(attempt) = quiz_repo::latest_in_progress(&self.pool, user_id).await? {
            if let Some(quiz) = quiz_repo::get_quiz(&self.pool, attempt.quiz_id).await? {
                if quiz.grade_id == profile.grade_id && profile.subject_ids.contains(&quiz.subject_id) {
                    return Ok(Some(ContinueLearning { quiz, attempt: Some(attempt) }));
                }
            }
        }
        let quiz = match quiz_repo::next_unattempted_quiz(&self.pool, user_id, self.unlock, profile.grade_id, &profile.subject_ids)
            .await?
        {
            Some(q) => Some(q),
            None => quiz_repo::first_published_quiz(&self.pool, user_id, self.unlock, profile.grade_id, &profile.subject_ids).await?,
        };
        Ok(quiz.map(|quiz| ContinueLearning { quiz, attempt: None }))
    }
}
