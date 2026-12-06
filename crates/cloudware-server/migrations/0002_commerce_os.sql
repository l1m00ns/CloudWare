-- CloudWare 0.2 — commerce operations.
-- Additive migration: existing installs keep all data. Replayable secrets are
-- stored encrypted by the vault; booleans are SQLite INTEGERs.

-- Additional hosted checkout gateways.
ALTER TABLE stores ADD COLUMN paypal_client_id TEXT;
ALTER TABLE stores ADD COLUMN paypal_secret_enc TEXT;
ALTER TABLE stores ADD COLUMN paypal_webhook_id TEXT;
ALTER TABLE stores ADD COLUMN paypal_mode TEXT NOT NULL DEFAULT 'live';
ALTER TABLE stores ADD COLUMN mollie_api_key_enc TEXT;
ALTER TABLE stores ADD COLUMN coinbase_api_key_enc TEXT;
ALTER TABLE stores ADD COLUMN coinbase_webhook_secret_enc TEXT;

-- Custom SMTP.
ALTER TABLE stores ADD COLUMN smtp_host TEXT;
ALTER TABLE stores ADD COLUMN smtp_port INTEGER;
ALTER TABLE stores ADD COLUMN smtp_username TEXT;
ALTER TABLE stores ADD COLUMN smtp_password_enc TEXT;
ALTER TABLE stores ADD COLUMN smtp_from_email TEXT;
ALTER TABLE stores ADD COLUMN smtp_from_name TEXT;
ALTER TABLE stores ADD COLUMN smtp_security TEXT NOT NULL DEFAULT 'starttls';
ALTER TABLE stores ADD COLUMN email_order_enabled INTEGER NOT NULL DEFAULT 1;
ALTER TABLE stores ADD COLUMN email_delivery_enabled INTEGER NOT NULL DEFAULT 1;

-- Captcha and operational alerts.
ALTER TABLE stores ADD COLUMN captcha_provider TEXT NOT NULL DEFAULT 'none';
ALTER TABLE stores ADD COLUMN captcha_site_key TEXT;
ALTER TABLE stores ADD COLUMN captcha_secret_enc TEXT;
ALTER TABLE stores ADD COLUMN discord_webhook_enc TEXT;
ALTER TABLE stores ADD COLUMN telegram_bot_token_enc TEXT;
ALTER TABLE stores ADD COLUMN telegram_chat_id TEXT;
ALTER TABLE stores ADD COLUMN support_widget_enabled INTEGER NOT NULL DEFAULT 1;
ALTER TABLE stores ADD COLUMN embed_enabled INTEGER NOT NULL DEFAULT 1;

CREATE TABLE store_domains (
    id                  TEXT PRIMARY KEY,
    store_id            TEXT NOT NULL UNIQUE REFERENCES stores(id) ON DELETE CASCADE,
    domain              TEXT NOT NULL UNIQUE COLLATE NOCASE,
    verification_token  TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'active', 'error')),
    last_error          TEXT,
    last_checked_at     TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX idx_store_domains_domain ON store_domains(domain);

CREATE TABLE support_tickets (
    id                  TEXT PRIMARY KEY,
    store_id            TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    access_token_hash   TEXT NOT NULL UNIQUE,
    email               TEXT NOT NULL,
    name                TEXT NOT NULL DEFAULT '',
    subject             TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'pending', 'closed')),
    priority            TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
    source              TEXT NOT NULL DEFAULT 'widget',
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    last_message_at     TEXT NOT NULL
);
CREATE INDEX idx_support_tickets_store ON support_tickets(store_id, status, last_message_at);
CREATE INDEX idx_support_tickets_email ON support_tickets(store_id, email);

CREATE TABLE support_messages (
    id              TEXT PRIMARY KEY,
    ticket_id       TEXT NOT NULL REFERENCES support_tickets(id) ON DELETE CASCADE,
    author_type     TEXT NOT NULL CHECK (author_type IN ('customer', 'owner', 'system')),
    author_name     TEXT NOT NULL DEFAULT '',
    body            TEXT NOT NULL,
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_support_messages_ticket ON support_messages(ticket_id, created_at);

CREATE TABLE email_outbox (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    order_id        TEXT REFERENCES orders(id) ON DELETE CASCADE,
    ticket_id       TEXT REFERENCES support_tickets(id) ON DELETE SET NULL,
    kind            TEXT NOT NULL,
    recipient       TEXT NOT NULL,
    subject_enc     TEXT NOT NULL,
    body_enc        TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'failed')),
    attempts        INTEGER NOT NULL DEFAULT 0,
    next_attempt_at TEXT NOT NULL,
    last_error      TEXT,
    created_at      TEXT NOT NULL,
    sent_at         TEXT
);
CREATE INDEX idx_email_outbox_due ON email_outbox(status, next_attempt_at);
CREATE INDEX idx_email_outbox_store ON email_outbox(store_id, created_at);
