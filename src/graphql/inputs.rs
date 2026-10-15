//! GraphQL input objects and their conversion into service commands.

use async_graphql::{InputObject, ID};

use super::{parse_id, parse_ids};
use crate::{
    curriculum::model::{CreateConceptCmd, CreateGradeCmd, CreateSubjectCmd, CreateTopicCmd},
    draft::model::QuestionPatch,
    error::AppResult,
    question::model::{CreateQuestionCmd, Difficulty, OptionCmd},
    quiz::model::CreateQuizCmd,
    resource::model::CreateResourceCmd,
    user::model::RegisterCmd,
};

#[derive(InputObject)]
pub struct RegisterInput {
    pub email: String,
    pub password: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub username: Option<String>,
}

#[derive(InputObject)]
pub struct CreateLearningResourceInput {
    /// Optional SEO slug. Defaults to a slug generated from the title.
    pub slug: Option<String>,
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    /// Price in the currency's smallest unit (KES cents). Example: KES 200 = 20000.
    pub price_amount: i64,
    #[graphql(default_with = "\"KES\".to_string()")]
    pub currency: String,
    pub grade_id: ID,
    pub subject_id: ID,
    pub academic_year: i16,
    /// 0 means all terms; otherwise 1, 2, or 3.
    pub school_term: i16,
    pub resource_type: String,
    /// Private RustFS/S3 object key, for example resources/grade-4/fractions.pdf. Never a URL.
    pub document_object_key: String,
    #[graphql(default = false)]
    pub publish: bool,
}

impl CreateLearningResourceInput {
    pub fn into_cmd(self) -> AppResult<CreateResourceCmd> {
        Ok(CreateResourceCmd {
            slug: self.slug,
            source_title: self.source_title,
            description: self.description,
            preview_image_url: self.preview_image_url,
            price_amount: self.price_amount,
            currency: self.currency.to_uppercase(),
            grade_id: parse_id(&self.grade_id)?,
            subject_id: parse_id(&self.subject_id)?,
            academic_year: self.academic_year,
            school_term: self.school_term,
            resource_type: self.resource_type,
            document_object_key: self.document_object_key,
            publish: self.publish,
        })
    }
}

#[derive(InputObject)]
pub struct UpdateLearningResourceInput {
    pub slug: Option<String>,
    pub source_title: String,
    pub description: String,
    pub preview_image_url: String,
    pub price_amount: i64,
    #[graphql(default_with = "\"KES\".to_string()")]
    pub currency: String,
    pub grade_id: ID,
    pub subject_id: ID,
    pub academic_year: i16,
    pub school_term: i16,
    pub resource_type: String,
    /// Omit to keep the currently uploaded private document.
    pub document_object_key: Option<String>,
}

impl UpdateLearningResourceInput {
    pub fn into_cmd(self) -> AppResult<crate::resource::model::UpdateResourceCmd> {
        Ok(crate::resource::model::UpdateResourceCmd {
            slug: self.slug,
            source_title: self.source_title,
            description: self.description,
            preview_image_url: self.preview_image_url,
            price_amount: self.price_amount,
            currency: self.currency.to_uppercase(),
            grade_id: parse_id(&self.grade_id)?,
            subject_id: parse_id(&self.subject_id)?,
            academic_year: self.academic_year,
            school_term: self.school_term,
            resource_type: self.resource_type,
            document_object_key: self.document_object_key,
        })
    }
}

impl From<RegisterInput> for RegisterCmd {
    fn from(i: RegisterInput) -> Self {
        Self {
            email: i.email,
            password: i.password,
            first_name: i.first_name,
            last_name: i.last_name,
            username: i.username,
        }
    }
}

#[derive(InputObject)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

#[derive(InputObject)]
pub struct CompleteOnboardingInput {
    pub username: Option<String>,
    pub grade_id: ID,
    pub subject_ids: Vec<ID>,
}

#[derive(InputObject)]
pub struct CreateGradeInput {
    pub name: String,
    pub code: String,
    pub level_number: i32,
}

impl From<CreateGradeInput> for CreateGradeCmd {
    fn from(i: CreateGradeInput) -> Self {
        Self { name: i.name, code: i.code, level_number: i.level_number }
    }
}

#[derive(InputObject)]
pub struct CreateSubjectInput {
    pub name: String,
    pub code: String,
    pub description: Option<String>,
    /// Grades that should offer this subject straight away.
    pub grade_ids: Option<Vec<ID>>,
}

impl CreateSubjectInput {
    pub fn into_cmd(self) -> AppResult<CreateSubjectCmd> {
        Ok(CreateSubjectCmd {
            name: self.name,
            code: self.code,
            description: self.description,
            grade_ids: parse_ids(&self.grade_ids.unwrap_or_default())?,
        })
    }
}

#[derive(InputObject)]
pub struct CreateTopicInput {
    pub grade_id: ID,
    pub subject_id: ID,
    pub name: String,
    pub description: Option<String>,
}

impl CreateTopicInput {
    pub fn into_cmd(self) -> AppResult<CreateTopicCmd> {
        Ok(CreateTopicCmd {
            grade_id: parse_id(&self.grade_id)?,
            subject_id: parse_id(&self.subject_id)?,
            name: self.name,
            description: self.description,
        })
    }
}

#[derive(InputObject)]
pub struct CreateConceptInput {
    pub topic_id: ID,
    pub name: String,
    pub description: Option<String>,
}

impl CreateConceptInput {
    pub fn into_cmd(self) -> AppResult<CreateConceptCmd> {
        Ok(CreateConceptCmd { topic_id: parse_id(&self.topic_id)?, name: self.name, description: self.description })
    }
}

#[derive(InputObject)]
pub struct OptionInput {
    pub option_text: String,
    pub is_correct: bool,
}

#[derive(InputObject)]
pub struct CreateQuestionInput {
    pub concept_id: ID,
    pub question_text: String,
    #[graphql(default_with = "Difficulty::Medium")]
    pub difficulty: Difficulty,
    pub explanation: Option<String>,
    /// Defaults to 10.
    pub points: Option<i32>,
    pub estimated_time_seconds: Option<i32>,
    /// 2-6 options, exactly one with `isCorrect: true`. Order is preserved.
    pub options: Vec<OptionInput>,
    /// Publish immediately instead of saving as a draft.
    #[graphql(default = false)]
    pub publish: bool,
}

impl CreateQuestionInput {
    pub fn into_cmd(self) -> AppResult<CreateQuestionCmd> {
        Ok(CreateQuestionCmd {
            concept_id: parse_id(&self.concept_id)?,
            question_text: self.question_text,
            difficulty: self.difficulty,
            explanation: self.explanation,
            points: self.points,
            estimated_time_seconds: self.estimated_time_seconds,
            options: self
                .options
                .into_iter()
                .map(|o| OptionCmd { text: o.option_text, is_correct: o.is_correct })
                .collect(),
            publish: self.publish,
        })
    }
}

#[derive(InputObject)]
pub struct CreateQuizInput {
    pub title: String,
    pub description: Option<String>,
    pub grade_id: ID,
    pub subject_id: ID,
    pub topic_id: Option<ID>,
    #[graphql(default_with = "Difficulty::Medium")]
    pub difficulty: Difficulty,
    #[graphql(default = true)]
    pub is_free: bool,
    pub time_limit_seconds: Option<i32>,
    /// Defaults to 50.
    pub pass_percentage: Option<i32>,
    /// Question order is the order of this list.
    pub question_ids: Vec<ID>,
    /// Publish immediately (all questions must already be published).
    #[graphql(default = false)]
    pub publish: bool,
}

impl CreateQuizInput {
    pub fn into_cmd(self) -> AppResult<CreateQuizCmd> {
        Ok(CreateQuizCmd {
            title: self.title,
            description: self.description,
            grade_id: parse_id(&self.grade_id)?,
            subject_id: parse_id(&self.subject_id)?,
            topic_id: self.topic_id.as_ref().map(parse_id).transpose()?,
            difficulty: self.difficulty,
            is_free: self.is_free,
            time_limit_seconds: self.time_limit_seconds,
            pass_percentage: self.pass_percentage,
            question_ids: parse_ids(&self.question_ids)?,
            publish: self.publish,
        })
    }
}

#[derive(InputObject)]
pub struct QuizDraftQuestionPatchInput {
    pub question_text: Option<String>,
    pub options: Option<Vec<String>>,
    pub correct_index: Option<i32>,
    /// Empty string clears the explanation.
    pub explanation: Option<String>,
    /// Empty string clears the hint.
    pub hint: Option<String>,
    /// Remove the question from (or restore it to) the quiz that will be published.
    pub excluded: Option<bool>,
    /// `up` or `down`. Empty string clears the rating.
    pub review_rating: Option<String>,
    /// What the AI should learn. Empty string clears the comment.
    pub review_comment: Option<String>,
}

impl From<QuizDraftQuestionPatchInput> for QuestionPatch {
    fn from(i: QuizDraftQuestionPatchInput) -> Self {
        Self {
            question_text: i.question_text,
            options: i.options,
            correct_index: i.correct_index,
            explanation: i.explanation,
            hint: i.hint,
            excluded: i.excluded,
            review_rating: i.review_rating,
            review_comment: i.review_comment,
        }
    }
}
