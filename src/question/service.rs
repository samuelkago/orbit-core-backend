use std::collections::HashMap;

use sqlx::PgPool;
use uuid::Uuid;

use super::{model::*, repository};
use crate::{
    error::{AppError, AppResult},
    validation,
};

const MIN_OPTIONS: usize = 2;
const MAX_OPTIONS: usize = 6;
const DEFAULT_POINTS: i32 = 10;

/// A question together with all of its options (admin view).
pub type QuestionWithOptions = (QuestionRecord, Vec<OptionRecord>);

#[derive(Clone)]
pub struct QuestionService {
    pool: PgPool,
}

impl QuestionService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, admin_id: Uuid, cmd: CreateQuestionCmd) -> AppResult<QuestionWithOptions> {
        let text = validation::required_text("questionText", &cmd.question_text, 5000)?;
        let explanation = validation::optional_text("explanation", cmd.explanation.as_deref(), 5000)?;
        let points = validation::int_in_range("points", cmd.points.unwrap_or(DEFAULT_POINTS), 1, 1000)?;
        let est = cmd
            .estimated_time_seconds
            .map(|s| validation::int_in_range("estimatedTimeSeconds", s, 1, 3600))
            .transpose()?;
        let options = validate_options(&cmd.options)?;

        let mut tx = self.pool.begin().await?;
        let question = repository::insert_question(
            &mut *tx,
            cmd.concept_id,
            &text,
            cmd.difficulty.as_str(),
            explanation.as_deref(),
            points,
            est,
            cmd.publish,
            admin_id,
        )
        .await
        .map_err(|e| match e {
            AppError::Validation(_) => AppError::validation("the concept does not exist"),
            other => other,
        })?;

        let mut saved = Vec::with_capacity(options.len());
        for (i, (opt_text, is_correct)) in options.iter().enumerate() {
            saved.push(repository::insert_option(&mut *tx, question.id, (i + 1) as i32, opt_text, *is_correct).await?);
        }
        tx.commit().await?;
        Ok((question, saved))
    }

    pub async fn publish(&self, id: Uuid) -> AppResult<QuestionWithOptions> {
        let question = repository::publish_question(&self.pool, id).await?.ok_or(AppError::NotFound("question"))?;
        let options = repository::options_for_questions(&self.pool, &[id]).await?;
        Ok((question, options))
    }

    pub async fn get(&self, id: Uuid) -> AppResult<QuestionWithOptions> {
        let question = repository::get_question(&self.pool, id).await?.ok_or(AppError::NotFound("question"))?;
        let options = repository::options_for_questions(&self.pool, &[id]).await?;
        Ok((question, options))
    }

    pub async fn list(&self, filter: QuestionFilter, limit: i64, offset: i64) -> AppResult<Vec<QuestionWithOptions>> {
        let questions = repository::list_questions(&self.pool, &filter, limit, offset).await?;
        let ids: Vec<Uuid> = questions.iter().map(|q| q.id).collect();
        let mut by_question: HashMap<Uuid, Vec<OptionRecord>> = HashMap::new();
        for opt in repository::options_for_questions(&self.pool, &ids).await? {
            by_question.entry(opt.question_id).or_default().push(opt);
        }
        Ok(questions
            .into_iter()
            .map(|q| {
                let opts = by_question.remove(&q.id).unwrap_or_default();
                (q, opts)
            })
            .collect())
    }

    pub async fn count(&self, filter: QuestionFilter) -> AppResult<i64> {
        repository::count_questions(&self.pool, &filter).await
    }
}

/// 2-6 non-empty, distinct options with exactly one marked correct.
fn validate_options(options: &[OptionCmd]) -> AppResult<Vec<(String, bool)>> {
    if !(MIN_OPTIONS..=MAX_OPTIONS).contains(&options.len()) {
        return Err(AppError::validation(format!("a question needs between {MIN_OPTIONS} and {MAX_OPTIONS} options")));
    }
    let mut cleaned = Vec::with_capacity(options.len());
    for o in options {
        cleaned.push((validation::required_text("option text", &o.text, 1000)?, o.is_correct));
    }
    if cleaned.iter().filter(|(_, c)| *c).count() != 1 {
        return Err(AppError::validation("exactly one option must be marked correct"));
    }
    let mut texts: Vec<String> = cleaned.iter().map(|(t, _)| t.to_lowercase()).collect();
    texts.sort();
    texts.dedup();
    if texts.len() != cleaned.len() {
        return Err(AppError::validation("options must be distinct"));
    }
    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(t: &str, c: bool) -> OptionCmd {
        OptionCmd { text: t.into(), is_correct: c }
    }

    #[test]
    fn accepts_valid_options() {
        assert!(validate_options(&[o("1/4", false), o("3/4", true)]).is_ok());
    }

    #[test]
    fn rejects_bad_option_sets() {
        assert!(validate_options(&[o("only", true)]).is_err(), "too few");
        assert!(validate_options(&[o("a", false), o("b", false)]).is_err(), "none correct");
        assert!(validate_options(&[o("a", true), o("b", true)]).is_err(), "two correct");
        assert!(validate_options(&[o("a", true), o("A", false)]).is_err(), "duplicates");
        assert!(validate_options(&[o("a", true), o("  ", false)]).is_err(), "blank");
        let many: Vec<_> = (0..7).map(|i| o(&i.to_string(), i == 0)).collect();
        assert!(validate_options(&many).is_err(), "too many");
    }
}
