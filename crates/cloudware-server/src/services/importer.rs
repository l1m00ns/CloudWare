//! Catalog importers for SellAuth, Sellix and generic JSON/CSV.
//!
//! Provider payloads are normalized into a small internal shape first, so the
//! UI preview, the apply step and MCP all share exactly the same validation.
//! API keys are decrypted only for the outbound request and are never logged,
//! returned or persisted in the import report.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Row;

use crate::db;
use crate::error::AppError;
use crate::models::Store;
use crate::state::AppState;
use crate::util::{unique_product_slug, valid_http_url};

const MAX_PRODUCTS: usize = 500;
const MAX_VARIANTS_PER_PRODUCT: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedVariant {
    pub name: String,
    pub price_cents: i64,
    #[serde(default)]
    pub stock: Option<i64>,
    #[serde(default)]
    pub sku: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedProduct {
    pub external_id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub image_url: Option<String>,
    pub variants: Vec<ImportedVariant>,
    #[serde(default)]
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportStats {
    pub products: usize,
    pub variants: usize,
    pub min_price_cents: i64,
    pub max_price_cents: i64,
    pub total_stock: i64,
    pub unlimited_variants: usize,
    pub warnings: usize,
}

pub fn stats(products: &[ImportedProduct]) -> ImportStats {
    let mut variants = 0usize;
    let mut min = i64::MAX;
    let mut max = 0i64;
    let mut stock = 0i64;
    let mut unlimited = 0usize;
    let mut warnings = 0usize;
    for product in products {
        variants += product.variants.len();
        if product.warning.is_some() {
            warnings += 1;
        }
        for variant in &product.variants {
            min = min.min(variant.price_cents);
            max = max.max(variant.price_cents);
            match variant.stock {
                Some(value) => stock += value.max(0),
                None => unlimited += 1,
            }
        }
    }
    ImportStats {
        products: products.len(),
        variants,
        min_price_cents: if min == i64::MAX { 0 } else { min },
        max_price_cents: max,
        total_stock: stock,
        unlimited_variants: unlimited,
        warnings,
    }
}

/// Normalize a provider payload. Accepts the common shapes returned by
/// SellAuth (`data`), Sellix (`data.products`) and hand-written JSON arrays.
pub fn normalize_payload(payload: &Value, provider: &str) -> Result<Vec<ImportedProduct>, String> {
    let list = payload
        .as_array()
        .or_else(|| payload.get("products").and_then(Value::as_array))
        .or_else(|| payload.get("data").and_then(Value::as_array))
        .or_else(|| {
            payload
                .get("data")
                .and_then(|data| data.get("products"))
                .and_then(Value::as_array)
        })
        .ok_or_else(|| {
            "Expected a JSON array or an object containing `products`/`data`.".to_string()
        })?;
    if list.len() > MAX_PRODUCTS {
        return Err(format!(
            "Import at most {MAX_PRODUCTS} products at a time."
        ));
    }
    let mut products = Vec::with_capacity(list.len());
    for item in list {
        if let Some(product) = normalize_product(item, provider) {
            products.push(product);
        }
    }
    if products.is_empty() {
        return Err("No importable products were found in this payload.".into());
    }
    Ok(products)
}

fn normalize_product(item: &Value, provider: &str) -> Option<ImportedProduct> {
    let name = pick_string(item, &["name", "title", "product_name"])?;
    let name = name.trim().chars().take(120).collect::<String>();
    if name.is_empty() {
        return None;
    }
    let external_id = pick_string(item, &["id", "uniqid", "product_id", "uuid"])
        .or_else(|| pick_string(item, &["slug", "path"]))
        .unwrap_or_else(|| {
            let digest = Sha256::digest(format!("{provider}:{name}").as_bytes());
            format!("auto-{}", hex::encode(&digest[..8]))
        });
    let description = pick_string(item, &["description", "short_description", "summary"])
        .unwrap_or_default();
    let description: String = description.chars().take(20_000).collect();
    let image_url = pick_image(item);
    let mut variants = Vec::new();

    if let Some(list) = item.get("variants").and_then(Value::as_array) {
        for variant in list.iter().take(MAX_VARIANTS_PER_PRODUCT) {
            if let Some(value) = normalize_variant(variant) {
                variants.push(value);
            }
        }
    }
    if variants.is_empty() {
        let price = price_cents(item, "price")
            .or_else(|| price_cents(item, "price_cents"))
            .unwrap_or(0);
        variants.push(ImportedVariant {
            name: "Default".into(),
            price_cents: price.max(0),
            stock: stock_value(item.get("stock")),
            sku: pick_string(item, &["sku"]),
        });
    }

    let warning = if variants.iter().all(|variant| variant.price_cents == 0) {
        Some("All variants have a zero price. Review pricing before publishing.".into())
    } else {
        None
    };

    Some(ImportedProduct {
        external_id: external_id.chars().take(200).collect(),
        name,
        description,
        image_url,
        variants,
        warning,
    })
}

fn normalize_variant(item: &Value) -> Option<ImportedVariant> {
    let name = pick_string(item, &["name", "title", "variant_name"])
        .unwrap_or_else(|| "Default".into());
    let price = price_cents(item, "price")
        .or_else(|| price_cents(item, "price_cents"))
        .unwrap_or(0);
    Some(ImportedVariant {
        name: name.trim().chars().take(120).collect(),
        price_cents: price.max(0),
        stock: stock_value(item.get("stock")),
        sku: pick_string(item, &["sku"]),
    })
}

fn pick_string(value: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(raw) = value.get(*key) {
            if let Some(text) = raw.as_str() {
                if !text.trim().is_empty() {
                    return Some(text.to_string());
                }
            }
            if let Some(number) = raw.as_i64() {
                return Some(number.to_string());
            }
        }
    }
    None
}

fn pick_image(value: &Value) -> Option<String> {
    for key in ["image_url", "image", "thumbnail", "cover"] {
        if let Some(raw) = value.get(key) {
            if let Some(text) = raw.as_str() {
                if valid_http_url(text) {
                    return Some(text.to_string());
                }
            }
            if let Some(url) = raw.get("url").and_then(Value::as_str) {
                if valid_http_url(url) {
                    return Some(url.to_string());
                }
            }
        }
    }
    if let Some(images) = value.get("images").and_then(Value::as_array) {
        for image in images {
            if let Some(text) = image.as_str() {
                if valid_http_url(text) {
                    return Some(text.to_string());
                }
            }
            if let Some(url) = image.get("url").and_then(Value::as_str) {
                if valid_http_url(url) {
                    return Some(url.to_string());
                }
            }
        }
    }
    None
}

/// Provider prices are decimal major units. `price_cents` is accepted as
/// already-converted minor units. Rounded half-up to avoid float drift.
fn price_cents(value: &Value, key: &str) -> Option<i64> {
    let raw = value.get(key)?;
    if key == "price_cents" {
        if let Some(integer) = raw.as_i64() {
            return Some(integer);
        }
    }
    if let Some(string) = raw.as_str() {
        let cleaned = string.trim().replace(',', ".");
        return cleaned.parse::<f64>().ok().map(|value| (value * 100.0).round() as i64);
    }
    raw.as_f64().map(|value| (value * 100.0).round() as i64)
}

/// `-1`, `null` and missing mean unlimited. Zero means out of stock.
fn stock_value(raw: Option<&Value>) -> Option<i64> {
    let raw = raw?;
    if raw.is_null() {
        return None;
    }
    if let Some(number) = raw.as_i64() {
        return if number < 0 { None } else { Some(number) };
    }
    if let Some(text) = raw.as_str() {
        if text.eq_ignore_ascii_case("unlimited") || text.eq_ignore_ascii_case("infinite") {
            return None;
        }
        if let Ok(number) = text.parse::<i64>() {
            return if number < 0 { None } else { Some(number) };
        }
    }
    None
}

/// Small RFC-4180-ish CSV parser: quoted fields, escaped quotes, CRLF and a
/// UTF-8 BOM. Enough for product exports without adding a dependency.
pub fn parse_csv(raw: &str) -> Result<Vec<ImportedProduct>, String> {
    let raw = raw.trim_start_matches('\u{feff}');
    let rows = parse_csv_rows(raw);
    if rows.len() < 2 {
        return Err("CSV needs a header row and at least one product row.".into());
    }
    let headers: Vec<String> = rows[0]
        .iter()
        .map(|header| header.trim().to_ascii_lowercase())
        .collect();
    let index = |names: &[&str]| {
        headers
            .iter()
            .position(|header| names.contains(&header.as_str()))
    };
    let name_at = index(&["name", "title", "product"]).ok_or_else(|| {
        "CSV must contain a `name` (or `title`) column.".to_string()
    })?;
    let price_at = index(&["price", "price_cents", "amount"]);
    let description_at = index(&["description", "desc", "summary"]);
    let stock_at = index(&["stock", "inventory", "quantity"]);
    let sku_at = index(&["sku", "id", "external_id"]);
    let image_at = index(&["image", "image_url", "picture"]);

    let mut products = Vec::new();
    for row in rows.iter().skip(1) {
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        let name = row
            .get(name_at)
            .map(|value| value.trim())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let price = price_at
            .and_then(|at| row.get(at))
            .map(|value| parse_csv_price(value))
            .unwrap_or(0);
        let stock = stock_at
            .and_then(|at| row.get(at))
            .and_then(|value| {
                let value = value.trim();
                if value.is_empty() {
                    return None;
                }
                if value.eq_ignore_ascii_case("unlimited") {
                    return None;
                }
                value.parse::<i64>().ok().map(|number| number.max(0))
            });
        let sku = sku_at
            .and_then(|at| row.get(at))
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let image_url = image_at
            .and_then(|at| row.get(at))
            .map(|value| value.trim().to_string())
            .filter(|value| valid_http_url(value));
        products.push(ImportedProduct {
            external_id: sku.clone().unwrap_or_else(|| {
                let digest = Sha256::digest(name.as_bytes());
                format!("csv-{}", hex::encode(&digest[..8]))
            }),
            name: name.chars().take(120).collect(),
            description: description_at
                .and_then(|at| row.get(at))
                .map(|value| value.chars().take(20_000).collect())
                .unwrap_or_default(),
            image_url,
            variants: vec![ImportedVariant {
                name: "Default".into(),
                price_cents: price,
                stock,
                sku,
            }],
            warning: None,
        });
        if products.len() >= MAX_PRODUCTS {
            break;
        }
    }
    if products.is_empty() {
        return Err("No product rows were found in this CSV.".into());
    }
    Ok(products)
}

fn parse_csv_rows(raw: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(ch);
            }
            continue;
        }
        match ch {
            '"' if cell.is_empty() => quoted = true,
            ',' => {
                row.push(cell.trim().to_string());
                cell.clear();
            }
            '\r' => {}
            '\n' => {
                row.push(cell.trim().to_string());
                cell.clear();
                if !row.is_empty() {
                    rows.push(std::mem::take(&mut row));
                }
            }
            _ => cell.push(ch),
        }
    }
    row.push(cell.trim().to_string());
    if !row.is_empty() && !(row.len() == 1 && row[0].is_empty()) {
        rows.push(row);
    }
    rows
}

fn parse_csv_price(raw: &str) -> i64 {
    let cleaned = raw.trim().replace([' ', ','], "").replace('€', "").replace('$', "");
    cleaned
        .parse::<f64>()
        .map(|value| (value * 100.0).round() as i64)
        .unwrap_or(0)
        .max(0)
}

pub fn parse_provider(provider: &str) -> Result<&'static str, AppError> {
    match provider.trim().to_ascii_lowercase().as_str() {
        "sellauth" => Ok("sellauth"),
        "sellix" => Ok("sellix"),
        "json" | "csv" | "generic" => Ok("json"),
        _ => Err(AppError::validation(
            "Provider must be sellauth, sellix or json.",
        )),
    }
}

/// Fetch every page (bounded) from SellAuth for one shop.
pub async fn fetch_sellauth(
    state: &AppState,
    shop_id: &str,
    api_key: &str,
) -> Result<Vec<ImportedProduct>, AppError> {
    if shop_id.is_empty() || shop_id.len() > 32 || !shop_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::validation(
            "SellAuth shop ID must be the numeric ID from your dashboard.",
        ));
    }
    let mut collected = Vec::new();
    for page in 1..=10 {
        let url = format!(
            "https://api.sellauth.com/v1/shops/{shop_id}/products?page={page}"
        );
        let body = provider_get(state, &url, api_key, "SellAuth").await?;
        let items = body
            .get("data")
            .and_then(Value::as_array)
            .or_else(|| body.get("products").and_then(Value::as_array))
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            break;
        }
        let mut page_products = normalize_payload(&Value::Array(items), "sellauth")
            .map_err(AppError::validation)?;
        collected.append(&mut page_products);
        if collected.len() >= MAX_PRODUCTS {
            break;
        }
        let last_page = body
            .pointer("/meta/last_page")
            .and_then(Value::as_i64)
            .unwrap_or(page as i64);
        if page as i64 >= last_page {
            break;
        }
    }
    if collected.is_empty() {
        return Err(AppError::validation(
            "SellAuth returned no products for this shop.",
        ));
    }
    collected.truncate(MAX_PRODUCTS);
    Ok(collected)
}

/// Fetch every page (bounded) from Sellix.
pub async fn fetch_sellix(
    state: &AppState,
    api_key: &str,
) -> Result<Vec<ImportedProduct>, AppError> {
    let mut collected = Vec::new();
    for page in 1..=10 {
        let url = format!("https://dev.sellix.io/v1/products?page={page}");
        let body = provider_get(state, &url, api_key, "Sellix").await?;
        let items = body
            .pointer("/data/products")
            .and_then(Value::as_array)
            .or_else(|| body.get("data").and_then(Value::as_array))
            .or_else(|| body.get("products").and_then(Value::as_array))
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            break;
        }
        let mut page_products = normalize_payload(&Value::Array(items), "sellix")
            .map_err(AppError::validation)?;
        collected.append(&mut page_products);
        if collected.len() >= MAX_PRODUCTS {
            break;
        }
        let last_page = body
            .pointer("/data/last_page")
            .or_else(|| body.pointer("/meta/last_page"))
            .and_then(Value::as_i64)
            .unwrap_or(page as i64);
        if page as i64 >= last_page {
            break;
        }
    }
    if collected.is_empty() {
        return Err(AppError::validation("Sellix returned no products."));
    }
    collected.truncate(MAX_PRODUCTS);
    Ok(collected)
}

async fn provider_get(
    state: &AppState,
    url: &str,
    api_key: &str,
    label: &str,
) -> Result<Value, AppError> {
    let response = state
        .http
        .get(url)
        .bearer_auth(api_key)
        .header("Accept", "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| AppError::bad_request(format!("{label} is unreachable: {e}")))?;
    let status = response.status();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(AppError::validation(format!(
            "{label} rejected the API key. Check its scopes and try again."
        )));
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(AppError::TooManyRequests(format!(
            "{label} rate limit reached. Wait a minute and retry."
        )));
    }
    if !status.is_success() {
        let message = body
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| body.get("error").and_then(Value::as_str))
            .unwrap_or("the provider refused the request");
        return Err(AppError::bad_request(format!("{label}: {message}")));
    }
    Ok(body)
}

/// Load and decrypt a saved provider integration.
pub async fn saved_integration(
    state: &AppState,
    store_id: &str,
    provider: &str,
) -> Result<(String, Value), AppError> {
    let row = sqlx::query(
        "SELECT key_enc, config_json FROM store_integrations WHERE store_id = ? AND provider = ?",
    )
    .bind(store_id)
    .bind(provider)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading integration"))?
    .ok_or_else(|| {
        AppError::validation(format!(
            "Connect {provider} first or provide an API key for this import."
        ))
    })?;
    let key_enc: String = row.get("key_enc");
    let config: Value = serde_json::from_str(&row.get::<String, _>("config_json"))
        .unwrap_or_else(|_| json!({}));
    let key = state
        .vault
        .decrypt(&key_enc)
        .map_err(|e| AppError::internal(e.context("decrypting integration key")))?;
    Ok((key, config))
}

/// Resolve products for a request: pasted payload/CSV, or the live provider.
/// `api_key` and `shop_id` override the stored integration.
pub async fn resolve_products(
    state: &AppState,
    store_id: &str,
    provider: &str,
    api_key: Option<&str>,
    shop_id: Option<&str>,
    payload: Option<&Value>,
    csv: Option<&str>,
) -> Result<Vec<ImportedProduct>, AppError> {
    let provider = parse_provider(provider)?;
    if let Some(csv) = csv.filter(|value| !value.trim().is_empty()) {
        if csv.len() > 2_000_000 {
            return Err(AppError::validation("CSV input is limited to 2 MB."));
        }
        return parse_csv(csv).map_err(AppError::validation);
    }
    if let Some(payload) = payload {
        return normalize_payload(payload, provider).map_err(AppError::validation);
    }
    let (saved_key, config) = saved_integration(state, store_id, provider).await?;
    let key = api_key
        .filter(|value| !value.trim().is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or(saved_key);
    match provider {
        "sellauth" => {
            let shop = shop_id
                .filter(|value| !value.trim().is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| {
                    config
                        .get("shop_id")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned)
                })
                .ok_or_else(|| {
                    AppError::validation("SellAuth requires the numeric shop ID.")
                })?;
            fetch_sellauth(state, &shop, &key).await
        }
        "sellix" => fetch_sellix(state, &key).await,
        _ => Err(AppError::validation(
            "JSON imports need a `payload` or `csv` field.",
        )),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConflictPolicy {
    Skip,
    Update,
}

impl ConflictPolicy {
    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "skip" => Ok(Self::Skip),
            "update" => Ok(Self::Update),
            _ => Err(AppError::validation(
                "Conflict policy must be skip or update.",
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Skip => "skip",
            Self::Update => "update",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportItemResult {
    pub name: String,
    pub external_id: String,
    pub status: String,
    pub product_id: Option<String>,
    pub variants: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApplyOutcome {
    pub created: i64,
    pub updated: i64,
    pub skipped: i64,
    pub failed: i64,
    pub items: Vec<ImportItemResult>,
}

pub async fn apply(
    state: &AppState,
    store: &Store,
    provider: &str,
    products: &[ImportedProduct],
    policy: ConflictPolicy,
) -> Result<ApplyOutcome, AppError> {
    let mut outcome = ApplyOutcome {
        created: 0,
        updated: 0,
        skipped: 0,
        failed: 0,
        items: Vec::with_capacity(products.len()),
    };
    for product in products {
        match apply_one(state, store, provider, product, policy).await {
            Ok((status, product_id)) => {
                match status.as_str() {
                    "created" => outcome.created += 1,
                    "updated" => outcome.updated += 1,
                    _ => outcome.skipped += 1,
                }
                outcome.items.push(ImportItemResult {
                    name: product.name.clone(),
                    external_id: product.external_id.clone(),
                    status,
                    product_id,
                    variants: product.variants.len(),
                    error: None,
                });
            }
            Err(error) => {
                outcome.failed += 1;
                outcome.items.push(ImportItemResult {
                    name: product.name.clone(),
                    external_id: product.external_id.clone(),
                    status: "failed".into(),
                    product_id: None,
                    variants: product.variants.len(),
                    error: Some(error.public_message()),
                });
            }
        }
    }
    Ok(outcome)
}

async fn apply_one(
    state: &AppState,
    store: &Store,
    provider: &str,
    product: &ImportedProduct,
    policy: ConflictPolicy,
) -> Result<(String, Option<String>), AppError> {
    if product.name.trim().len() < 2 || product.name.len() > 120 {
        return Err(AppError::validation("Imported product name is invalid."));
    }
    if product.variants.is_empty() {
        return Err(AppError::validation("Imported product has no variants."));
    }
    if product.variants.len() > MAX_VARIANTS_PER_PRODUCT {
        return Err(AppError::validation("Too many variants on one product."));
    }
    for variant in &product.variants {
        if !(0..=100_000_000).contains(&variant.price_cents) {
            return Err(AppError::validation("Imported price is out of range."));
        }
        if variant.name.trim().is_empty() {
            return Err(AppError::validation("Imported variant name is empty."));
        }
    }
    let existing: Option<(String, String)> = sqlx::query_as(
        "SELECT id, slug FROM products WHERE store_id = ? AND external_source = ? AND external_id = ?",
    )
    .bind(&store.id)
    .bind(provider)
    .bind(&product.external_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "checking imported product"))?;

    let now = db::now();
    if let Some((id, _slug)) = existing {
        if policy == ConflictPolicy::Skip {
            return Ok(("skipped".into(), Some(id)));
        }
        sqlx::query(
            "UPDATE products SET name = ?, description = ?, image_url = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&product.name)
        .bind(&product.description)
        .bind(&product.image_url)
        .bind(&now)
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "updating imported product"))?;
        // Update variants by name, add missing ones, never delete: existing
        // order items reference variant ids.
        for (index, variant) in product.variants.iter().enumerate() {
            let existing_variant: Option<String> = sqlx::query_scalar(
                "SELECT id FROM product_variants WHERE product_id = ? AND name = ? LIMIT 1",
            )
            .bind(&id)
            .bind(&variant.name)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading imported variant"))?;
            if let Some(variant_id) = existing_variant {
                sqlx::query(
                    "UPDATE product_variants SET price_cents = ?, stock = ?, sku = COALESCE(?, sku) WHERE id = ?",
                )
                .bind(variant.price_cents)
                .bind(variant.stock)
                .bind(&variant.sku)
                .bind(&variant_id)
                .execute(&state.db)
                .await
                .map_err(|e| AppError::from_db(e, "updating imported variant"))?;
            } else {
                insert_variant(state, &id, store, variant, index as i64).await?;
            }
        }
        return Ok(("updated".into(), Some(id)));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let slug = unique_product_slug(&state.db, &store.id, &product.name).await;
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|e| AppError::from_db(e, "starting import transaction"))?;
    sqlx::query(
        "INSERT INTO products
         (id, store_id, name, slug, description, status, image_url, external_source, external_id,
          featured, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, 'draft', ?, ?, ?, 0, ?, ?)",
    )
    .bind(&id)
    .bind(&store.id)
    .bind(&product.name)
    .bind(&slug)
    .bind(&product.description)
    .bind(&product.image_url)
    .bind(provider)
    .bind(&product.external_id)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await
    .map_err(|e| AppError::from_db(e, "creating imported product"))?;
    for (index, variant) in product.variants.iter().enumerate() {
        let variant_id = uuid::Uuid::new_v4().to_string();
        // Imported products start as drafts; static delivery is used because
        // the remote provider owns fulfillment. The merchant can switch the
        // delivery type after importing.
        let static_content = format!(
            "Imported from {provider}. Configure delivery for this variant in CloudWare."
        );
        sqlx::query(
            "INSERT INTO product_variants
             (id, product_id, name, sku, price_cents, currency, stock, delivery_type, static_content,
              max_downloads, download_expiry_hours, sort_order, active, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'static', ?, 5, 72, ?, 1, ?)",
        )
        .bind(&variant_id)
        .bind(&id)
        .bind(&variant.name)
        .bind(&variant.sku)
        .bind(variant.price_cents)
        .bind(&store.currency)
        .bind(variant.stock)
        .bind(&static_content)
        .bind(index as i64)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::from_db(e, "creating imported variant"))?;
    }
    tx.commit()
        .await
        .map_err(|e| AppError::from_db(e, "committing imported product"))?;
    Ok(("created".into(), Some(id)))
}

async fn insert_variant(
    state: &AppState,
    product_id: &str,
    store: &Store,
    variant: &ImportedVariant,
    sort_order: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO product_variants
         (id, product_id, name, sku, price_cents, currency, stock, delivery_type, static_content,
          max_downloads, download_expiry_hours, sort_order, active, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 'static', ?, 5, 72, ?, 1, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(product_id)
    .bind(&variant.name)
    .bind(&variant.sku)
    .bind(variant.price_cents)
    .bind(&store.currency)
    .bind(variant.stock)
    .bind("Imported variant. Configure delivery in CloudWare.")
    .bind(sort_order)
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "creating imported variant"))?;
    Ok(())
}

/// Persist an import job for history and audit. Reports never contain API keys.
pub async fn record_job(
    state: &AppState,
    store_id: &str,
    provider: &str,
    mode: &str,
    policy: ConflictPolicy,
    products_seen: i64,
    outcome: Option<&ApplyOutcome>,
    report: Value,
    status: &str,
) -> Result<String, AppError> {
    let id = uuid::Uuid::new_v4().to_string();
    let (created, updated, skipped, failed) = outcome
        .map(|value| {
            (
                value.created,
                value.updated,
                value.skipped,
                value.failed,
            )
        })
        .unwrap_or((0, 0, 0, 0));
    sqlx::query(
        "INSERT INTO import_jobs
         (id, store_id, provider, mode, status, conflict_policy, products_seen, created, updated,
          skipped, failed, report_json, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(store_id)
    .bind(provider)
    .bind(mode)
    .bind(status)
    .bind(policy.as_str())
    .bind(products_seen)
    .bind(created)
    .bind(updated)
    .bind(skipped)
    .bind(failed)
    .bind(report.to_string())
    .bind(db::now())
    .execute(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "recording import job"))?;
    Ok(id)
}

/// Lightweight connection check: fetch only the first page and count items.
pub async fn test_provider(
    state: &AppState,
    provider: &str,
    api_key: &str,
    shop_id: Option<&str>,
) -> Result<usize, AppError> {
    match parse_provider(provider)? {
        "sellauth" => {
            let shop = shop_id
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| AppError::validation("SellAuth requires the numeric shop ID."))?;
            if !shop.chars().all(|c| c.is_ascii_digit()) {
                return Err(AppError::validation(
                    "SellAuth shop ID must be numeric.",
                ));
            }
            let url = format!(
                "https://api.sellauth.com/v1/shops/{shop}/products?page=1"
            );
            let body = provider_get(state, &url, api_key, "SellAuth").await?;
            Ok(body
                .get("data")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0))
        }
        "sellix" => {
            let body = provider_get(
                state,
                "https://dev.sellix.io/v1/products?page=1",
                api_key,
                "Sellix",
            )
            .await?;
            Ok(body
                .pointer("/data/products")
                .and_then(Value::as_array)
                .or_else(|| body.get("data").and_then(Value::as_array))
                .map(Vec::len)
                .unwrap_or(0))
        }
        _ => Err(AppError::validation(
            "Connection tests are available for SellAuth and Sellix.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_sellauth_shape() {
        let payload = json!({
            "data": [{
                "id": 42,
                "name": "Nova Suite",
                "description": "A suite",
                "images": [{"url": "https://cdn.example.com/a.png"}],
                "variants": [
                    {"name": "Monthly", "price": 9.99, "stock": -1, "sku": "NOVA-M"},
                    {"name": "Yearly", "price": "99.90", "stock": 10}
                ]
            }]
        });
        let products = normalize_payload(&payload, "sellauth").unwrap();
        assert_eq!(products.len(), 1);
        assert_eq!(products[0].external_id, "42");
        assert_eq!(products[0].variants[0].price_cents, 999);
        assert_eq!(products[0].variants[0].stock, None);
        assert_eq!(products[0].variants[1].price_cents, 9990);
        assert_eq!(products[0].variants[1].stock, Some(10));
        assert_eq!(
            products[0].image_url.as_deref(),
            Some("https://cdn.example.com/a.png")
        );
    }

    #[test]
    fn normalizes_sellix_shape_and_product_price() {
        let payload = json!({
            "data": {
                "products": [{
                    "uniqid": "abc",
                    "title": "Template",
                    "price": "12.50",
                    "stock": 3,
                    "image_url": "https://cdn.example.com/t.jpg"
                }]
            }
        });
        let products = normalize_payload(&payload, "sellix").unwrap();
        assert_eq!(products[0].name, "Template");
        assert_eq!(products[0].variants[0].name, "Default");
        assert_eq!(products[0].variants[0].price_cents, 1250);
        assert_eq!(products[0].variants[0].stock, Some(3));
    }

    #[test]
    fn csv_parser_handles_quotes() {
        let csv = "\u{feff}name,price,description,stock\n\"Suite, Pro\",19.99,\"A \"\"great\"\" tool\",5\nBasic,9.5,,unlimited\n";
        let products = parse_csv(csv).unwrap();
        assert_eq!(products.len(), 2);
        assert_eq!(products[0].name, "Suite, Pro");
        assert_eq!(products[0].variants[0].price_cents, 1999);
        assert_eq!(products[0].description, "A \"great\" tool");
        assert_eq!(products[0].variants[0].stock, Some(5));
        assert_eq!(products[1].variants[0].stock, None);
    }

    #[test]
    fn rejects_empty_payloads() {
        assert!(normalize_payload(&json!({"data": []}), "json").is_err());
        assert!(parse_csv("name,price").is_err());
    }

    #[test]
    fn stats_are_stable() {
        let products = vec![ImportedProduct {
            external_id: "1".into(),
            name: "A".into(),
            description: String::new(),
            image_url: None,
            variants: vec![
                ImportedVariant {
                    name: "One".into(),
                    price_cents: 100,
                    stock: Some(2),
                    sku: None,
                },
                ImportedVariant {
                    name: "Two".into(),
                    price_cents: 300,
                    stock: None,
                    sku: None,
                },
            ],
            warning: None,
        }];
        let stats = stats(&products);
        assert_eq!(stats.products, 1);
        assert_eq!(stats.variants, 2);
        assert_eq!(stats.min_price_cents, 100);
        assert_eq!(stats.max_price_cents, 300);
        assert_eq!(stats.total_stock, 2);
        assert_eq!(stats.unlimited_variants, 1);
    }
}
