-- CloudWare 0.1.2 — Theme Studio, catalog import and integrations.
-- Additive: existing stores keep their data and receive the default theme.

ALTER TABLE stores ADD COLUMN theme_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE stores ADD COLUMN theme_preset TEXT NOT NULL DEFAULT 'midnight';
ALTER TABLE stores ADD COLUMN custom_css TEXT NOT NULL DEFAULT '';

-- Imported catalog entries are linked to their source so re-imports are
-- idempotent and never duplicate a product.
ALTER TABLE products ADD COLUMN image_url TEXT;
ALTER TABLE products ADD COLUMN external_source TEXT;
ALTER TABLE products ADD COLUMN external_id TEXT;
ALTER TABLE products ADD COLUMN featured INTEGER NOT NULL DEFAULT 0;
CREATE UNIQUE INDEX idx_products_external
    ON products(store_id, external_source, external_id)
    WHERE external_source IS NOT NULL AND external_id IS NOT NULL;

-- Provider credentials are encrypted with the instance vault. Only the
-- non-secret config (for example a SellAuth shop id) is readable.
CREATE TABLE store_integrations (
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    provider        TEXT NOT NULL,
    key_enc         TEXT NOT NULL,
    config_json     TEXT NOT NULL DEFAULT '{}',
    status          TEXT NOT NULL DEFAULT 'connected'
                    CHECK (status IN ('connected', 'error')),
    last_checked_at TEXT,
    last_error      TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    PRIMARY KEY (store_id, provider)
);

CREATE TABLE import_jobs (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    provider        TEXT NOT NULL,
    mode            TEXT NOT NULL CHECK (mode IN ('preview', 'apply')),
    status          TEXT NOT NULL CHECK (status IN ('completed', 'partial', 'failed')),
    conflict_policy TEXT NOT NULL DEFAULT 'skip'
                    CHECK (conflict_policy IN ('skip', 'update')),
    products_seen   INTEGER NOT NULL DEFAULT 0,
    created         INTEGER NOT NULL DEFAULT 0,
    updated         INTEGER NOT NULL DEFAULT 0,
    skipped         INTEGER NOT NULL DEFAULT 0,
    failed          INTEGER NOT NULL DEFAULT 0,
    report_json     TEXT NOT NULL DEFAULT '[]',
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_import_jobs_store ON import_jobs(store_id, created_at DESC);
