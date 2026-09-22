ALTER TABLE learning_resources ADD COLUMN slug TEXT;

UPDATE learning_resources
SET slug = coalesce(nullif(trim(both '-' from regexp_replace(lower(source_title), '[^a-z0-9]+', '-', 'g')), ''), 'resource') || '-' || left(id::text, 8);

ALTER TABLE learning_resources ALTER COLUMN slug SET NOT NULL;
ALTER TABLE learning_resources ADD CONSTRAINT learning_resources_slug_unique UNIQUE (slug);
ALTER TABLE learning_resources ADD CONSTRAINT learning_resources_slug_format CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$');
