-- CloudWare initial schema.
-- All timestamps are RFC3339 UTC strings. All money is integer minor units.
-- Secrets that can be replayed are encrypted with AES-256-GCM (vault) and never
-- returned by list endpoints.

PRAGMA foreign_keys = ON;

CREATE TABLE users (
    id              TEXT PRIMARY KEY,
    email           TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash   TEXT NOT NULL,
    name            TEXT NOT NULL,
    role            TEXT NOT NULL DEFAULT 'owner' CHECK (role IN ('owner', 'admin', 'member')),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE TABLE sessions (
    id              TEXT PRIMARY KEY,
    user_id         TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      TEXT NOT NULL UNIQUE,
    csrf_token      TEXT NOT NULL,
    expires_at      TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    ip_hash         TEXT,
    user_agent      TEXT
);
CREATE INDEX idx_sessions_user ON sessions(user_id);
CREATE INDEX idx_sessions_expiry ON sessions(expires_at);

CREATE TABLE stores (
    id                          TEXT PRIMARY KEY,
    owner_id                    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name                        TEXT NOT NULL,
    slug                        TEXT NOT NULL UNIQUE,
    description                 TEXT NOT NULL DEFAULT '',
    currency                    TEXT NOT NULL DEFAULT 'EUR',
    support_email               TEXT,
    logo_url                    TEXT,
    brand_color                 TEXT NOT NULL DEFAULT '#22d3ee',
    status                      TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused')),
    stripe_publishable_key      TEXT,
    stripe_secret_enc           TEXT,
    stripe_webhook_secret_enc   TEXT,
    manual_instructions         TEXT,
    created_at                  TEXT NOT NULL,
    updated_at                  TEXT NOT NULL
);
CREATE INDEX idx_stores_owner ON stores(owner_id);

CREATE TABLE applications (
    id                      TEXT PRIMARY KEY,
    store_id                TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    name                    TEXT NOT NULL,
    slug                    TEXT NOT NULL,
    app_secret_hash         TEXT NOT NULL,
    version                 TEXT NOT NULL DEFAULT '1.0.0',
    status                  TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused')),
    hwid_lock               INTEGER NOT NULL DEFAULT 1,
    force_hwid              INTEGER NOT NULL DEFAULT 1,
    min_hwid_len            INTEGER NOT NULL DEFAULT 8,
    trial_enabled           INTEGER NOT NULL DEFAULT 0,
    trial_days              INTEGER NOT NULL DEFAULT 7,
    update_url              TEXT,
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL,
    UNIQUE(store_id, slug)
);

CREATE TABLE app_licenses (
    id              TEXT PRIMARY KEY,
    app_id          TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    key_hash        TEXT NOT NULL UNIQUE,
    key_masked      TEXT NOT NULL,
    key_enc         TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'inactive' CHECK (status IN ('inactive', 'active', 'paused', 'banned', 'expired', 'revoked')),
    license_type    TEXT NOT NULL DEFAULT 'days' CHECK (license_type IN ('hours', 'days', 'weeks', 'months', 'lifetime')),
    duration_hours  INTEGER,
    max_devices     INTEGER NOT NULL DEFAULT 1,
    note            TEXT NOT NULL DEFAULT '',
    customer_email  TEXT,
    order_id        TEXT,
    plan            TEXT NOT NULL DEFAULT 'default',
    features        TEXT NOT NULL DEFAULT '[]',
    activated_at    TEXT,
    expires_at      TEXT,
    revoked_at      TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
CREATE INDEX idx_licenses_app ON app_licenses(app_id);
CREATE INDEX idx_licenses_status ON app_licenses(status);
CREATE INDEX idx_licenses_order ON app_licenses(order_id);

CREATE TABLE app_devices (
    id              TEXT PRIMARY KEY,
    license_id      TEXT NOT NULL REFERENCES app_licenses(id) ON DELETE CASCADE,
    hwid_hash       TEXT NOT NULL,
    hwid_masked     TEXT NOT NULL,
    first_seen      TEXT NOT NULL,
    last_seen       TEXT NOT NULL,
    last_ip_hash    TEXT,
    UNIQUE(license_id, hwid_hash)
);
CREATE INDEX idx_devices_license ON app_devices(license_id);

CREATE TABLE app_sessions (
    id              TEXT PRIMARY KEY,
    license_id      TEXT NOT NULL REFERENCES app_licenses(id) ON DELETE CASCADE,
    device_id       TEXT NOT NULL REFERENCES app_devices(id) ON DELETE CASCADE,
    token_hash      TEXT NOT NULL UNIQUE,
    app_version     TEXT,
    created_at      TEXT NOT NULL,
    last_seen_at    TEXT NOT NULL,
    expires_at      TEXT NOT NULL,
    revoked_at      TEXT,
    ip_hash         TEXT
);
CREATE INDEX idx_app_sessions_license ON app_sessions(license_id);

CREATE TABLE app_trials (
    id              TEXT PRIMARY KEY,
    app_id          TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    hwid_hash       TEXT NOT NULL,
    license_id      TEXT NOT NULL REFERENCES app_licenses(id) ON DELETE CASCADE,
    created_at      TEXT NOT NULL,
    UNIQUE(app_id, hwid_hash)
);

CREATE TABLE app_versions (
    id              TEXT PRIMARY KEY,
    app_id          TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    version         TEXT NOT NULL,
    channel         TEXT NOT NULL DEFAULT 'stable',
    download_url    TEXT NOT NULL,
    notes           TEXT NOT NULL DEFAULT '',
    mandatory       INTEGER NOT NULL DEFAULT 0,
    created_at      TEXT NOT NULL,
    UNIQUE(app_id, channel, version)
);

CREATE TABLE app_variables (
    id              TEXT PRIMARY KEY,
    app_id          TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    key             TEXT NOT NULL,
    value           TEXT NOT NULL,
    sensitive       INTEGER NOT NULL DEFAULT 0,
    updated_at      TEXT NOT NULL,
    UNIQUE(app_id, key)
);

CREATE TABLE app_hwid_resets (
    id              TEXT PRIMARY KEY,
    license_id      TEXT NOT NULL REFERENCES app_licenses(id) ON DELETE CASCADE,
    old_hwid_masked TEXT,
    new_hwid_masked TEXT,
    actor           TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'approved' CHECK (status IN ('pending', 'approved', 'rejected')),
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_hwid_resets_license ON app_hwid_resets(license_id);

CREATE TABLE product_files (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    original_name   TEXT NOT NULL,
    storage_path    TEXT NOT NULL,
    content_type    TEXT NOT NULL,
    size_bytes      INTEGER NOT NULL,
    sha256          TEXT NOT NULL,
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_files_store ON product_files(store_id);

CREATE TABLE products (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    slug            TEXT NOT NULL,
    description       TEXT NOT NULL DEFAULT '',
    status          TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'draft', 'archived')),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    UNIQUE(store_id, slug)
);
CREATE INDEX idx_products_store ON products(store_id);

CREATE TABLE product_variants (
    id                      TEXT PRIMARY KEY,
    product_id              TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    name                    TEXT NOT NULL,
    sku                     TEXT,
    price_cents             INTEGER NOT NULL CHECK (price_cents >= 0),
    currency                TEXT NOT NULL,
    stock                   INTEGER,
    delivery_type           TEXT NOT NULL CHECK (delivery_type IN ('license_keys', 'generated_license', 'file', 'static', 'dynamic')),
    static_content          TEXT,
    file_id                 TEXT REFERENCES product_files(id) ON DELETE SET NULL,
    license_app_id          TEXT REFERENCES applications(id) ON DELETE SET NULL,
    license_duration_hours  INTEGER,
    license_max_devices     INTEGER NOT NULL DEFAULT 1,
    license_features        TEXT NOT NULL DEFAULT '[]',
    dynamic_url             TEXT,
    max_downloads           INTEGER NOT NULL DEFAULT 5,
    download_expiry_hours   INTEGER NOT NULL DEFAULT 72,
    sort_order              INTEGER NOT NULL DEFAULT 0,
    active                  INTEGER NOT NULL DEFAULT 1,
    created_at              TEXT NOT NULL
);
CREATE INDEX idx_variants_product ON product_variants(product_id);

CREATE TABLE inventory_items (
    id              TEXT PRIMARY KEY,
    variant_id      TEXT NOT NULL REFERENCES product_variants(id) ON DELETE CASCADE,
    value_enc       TEXT NOT NULL,
    value_hash      TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'available' CHECK (status IN ('available', 'reserved', 'delivered', 'revoked')),
    order_id        TEXT,
    created_at      TEXT NOT NULL,
    delivered_at    TEXT,
    UNIQUE(variant_id, value_hash)
);
CREATE INDEX idx_inventory_variant_status ON inventory_items(variant_id, status);

CREATE TABLE coupons (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    code            TEXT NOT NULL COLLATE NOCASE,
    discount_type   TEXT NOT NULL CHECK (discount_type IN ('percent', 'fixed')),
    amount          INTEGER NOT NULL CHECK (amount > 0),
    min_order_cents INTEGER NOT NULL DEFAULT 0,
    max_uses        INTEGER,
    times_used      INTEGER NOT NULL DEFAULT 0,
    active          INTEGER NOT NULL DEFAULT 1,
    expires_at      TEXT,
    created_at      TEXT NOT NULL,
    UNIQUE(store_id, code)
);

CREATE TABLE orders (
    id                  TEXT PRIMARY KEY,
    store_id            TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    number              TEXT NOT NULL,
    customer_email      TEXT NOT NULL,
    customer_name       TEXT NOT NULL DEFAULT '',
    status              TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'fulfilling', 'fulfilled', 'refunded', 'cancelled', 'failed')),
    currency            TEXT NOT NULL,
    subtotal_cents      INTEGER NOT NULL,
    discount_cents      INTEGER NOT NULL DEFAULT 0,
    total_cents         INTEGER NOT NULL,
    payment_method      TEXT NOT NULL DEFAULT 'manual',
    payment_ref         TEXT,
    payment_url         TEXT,
    access_token_hash   TEXT NOT NULL,
    access_token_enc    TEXT NOT NULL,
    idempotency_key     TEXT,
    coupon_code         TEXT,
    notes               TEXT NOT NULL DEFAULT '',
    ip_hash             TEXT,
    created_at          TEXT NOT NULL,
    paid_at             TEXT,
    fulfilled_at        TEXT,
    updated_at          TEXT NOT NULL,
    UNIQUE(store_id, number),
    UNIQUE(store_id, idempotency_key)
);
CREATE INDEX idx_orders_store_created ON orders(store_id, created_at);
CREATE INDEX idx_orders_status ON orders(store_id, status);

CREATE TABLE order_items (
    id                  TEXT PRIMARY KEY,
    order_id            TEXT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    product_id          TEXT NOT NULL,
    variant_id          TEXT NOT NULL,
    product_name        TEXT NOT NULL,
    variant_name        TEXT NOT NULL,
    delivery_type       TEXT NOT NULL,
    unit_price_cents    INTEGER NOT NULL,
    quantity            INTEGER NOT NULL CHECK (quantity > 0),
    total_cents         INTEGER NOT NULL
);
CREATE INDEX idx_order_items_order ON order_items(order_id);

CREATE TABLE deliveries (
    id                  TEXT PRIMARY KEY,
    order_id            TEXT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    order_item_id       TEXT NOT NULL REFERENCES order_items(id) ON DELETE CASCADE,
    kind                TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'delivered' CHECK (status IN ('pending', 'delivered', 'revoked', 'failed')),
    content_enc         TEXT,
    file_id             TEXT REFERENCES product_files(id) ON DELETE SET NULL,
    download_token_hash TEXT UNIQUE,
    download_token_enc  TEXT,
    download_count      INTEGER NOT NULL DEFAULT 0,
    max_downloads       INTEGER,
    expires_at          TEXT,
    notes               TEXT,
    created_at          TEXT NOT NULL
);
CREATE INDEX idx_deliveries_order ON deliveries(order_id);

CREATE TABLE webhook_endpoints (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    url             TEXT NOT NULL,
    description     TEXT NOT NULL DEFAULT '',
    secret_enc      TEXT NOT NULL,
    events          TEXT NOT NULL DEFAULT '[]',
    active          INTEGER NOT NULL DEFAULT 1,
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_webhooks_store ON webhook_endpoints(store_id);

CREATE TABLE webhook_deliveries (
    id              TEXT PRIMARY KEY,
    endpoint_id     TEXT NOT NULL REFERENCES webhook_endpoints(id) ON DELETE CASCADE,
    event           TEXT NOT NULL,
    payload         TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'delivered', 'failed')),
    attempts        INTEGER NOT NULL DEFAULT 0,
    next_attempt_at TEXT NOT NULL,
    response_status INTEGER,
    last_error      TEXT,
    created_at      TEXT NOT NULL,
    delivered_at    TEXT
);
CREATE INDEX idx_webhook_deliveries_due ON webhook_deliveries(status, next_attempt_at);

CREATE TABLE api_keys (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    name            TEXT NOT NULL,
    prefix          TEXT NOT NULL UNIQUE,
    secret_hash     TEXT NOT NULL,
    scopes          TEXT NOT NULL DEFAULT '[]',
    last_used_at    TEXT,
    expires_at      TEXT,
    revoked_at      TEXT,
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_api_keys_store ON api_keys(store_id);

CREATE TABLE audit_logs (
    id              TEXT PRIMARY KEY,
    store_id        TEXT REFERENCES stores(id) ON DELETE CASCADE,
    actor_type      TEXT NOT NULL,
    actor_id        TEXT NOT NULL,
    action          TEXT NOT NULL,
    target          TEXT,
    metadata        TEXT NOT NULL DEFAULT '{}',
    ip_hash         TEXT,
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_audit_store_created ON audit_logs(store_id, created_at);

CREATE TABLE storefront_events (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    product_id      TEXT,
    kind            TEXT NOT NULL CHECK (kind IN ('view', 'checkout_start', 'checkout_complete')),
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_events_store_created ON storefront_events(store_id, created_at);

CREATE TABLE blacklist_entries (
    id              TEXT PRIMARY KEY,
    store_id        TEXT NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    kind            TEXT NOT NULL CHECK (kind IN ('email', 'domain', 'ip', 'country')),
    value           TEXT NOT NULL COLLATE NOCASE,
    reason          TEXT NOT NULL DEFAULT '',
    created_at      TEXT NOT NULL,
    UNIQUE(store_id, kind, value)
);

CREATE TABLE settings (
    key             TEXT PRIMARY KEY,
    value           TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
