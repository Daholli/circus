-- SHA-256 repositories use 64-character commit hashes.
ALTER TABLE evaluations
ALTER COLUMN commit_hash TYPE VARCHAR(64),
ALTER COLUMN source_base_commit TYPE VARCHAR(64);

ALTER TABLE evaluation_source_heads
ALTER COLUMN commit_hash TYPE VARCHAR(64);
