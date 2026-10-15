-- Admin feedback on AI draft questions. Used as lessons for later forge generations
-- (prompt memory / correction loop — not model weight fine-tuning).

ALTER TABLE quiz_draft_questions
    ADD COLUMN review_rating VARCHAR(8),
    ADD COLUMN review_comment TEXT,
    ADD COLUMN feedback_at TIMESTAMPTZ;

ALTER TABLE quiz_draft_questions
    ADD CONSTRAINT quiz_draft_questions_review_rating_valid
        CHECK (review_rating IS NULL OR review_rating IN ('up', 'down'));

ALTER TABLE quiz_draft_questions
    ADD CONSTRAINT quiz_draft_questions_review_comment_len
        CHECK (review_comment IS NULL OR char_length(review_comment) <= 1000);

CREATE INDEX idx_quiz_draft_questions_feedback
    ON quiz_draft_questions (feedback_at DESC)
    WHERE review_comment IS NOT NULL OR review_rating IS NOT NULL;
