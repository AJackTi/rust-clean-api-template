-- Optimistic concurrency token for todos. Existing rows start at version 1.
ALTER TABLE todos ADD COLUMN version INTEGER NOT NULL DEFAULT 1;
