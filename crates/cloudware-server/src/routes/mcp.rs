//! Model Context Protocol server (Streamable HTTP, stateless JSON-RPC 2.0).
//!
//! Agents authenticate with a CloudWare API key. Every tool is scoped exactly
//! like the REST API: the key is pinned to one store and carries explicit
//! scopes. MCP is a first-class surface, not a wrapper around the dashboard.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};
use sqlx::Row;

use crate::auth::{authorize_store, Actor, Auth, AuthContext};
use crate::crypto::generate_license_key;
use crate::db;
use crate::error::AppError;
use crate::models::{Order, Product, Store};
use crate::routes::orders::{delivery_value, public_order_fields};
use crate::services::{analytics, fulfillment, importer, licensing, readiness, webhooks};
use crate::state::AppState;
use crate::theme::{self, Theme};
use crate::util::{normalize_email, valid_email, valid_http_url};

const PROTOCOL_VERSION: &str = "2025-06-18";
const SERVER_NAME: &str = "cloudware";

pub async fn mcp_get() -> Json<Value> {
    Json(json!({
        "name": SERVER_NAME,
        "transport": "streamable-http",
        "protocolVersion": PROTOCOL_VERSION,
        "authentication": "Authorization: Bearer cw_...",
        "hint": "POST JSON-RPC 2.0 requests here (initialize, tools/list, tools/call)."
    }))
}

pub async fn mcp_post(
    State(state): State<AppState>,
    Auth(auth): Auth,
    Json(payload): Json<Value>,
) -> Response {
    let key = match &auth.actor {
        Actor::ApiKey(key) => key.clone(),
        Actor::User(_) => {
            return rpc_error_response(
                Value::Null,
                -32001,
                "MCP requires an API key. Create one in Developers → API keys.",
            )
        }
    };
    if payload.is_array() {
        let mut responses = Vec::new();
        for item in payload.as_array().cloned().unwrap_or_default() {
            if let Some(response) = handle_one(&state, &auth, &key.store_id, item).await {
                responses.push(response);
            }
        }
        if responses.is_empty() {
            return StatusCode::ACCEPTED.into_response();
        }
        return (StatusCode::OK, Json(Value::Array(responses))).into_response();
    }
    match handle_one(&state, &auth, &key.store_id, payload).await {
        Some(response) => (StatusCode::OK, Json(response)).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn handle_one(
    state: &AppState,
    auth: &AuthContext,
    store_id: &str,
    request: Value,
) -> Option<Value> {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let is_notification = !request.get("id").is_some();
    let method = request
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let params = request.get("params").cloned().unwrap_or(json!({}));

    if is_notification {
        // notifications/initialized and notifications/cancelled need no reply.
        return None;
    }

    let result: Result<Value, String> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or(PROTOCOL_VERSION),
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "listChanged": false },
                "prompts": { "listChanged": false }
            },
            "serverInfo": {
                "name": SERVER_NAME,
                "title": "CloudWare",
                "version": crate::VERSION
            },
            "instructions": "CloudWare exposes this store's catalog, orders, licensing, coupons and analytics. Destructive tools (refunds, license revocation, HWID resets) act immediately and are audited. Prefer read tools before writing. Amounts are integer minor units (cents)."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or_default();
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            match call_tool(state, auth, store_id, name, &arguments).await {
                Ok(value) => Ok(json!({
                    "content": [{ "type": "text", "text": pretty(&value) }],
                    "structuredContent": value,
                    "isError": false
                })),
                Err(error) => Ok(json!({
                    "content": [{ "type": "text", "text": tool_error_text(&error) }],
                    "isError": true
                })),
            }
        }
        "resources/list" => Ok(json!({
            "resources": [
                {
                    "uri": "cloudware://docs/api",
                    "name": "CloudWare REST & licensing API",
                    "mimeType": "text/markdown"
                },
                {
                    "uri": "cloudware://docs/mcp",
                    "name": "CloudWare MCP tools guide",
                    "mimeType": "text/markdown"
                },
                {
                    "uri": "cloudware://docs/theme",
                    "name": "Theme Studio token reference",
                    "mimeType": "text/markdown"
                },
                {
                    "uri": "cloudware://docs/import",
                    "name": "Catalog import guide",
                    "mimeType": "text/markdown"
                }
            ]
        })),
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or_default();
            let text = match uri {
                "cloudware://docs/api" => API_DOC,
                "cloudware://docs/mcp" => MCP_DOC,
                "cloudware://docs/theme" => THEME_DOC,
                "cloudware://docs/import" => IMPORT_DOC,
                _ => {
                    return Some(rpc_error(id, -32602, "Unknown resource URI."));
                }
            };
            Ok(json!({
                "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": text }]
            }))
        }
        "prompts/list" => Ok(json!({ "prompts": prompt_definitions() })),
        "prompts/get" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
            let focus = params
                .pointer("/arguments/focus")
                .and_then(Value::as_str)
                .unwrap_or("the whole storefront");
            let prompt = match name {
                "store_launch_audit" => format!(
                    "Audit this CloudWare store before launch. Focus: {focus}.\n\n1. Call cloudware_launch_audit and use its required checks and score as the baseline.\n2. Call cloudware_store_overview and summarize orders, customers and licenses.\n3. Call cloudware_list_products and cloudware_get_theme to verify catalog and branding details.\n4. List the five highest-impact fixes, then apply only the safe ones you were asked to apply."
                ),
                "catalog_import_brief" => format!(
                    "Prepare a catalog import for {focus}. Use cloudware_preview_import with provider `json` and a normalized products payload first. Report product count, price range, unlimited stock and warnings. Do not apply until the preview is clean, then call cloudware_apply_import with conflict_policy `skip`."
                ),
                "theme_brief" => format!(
                    "Design a storefront theme for {focus}. Propose a preset, two accent colors, a font pairing and a radius. Keep body text contrast above 4.5:1. Apply it with cloudware_update_theme and keep custom CSS under 8 KB. Summarize the changes in French."
                ),
                "license_ops_review" => format!(
                    "Review licensing operations for {focus}. List applications and licenses, find paused or expired licenses with recent sessions, and propose HWID resets only where device limits are actually reached. Every mutation must be justified."
                ),
                _ => return Some(rpc_error(id, -32602, "Unknown prompt.")),
            };
            Ok(json!({
                "description": "CloudWare operator prompt",
                "messages": [{
                    "role": "user",
                    "content": { "type": "text", "text": prompt }
                }]
            }))
        }
        "completion/complete" => Ok(json!({ "completion": { "values": [], "total": 0, "hasMore": false } })),
        other => return Some(rpc_error(id, -32601, &format!("Method not found: {other}"))),
    };

    Some(match result {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(error) => rpc_error(id, -32603, &error),
    })
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

fn tool_error_text(error: &AppError) -> String {
    match error {
        AppError::BadRequest { code, message } => format!("{message} ({code})"),
        other => other.to_string(),
    }
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn rpc_error_response(id: Value, code: i64, message: &str) -> Response {
    (StatusCode::OK, Json(rpc_error(id, code, message))).into_response()
}

fn tool(
    name: &str,
    title: &str,
    description: &str,
    scope: &str,
    schema: Value,
    read_only: bool,
) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": { "type": "object", "additionalProperties": false, "properties": schema },
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": false,
            "idempotentHint": read_only,
            "openWorldHint": false,
            "scope": scope
        }
    })
}

fn tool_definitions() -> Vec<Value> {
    vec![
        tool(
            "cloudware_store_overview",
            "Store overview",
            "Revenue, order count, customers, conversion, active licenses and top products.",
            "analytics:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_list_products",
            "List products",
            "List products and variants with stock, delivery type and licensing application.",
            "products:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_get_product",
            "Get product",
            "Get one product by id or slug, including variants.",
            "products:read",
            json!({
                "product_id": { "type": "string", "description": "Product UUID or slug" }
            }),
            true,
        ),
        tool(
            "cloudware_create_product",
            "Create product",
            "Create a simple product with one variant. For full variant control use the REST API.",
            "products:write",
            json!({
                "name": { "type": "string" },
                "description": { "type": "string" },
                "price_cents": { "type": "integer", "minimum": 0 },
                "variant_name": { "type": "string" },
                "delivery_type": { "type": "string", "enum": ["static", "license_keys", "generated_license", "file", "dynamic"] },
                "static_content": { "type": "string" },
                "license_app_id": { "type": "string" },
                "dynamic_url": { "type": "string" },
                "file_id": { "type": "string" }
            }),
            false,
        ),
        tool(
            "cloudware_list_orders",
            "List orders",
            "List recent orders, optionally filtered by status.",
            "orders:read",
            json!({
                "status": { "type": "string", "enum": ["pending", "fulfilled", "refunded", "cancelled", "failed"] },
                "limit": { "type": "integer", "minimum": 1, "maximum": 100 }
            }),
            true,
        ),
        tool(
            "cloudware_get_order",
            "Get order",
            "Get an order with its items and delivered content (license keys, download links).",
            "orders:read",
            json!({ "order_id": { "type": "string" } }),
            true,
        ),
        tool(
            "cloudware_refund_order",
            "Refund order",
            "Refund a fulfilled order, revoke its software licenses and delivery links, and fire webhooks. This does not call the payment processor: issue the Stripe refund separately.",
            "orders:write",
            json!({ "order_id": { "type": "string" } }),
            false,
        ),
        tool(
            "cloudware_list_licenses",
            "List licenses",
            "List software licenses with app, status, plan and expiry.",
            "licenses:read",
            json!({
                "app_id": { "type": "string" },
                "status": { "type": "string", "enum": ["inactive", "active", "paused", "banned", "expired", "revoked"] },
                "q": { "type": "string" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
            }),
            true,
        ),
        tool(
            "cloudware_generate_licenses",
            "Generate licenses",
            "Generate license keys for an application. Keys start counting at first activation.",
            "licenses:write",
            json!({
                "app_id": { "type": "string" },
                "count": { "type": "integer", "minimum": 1, "maximum": 100 },
                "license_type": { "type": "string", "enum": ["hours", "days", "weeks", "months", "lifetime"] },
                "duration": { "type": "integer", "minimum": 1 },
                "max_devices": { "type": "integer", "minimum": 1 },
                "note": { "type": "string" },
                "customer_email": { "type": "string" }
            }),
            false,
        ),
        tool(
            "cloudware_set_license_status",
            "Set license status",
            "Activate, pause, ban or revoke a license. Pausing and revoking kill live sessions.",
            "licenses:write",
            json!({
                "license_id": { "type": "string" },
                "status": { "type": "string", "enum": ["active", "paused", "banned", "revoked"] }
            }),
            false,
        ),
        tool(
            "cloudware_reset_hwid",
            "Reset HWID",
            "Remove all device bindings for a license and revoke its sessions so the customer can activate on a new machine.",
            "licenses:write",
            json!({ "license_id": { "type": "string" } }),
            false,
        ),
        tool(
            "cloudware_verify_license",
            "Verify license",
            "Check a license key's validity, expiry and device usage without revealing the key.",
            "licenses:read",
            json!({
                "app_id": { "type": "string" },
                "license_key": { "type": "string" }
            }),
            true,
        ),
        tool(
            "cloudware_list_applications",
            "List applications",
            "List licensing applications, license counts and live sessions.",
            "licenses:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_list_coupons",
            "List coupons",
            "List coupons and their usage.",
            "products:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_create_coupon",
            "Create coupon",
            "Create a percentage or fixed-amount coupon.",
            "products:write",
            json!({
                "code": { "type": "string" },
                "discount_type": { "type": "string", "enum": ["percent", "fixed"] },
                "amount": { "type": "integer", "minimum": 1 },
                "min_order_cents": { "type": "integer", "minimum": 0 },
                "max_uses": { "type": "integer", "minimum": 1 },
                "expires_at": { "type": "string", "description": "RFC3339 timestamp" }
            }),
            false,
        ),
        tool(
            "cloudware_analytics",
            "Analytics",
            "Daily revenue/order series and top products for the last N days.",
            "analytics:read",
            json!({ "days": { "type": "integer", "minimum": 1, "maximum": 365 } }),
            true,
        ),
        tool(
            "cloudware_list_customers",
            "List customers",
            "Aggregated customers by email with order count and lifetime spend.",
            "orders:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_get_theme",
            "Get store theme",
            "Read the storefront theme tokens, custom CSS and the preset catalog.",
            "store:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_get_store",
            "Get store",
            "Read non-secret store settings: identity, support, payment availability, readiness flags and public storefront URL.",
            "store:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_launch_audit",
            "Launch audit",
            "Score launch readiness across catalog, delivery, payments, email, branding, domain and checkout protection. Read-only.",
            "store:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_update_theme",
            "Update store theme",
            "Replace the storefront theme. Colors must be hex, fonts and layout values are whitelisted, and custom CSS is sanitized.",
            "store:write",
            json!({
                "theme": { "type": "object", "description": "Full theme document; omitted fields fall back to defaults." },
                "custom_css": { "type": "string", "maxLength": 20000 }
            }),
            false,
        ),
        tool(
            "cloudware_list_integrations",
            "List integrations",
            "List connected SellAuth and Sellix integrations without revealing API keys.",
            "store:read",
            json!({}),
            true,
        ),
        tool(
            "cloudware_preview_import",
            "Preview catalog import",
            "Normalize a SellAuth, Sellix or JSON/CSV catalog without writing anything. Returns products, price range and warnings.",
            "products:read",
            json!({
                "provider": { "type": "string", "enum": ["sellauth", "sellix", "json"] },
                "shop_id": { "type": "string", "description": "SellAuth numeric shop id" },
                "api_key": { "type": "string", "description": "Optional override; saved integration is used otherwise" },
                "payload": { "type": "object", "description": "JSON products array or {products:[...]} for provider json" },
                "csv": { "type": "string", "description": "CSV with name, price, description, stock, sku, image columns" },
                "conflict_policy": { "type": "string", "enum": ["skip", "update"] }
            }),
            true,
        ),
        tool(
            "cloudware_apply_import",
            "Apply catalog import",
            "Create draft products from a normalized import. Imported products use static delivery until configured. Re-imports are idempotent by external id.",
            "products:write",
            json!({
                "provider": { "type": "string", "enum": ["sellauth", "sellix", "json"] },
                "shop_id": { "type": "string" },
                "api_key": { "type": "string" },
                "payload": { "type": "object" },
                "csv": { "type": "string" },
                "products": { "type": "array", "description": "Normalized products returned by cloudware_preview_import" },
                "conflict_policy": { "type": "string", "enum": ["skip", "update"] }
            }),
            false,
        ),
        tool(
            "cloudware_list_imports",
            "List import jobs",
            "Recent catalog import previews and applies with counts and per-item reports.",
            "products:read",
            json!({
                "limit": { "type": "integer", "minimum": 1, "maximum": 100 },
                "job_id": { "type": "string", "description": "Optional job detail" }
            }),
            true,
        ),
    ]
}

fn prompt_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "store_launch_audit",
            "title": "Audit de lancement",
            "description": "Vérifie catalogue, thème, prix et licences avant ouverture.",
            "arguments": [{ "name": "focus", "description": "Zone à auditer", "required": false }]
        }),
        json!({
            "name": "catalog_import_brief",
            "title": "Brief d'import catalogue",
            "description": "Prépare puis applique un import SellAuth/Sellix/JSON.",
            "arguments": [{ "name": "focus", "description": "Source ou boutique", "required": false }]
        }),
        json!({
            "name": "theme_brief",
            "title": "Brief de thème",
            "description": "Conçoit et applique un thème accessible.",
            "arguments": [{ "name": "focus", "description": "Ambiance ou marque", "required": false }]
        }),
        json!({
            "name": "license_ops_review",
            "title": "Revue des licences",
            "description": "Détecte les licences à surveiller et les resets HWID légitimes.",
            "arguments": [{ "name": "focus", "description": "Application concernée", "required": false }]
        }),
    ]
}

fn arg_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn arg_i64(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(|v| v.as_i64())
}

async fn store(state: &AppState, auth: &AuthContext, store_id: &str, scope: &str) -> Result<Store, AppError> {
    authorize_store(state, auth, store_id, scope).await
}

async fn call_tool(
    state: &AppState,
    auth: &AuthContext,
    store_id: &str,
    name: &str,
    args: &Value,
) -> Result<Value, AppError> {
    match name {
        "cloudware_store_overview" => {
            let store = store(state, auth, store_id, "analytics:read").await?;
            let overview = analytics::overview(state, store_id, 30).await?;
            Ok(json!({
                "store": { "id": store.id, "name": store.name, "slug": store.slug, "currency": store.currency },
                "overview": overview,
            }))
        }
        "cloudware_list_products" => {
            store(state, auth, store_id, "products:read").await?;
            let products = sqlx::query_as::<_, Product>(
                "SELECT * FROM products WHERE store_id = ? ORDER BY created_at DESC",
            )
            .bind(store_id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading products"))?;
            let mut values = Vec::new();
            for product in &products {
                values.push(crate::routes::products::product_value(state, product).await?);
            }
            Ok(json!({"products": values}))
        }
        "cloudware_get_product" => {
            store(state, auth, store_id, "products:read").await?;
            let identifier = arg_str(args, "product_id")
                .ok_or_else(|| AppError::validation("`product_id` is required."))?;
            let product = sqlx::query_as::<_, Product>(
                "SELECT * FROM products WHERE store_id = ? AND (id = ? OR slug = ?)",
            )
            .bind(store_id)
            .bind(&identifier)
            .bind(&identifier)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading product"))?
            .ok_or_else(|| AppError::not_found("Product not found."))?;
            crate::routes::products::product_value(state, &product).await
        }
        "cloudware_create_product" => {
            let store = store(state, auth, store_id, "products:write").await?;
            let name = arg_str(args, "name")
                .ok_or_else(|| AppError::validation("`name` is required."))?;
            if name.len() < 2 || name.len() > 120 {
                return Err(AppError::validation("Product name must be 2-120 characters."));
            }
            let price = arg_i64(args, "price_cents")
                .ok_or_else(|| AppError::validation("`price_cents` is required."))?;
            if price < 0 {
                return Err(AppError::validation("Price cannot be negative."));
            }
            let delivery_type = arg_str(args, "delivery_type").unwrap_or_else(|| "static".into());
            if !matches!(
                delivery_type.as_str(),
                "static" | "license_keys" | "generated_license" | "file" | "dynamic"
            ) {
                return Err(AppError::validation("Invalid delivery type."));
            }
            let static_content = arg_str(args, "static_content");
            if delivery_type == "static" && static_content.is_none() {
                return Err(AppError::validation("`static_content` is required for static delivery."));
            }
            let license_app_id = arg_str(args, "license_app_id");
            if delivery_type == "generated_license" && license_app_id.is_none() {
                return Err(AppError::validation("`license_app_id` is required for generated licenses."));
            }
            if let Some(app_id) = &license_app_id {
                let exists: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM applications WHERE id = ? AND store_id = ?",
                )
                .bind(app_id)
                .bind(store_id)
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);
                if exists == 0 {
                    return Err(AppError::validation("Licensing application not found in this store."));
                }
            }
            let dynamic_url = arg_str(args, "dynamic_url");
            if delivery_type == "dynamic" && !dynamic_url.as_deref().is_some_and(valid_http_url) {
                return Err(AppError::validation("`dynamic_url` must be http(s)."));
            }
            let file_id = arg_str(args, "file_id");
            if delivery_type == "file" {
                let file = file_id.as_ref().ok_or_else(|| AppError::validation("`file_id` is required."))?;
                let exists: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM product_files WHERE id = ? AND store_id = ?",
                )
                .bind(file)
                .bind(store_id)
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);
                if exists == 0 {
                    return Err(AppError::validation("File not found in this store."));
                }
            }
            let variant_name = arg_str(args, "variant_name").unwrap_or_else(|| "Default".into());
            let product_id = uuid::Uuid::new_v4().to_string();
            let variant_id = uuid::Uuid::new_v4().to_string();
            let slug = crate::util::unique_product_slug(&state.db, store_id, &name).await;
            let now = db::now();
            let mut tx = state
                .db
                .begin()
                .await
                .map_err(|e| AppError::from_db(e, "starting transaction"))?;
            sqlx::query(
                "INSERT INTO products (id, store_id, name, slug, description, status, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, 'active', ?, ?)",
            )
            .bind(&product_id)
            .bind(store_id)
            .bind(&name)
            .bind(&slug)
            .bind(arg_str(args, "description").unwrap_or_default())
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::from_db(e, "creating product"))?;
            sqlx::query(
                "INSERT INTO product_variants
                 (id, product_id, name, price_cents, currency, stock, delivery_type, static_content,
                  file_id, license_app_id, dynamic_url, max_downloads, download_expiry_hours, sort_order, active, created_at)
                 VALUES (?, ?, ?, ?, ?, NULL, ?, ?, ?, ?, ?, 5, 72, 0, 1, ?)",
            )
            .bind(&variant_id)
            .bind(&product_id)
            .bind(&variant_name)
            .bind(price)
            .bind(&store.currency)
            .bind(&delivery_type)
            .bind(&static_content)
            .bind(&file_id)
            .bind(&license_app_id)
            .bind(&dynamic_url)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::from_db(e, "creating variant"))?;
            tx.commit()
                .await
                .map_err(|e| AppError::from_db(e, "committing product"))?;
            webhooks::enqueue_event(
                state,
                store_id,
                "product.created",
                json!({"product_id": product_id, "name": name, "source": "mcp"}),
            )
            .await;
            db::audit(
                &state.db,
                Some(store_id),
                auth.actor_type(),
                auth.actor_id(),
                "product.created",
                Some(&product_id),
                json!({"name": name, "source": "mcp"}),
                None,
            )
            .await;
            let product = sqlx::query_as::<_, Product>("SELECT * FROM products WHERE id = ?")
                .bind(&product_id)
                .fetch_one(&state.db)
                .await
                .map_err(|e| AppError::from_db(e, "loading product"))?;
            crate::routes::products::product_value(state, &product).await
        }
        "cloudware_list_orders" => {
            store(state, auth, store_id, "orders:read").await?;
            let status = arg_str(args, "status").unwrap_or_default();
            let limit = arg_i64(args, "limit").unwrap_or(25).clamp(1, 100);
            let orders = sqlx::query_as::<_, Order>(
                "SELECT * FROM orders WHERE store_id = ? AND (? = '' OR status = ?)
                 ORDER BY created_at DESC LIMIT ?",
            )
            .bind(store_id)
            .bind(&status)
            .bind(&status)
            .bind(limit)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading orders"))?;
            Ok(json!({
                "orders": orders.iter().map(public_order_fields).collect::<Vec<_>>()
            }))
        }
        "cloudware_get_order" => {
            store(state, auth, store_id, "orders:read").await?;
            let order_id = arg_str(args, "order_id")
                .ok_or_else(|| AppError::validation("`order_id` is required."))?;
            let order = sqlx::query_as::<_, Order>(
                "SELECT * FROM orders WHERE id = ? AND store_id = ?",
            )
            .bind(&order_id)
            .bind(store_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading order"))?
            .ok_or_else(|| AppError::not_found("Order not found."))?;
            let items = fulfillment::order_items(&state.db, &order.id).await?;
            let deliveries = fulfillment::order_deliveries(&state.db, &order.id).await?;
            Ok(json!({
                "order": public_order_fields(&order),
                "items": items,
                "deliveries": deliveries.iter().map(|d| delivery_value(state, d)).collect::<Vec<_>>(),
            }))
        }
        "cloudware_refund_order" => {
            store(state, auth, store_id, "orders:write").await?;
            let order_id = arg_str(args, "order_id")
                .ok_or_else(|| AppError::validation("`order_id` is required."))?;
            let exists: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE id = ? AND store_id = ?")
                    .bind(&order_id)
                    .bind(store_id)
                    .fetch_one(&state.db)
                    .await
                    .unwrap_or(0);
            if exists == 0 {
                return Err(AppError::not_found("Order not found."));
            }
            let order = fulfillment::refund_order(state, &order_id).await?;
            db::audit(
                &state.db,
                Some(store_id),
                auth.actor_type(),
                auth.actor_id(),
                "order.refunded",
                Some(&order.number),
                json!({"source": "mcp"}),
                None,
            )
            .await;
            Ok(json!({
                "order": public_order_fields(&order),
                "note": "Access revoked. Issue the processor-side refund separately if needed."
            }))
        }
        "cloudware_list_licenses" => {
            store(state, auth, store_id, "licenses:read").await?;
            let app_id = arg_str(args, "app_id").unwrap_or_default();
            let status = arg_str(args, "status").unwrap_or_default();
            let query = arg_str(args, "q").unwrap_or_default();
            let limit = arg_i64(args, "limit").unwrap_or(50).clamp(1, 200);
            let rows = sqlx::query(
                "SELECT l.id, l.app_id, a.name AS app_name, l.key_masked, l.status, l.license_type,
                        l.duration_hours, l.max_devices, l.note, l.customer_email, l.plan,
                        l.features, l.activated_at, l.expires_at, l.created_at
                 FROM app_licenses l JOIN applications a ON a.id = l.app_id
                 WHERE a.store_id = ? AND (? = '' OR l.app_id = ?) AND (? = '' OR l.status = ?)
                   AND (? = '' OR l.key_masked LIKE '%' || ? || '%' OR l.note LIKE '%' || ? || '%')
                 ORDER BY l.created_at DESC LIMIT ?",
            )
            .bind(store_id)
            .bind(&app_id)
            .bind(&app_id)
            .bind(&status)
            .bind(&status)
            .bind(&query)
            .bind(&query)
            .bind(&query)
            .bind(limit)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading licenses"))?;
            use sqlx::Row;
            let licenses: Vec<Value> = rows
                .into_iter()
                .map(|row| {
                    json!({
                        "id": row.get::<String, _>("id"),
                        "app_id": row.get::<String, _>("app_id"),
                        "app_name": row.get::<String, _>("app_name"),
                        "key_masked": row.get::<String, _>("key_masked"),
                        "status": row.get::<String, _>("status"),
                        "license_type": row.get::<String, _>("license_type"),
                        "duration_hours": row.get::<Option<i64>, _>("duration_hours"),
                        "max_devices": row.get::<i64, _>("max_devices"),
                        "note": row.get::<String, _>("note"),
                        "customer_email": row.get::<Option<String>, _>("customer_email"),
                        "plan": row.get::<String, _>("plan"),
                        "features": serde_json::from_str::<Value>(&row.get::<String, _>("features")).unwrap_or(json!([])),
                        "activated_at": row.get::<Option<String>, _>("activated_at"),
                        "expires_at": row.get::<Option<String>, _>("expires_at"),
                        "created_at": row.get::<String, _>("created_at"),
                    })
                })
                .collect();
            Ok(json!({"licenses": licenses}))
        }
        "cloudware_generate_licenses" => {
            let store = store(state, auth, store_id, "licenses:write").await?;
            let app_id = arg_str(args, "app_id")
                .ok_or_else(|| AppError::validation("`app_id` is required."))?;
            let app = sqlx::query_as::<_, crate::models::Application>(
                "SELECT * FROM applications WHERE id = ? AND store_id = ?",
            )
            .bind(&app_id)
            .bind(store_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading app"))?
            .ok_or_else(|| AppError::not_found("Application not found."))?;
            let count = arg_i64(args, "count").unwrap_or(1).clamp(1, 100);
            let license_type = arg_str(args, "license_type").unwrap_or_else(|| "days".into());
            let duration = arg_i64(args, "duration");
            let hours = licensing::duration_hours(&license_type, duration)?;
            let max_devices = arg_i64(args, "max_devices").unwrap_or(1).clamp(1, 100);
            let note = arg_str(args, "note").unwrap_or_default();
            let customer_email = arg_str(args, "customer_email").map(|e| normalize_email(&e));
            if let Some(email) = &customer_email {
                if !valid_email(email) {
                    return Err(AppError::validation("Customer email is invalid."));
                }
            }
            let mut keys = Vec::new();
            for _ in 0..count {
                let key = generate_license_key();
                let license = licensing::insert_license(
                    &state.db,
                    &state.vault,
                    licensing::NewLicense {
                        app_id: app.id.clone(),
                        key: key.clone(),
                        license_type: license_type.clone(),
                        duration_hours: hours,
                        max_devices,
                        note: note.clone(),
                        customer_email: customer_email.clone(),
                        order_id: None,
                        plan: "default".into(),
                        features: vec![],
                        status: "inactive".into(),
                    },
                )
                .await?;
                keys.push(json!({
                    "license_id": license.id,
                    "key": key,
                    "key_masked": license.key_masked,
                }));
            }
            webhooks::enqueue_event(
                state,
                &store.id,
                "license.created",
                json!({"app_id": app.id, "count": count, "source": "mcp"}),
            )
            .await;
            db::audit(
                &state.db,
                Some(store_id),
                auth.actor_type(),
                auth.actor_id(),
                "license.generated",
                Some(&app.id),
                json!({"count": count, "source": "mcp"}),
                None,
            )
            .await;
            Ok(json!({"keys": keys}))
        }
        "cloudware_set_license_status" => {
            store(state, auth, store_id, "licenses:write").await?;
            let license_id = arg_str(args, "license_id")
                .ok_or_else(|| AppError::validation("`license_id` is required."))?;
            let status = arg_str(args, "status")
                .ok_or_else(|| AppError::validation("`status` is required."))?;
            if !matches!(status.as_str(), "active" | "paused" | "banned" | "revoked") {
                return Err(AppError::validation("Invalid license status."));
            }
            let license = sqlx::query_as::<_, crate::models::AppLicense>(
                "SELECT l.* FROM app_licenses l JOIN applications a ON a.id = l.app_id
                 WHERE l.id = ? AND a.store_id = ?",
            )
            .bind(&license_id)
            .bind(store_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading license"))?
            .ok_or_else(|| AppError::not_found("License not found."))?;
            let revoked_at = if matches!(status.as_str(), "banned" | "revoked") {
                Some(db::now())
            } else {
                None
            };
            sqlx::query("UPDATE app_licenses SET status = ?, revoked_at = ?, updated_at = ? WHERE id = ?")
                .bind(&status)
                .bind(&revoked_at)
                .bind(db::now())
                .bind(&license.id)
                .execute(&state.db)
                .await
                .map_err(|e| AppError::from_db(e, "updating license"))?;
            if status != "active" {
                licensing::revoke_sessions(&state.db, &license.id).await;
            }
            if matches!(status.as_str(), "banned" | "revoked") {
                webhooks::enqueue_event(
                    state,
                    store_id,
                    "license.revoked",
                    json!({"license_id": license.id, "status": status, "source": "mcp"}),
                )
                .await;
            }
            db::audit(
                &state.db,
                Some(store_id),
                auth.actor_type(),
                auth.actor_id(),
                "license.status_changed",
                Some(&license.id),
                json!({"status": status, "source": "mcp"}),
                None,
            )
            .await;
            Ok(json!({"license_id": license.id, "status": status}))
        }
        "cloudware_reset_hwid" => {
            store(state, auth, store_id, "licenses:write").await?;
            let license_id = arg_str(args, "license_id")
                .ok_or_else(|| AppError::validation("`license_id` is required."))?;
            let belongs: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM app_licenses l JOIN applications a ON a.id = l.app_id
                 WHERE l.id = ? AND a.store_id = ?",
            )
            .bind(&license_id)
            .bind(store_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(0);
            if belongs == 0 {
                return Err(AppError::not_found("License not found."));
            }
            let removed = licensing::reset_hwid(
                &state.db,
                &license_id,
                None,
                &format!("{}:{}", auth.actor_type(), auth.actor_id()),
            )
            .await?;
            webhooks::enqueue_event(
                state,
                store_id,
                "license.hwid_reset",
                json!({"license_id": license_id, "devices_removed": removed, "source": "mcp"}),
            )
            .await;
            db::audit(
                &state.db,
                Some(store_id),
                auth.actor_type(),
                auth.actor_id(),
                "license.hwid_reset",
                Some(&license_id),
                json!({"source": "mcp"}),
                None,
            )
            .await;
            Ok(json!({"license_id": license_id, "devices_removed": removed}))
        }
        "cloudware_verify_license" => {
            store(state, auth, store_id, "licenses:read").await?;
            let app_id = arg_str(args, "app_id")
                .ok_or_else(|| AppError::validation("`app_id` is required."))?;
            let key = arg_str(args, "license_key")
                .ok_or_else(|| AppError::validation("`license_key` is required."))?;
            let app = sqlx::query_as::<_, crate::models::Application>(
                "SELECT * FROM applications WHERE id = ? AND store_id = ?",
            )
            .bind(&app_id)
            .bind(store_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading app"))?
            .ok_or_else(|| AppError::not_found("Application not found."))?;
            let license = licensing::get_license_by_key(&state.db, &app.id, &key).await?;
            let devices: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM app_devices WHERE license_id = ?")
                    .bind(&license.id)
                    .fetch_one(&state.db)
                    .await
                    .unwrap_or(0);
            let valid = licensing::validate_license(&state.db, &license).await;
            Ok(json!({
                "license_id": license.id,
                "key_masked": license.key_masked,
                "status": license.status,
                "plan": license.plan,
                "expires_at": license.expires_at,
                "devices": devices,
                "max_devices": license.max_devices,
                "valid": valid.is_ok(),
                "reason": valid.err().map(|e| e.to_string()),
            }))
        }
        "cloudware_list_applications" => {
            store(state, auth, store_id, "licenses:read").await?;
            let apps = sqlx::query_as::<_, crate::models::Application>(
                "SELECT * FROM applications WHERE store_id = ? ORDER BY created_at DESC",
            )
            .bind(store_id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading apps"))?;
            let mut values = Vec::new();
            for app in &apps {
                values.push(crate::routes::licensing::application_value(state, app).await?);
            }
            Ok(json!({"applications": values}))
        }
        "cloudware_list_coupons" => {
            store(state, auth, store_id, "products:read").await?;
            let coupons = sqlx::query_as::<_, crate::models::Coupon>(
                "SELECT * FROM coupons WHERE store_id = ? ORDER BY created_at DESC",
            )
            .bind(store_id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading coupons"))?;
            Ok(json!({"coupons": coupons}))
        }
        "cloudware_create_coupon" => {
            store(state, auth, store_id, "products:write").await?;
            let code = arg_str(args, "code")
                .ok_or_else(|| AppError::validation("`code` is required."))?
                .to_ascii_uppercase();
            if code.len() < 3 || code.len() > 32 {
                return Err(AppError::validation("Coupon code must be 3-32 characters."));
            }
            let discount_type = arg_str(args, "discount_type").unwrap_or_else(|| "percent".into());
            if !matches!(discount_type.as_str(), "percent" | "fixed") {
                return Err(AppError::validation("Invalid coupon type."));
            }
            let amount = arg_i64(args, "amount")
                .ok_or_else(|| AppError::validation("`amount` is required."))?;
            if amount <= 0 || (discount_type == "percent" && amount > 100) {
                return Err(AppError::validation("Coupon amount is invalid."));
            }
            let min_order_cents = arg_i64(args, "min_order_cents").unwrap_or(0).max(0);
            let max_uses = arg_i64(args, "max_uses");
            let expires_at = arg_str(args, "expires_at");
            if let Some(date) = &expires_at {
                chrono::DateTime::parse_from_rfc3339(date)
                    .map_err(|_| AppError::validation("`expires_at` must be RFC3339."))?;
            }
            let id = uuid::Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO coupons (id, store_id, code, discount_type, amount, min_order_cents,
                 max_uses, times_used, active, expires_at, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, 0, 1, ?, ?)",
            )
            .bind(&id)
            .bind(store_id)
            .bind(&code)
            .bind(&discount_type)
            .bind(amount)
            .bind(min_order_cents)
            .bind(max_uses)
            .bind(&expires_at)
            .bind(db::now())
            .execute(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "creating coupon"))?;
            webhooks::enqueue_event(
                state,
                store_id,
                "coupon.created",
                json!({"coupon_id": id, "code": code, "source": "mcp"}),
            )
            .await;
            Ok(json!({"id": id, "code": code, "discount_type": discount_type, "amount": amount}))
        }
        "cloudware_analytics" => {
            store(state, auth, store_id, "analytics:read").await?;
            let days = arg_i64(args, "days").unwrap_or(30);
            let overview = analytics::overview(state, store_id, days).await?;
            Ok(serde_json::to_value(overview)?)
        }
        "cloudware_list_customers" => {
            store(state, auth, store_id, "orders:read").await?;
            let rows = sqlx::query(
                "SELECT customer_email AS email, COALESCE(MAX(customer_name), '') AS name,
                        COUNT(*) AS orders, COALESCE(SUM(total_cents), 0) AS spent,
                        MAX(created_at) AS last_order
                 FROM orders WHERE store_id = ? AND status IN ('pending','fulfilling','fulfilled')
                 GROUP BY customer_email ORDER BY spent DESC LIMIT 200",
            )
            .bind(store_id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading customers"))?;
            use sqlx::Row;
            Ok(json!({
                "customers": rows.into_iter().map(|row| json!({
                    "email": row.get::<String, _>("email"),
                    "name": row.get::<String, _>("name"),
                    "orders": row.get::<i64, _>("orders"),
                    "spent_cents": row.get::<i64, _>("spent"),
                    "last_order": row.get::<String, _>("last_order"),
                })).collect::<Vec<_>>()
            }))
        }
        "cloudware_get_theme" => {
            let store = store(state, auth, store_id, "store:read").await?;
            Ok(json!({
                "theme": theme::for_store(&store),
                "preset": store.theme_preset,
                "custom_css": store.custom_css,
                "presets": theme::preset_catalog(),
            }))
        }
        "cloudware_get_store" => {
            let store = store(state, auth, store_id, "store:read").await?;
            Ok(json!({
                "store": {
                    "id": store.id,
                    "name": store.name,
                    "slug": store.slug,
                    "description": store.description,
                    "currency": store.currency,
                    "status": store.status,
                    "support_email": store.support_email,
                    "logo_url": store.logo_url,
                    "brand_color": store.brand_color,
                    "storefront_path": format!("/s/{}", store.slug),
                    "theme_preset": store.theme_preset,
                    "payments": {
                        "stripe": store.stripe_configured(),
                        "paypal": store.paypal_configured(),
                        "mollie": store.mollie_configured(),
                        "coinbase": store.coinbase_configured(),
                        "manual": store.manual_instructions.as_deref().is_some_and(|v| !v.trim().is_empty())
                    },
                    "email_configured": store.smtp_configured(),
                    "captcha_configured": store.captcha_configured(),
                }
            }))
        }
        "cloudware_launch_audit" => {
            store(state, auth, store_id, "store:read").await?;
            readiness::evaluate(state, store_id).await
        }
        "cloudware_update_theme" => {
            let store = store(state, auth, store_id, "store:write").await?;
            let raw = args
                .get("theme")
                .cloned()
                .ok_or_else(|| AppError::validation("`theme` is required."))?;
            let theme: Theme = serde_json::from_value(raw)
                .map_err(|e| AppError::validation(format!("Invalid theme document: {e}")))?;
            let theme = theme.validate().map_err(AppError::validation)?;
            let css = theme::sanitize_css(
                args.get("custom_css")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            )
            .map_err(AppError::validation)?;
            let preset = if theme.preset.is_empty() {
                "custom".to_string()
            } else {
                theme.preset.clone()
            };
            sqlx::query(
                "UPDATE stores SET theme_json = ?, theme_preset = ?, custom_css = ?, updated_at = ? WHERE id = ?",
            )
            .bind(theme.to_value().to_string())
            .bind(&preset)
            .bind(&css)
            .bind(db::now())
            .bind(&store.id)
            .execute(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "saving theme"))?;
            db::audit(
                &state.db,
                Some(store_id),
                auth.actor_type(),
                auth.actor_id(),
                "theme.updated",
                Some(&preset),
                json!({"source": "mcp", "custom_css_bytes": css.len()}),
                None,
            )
            .await;
            Ok(json!({"theme": theme, "preset": preset, "custom_css": css}))
        }
        "cloudware_list_integrations" => {
            store(state, auth, store_id, "store:read").await?;
            let rows = sqlx::query(
                "SELECT provider, config_json, status, last_checked_at, last_error, updated_at
                 FROM store_integrations WHERE store_id = ? ORDER BY provider",
            )
            .bind(store_id)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading integrations"))?;
            Ok(json!({
                "integrations": rows.into_iter().map(|row| {
                    let config: Value = serde_json::from_str(&row.get::<String, _>("config_json"))
                        .unwrap_or(json!({}));
                    json!({
                        "provider": row.get::<String, _>("provider"),
                        "status": row.get::<String, _>("status"),
                        "shop_id": config.get("shop_id").cloned().unwrap_or(Value::Null),
                        "last_checked_at": row.get::<Option<String>, _>("last_checked_at"),
                        "last_error": row.get::<Option<String>, _>("last_error"),
                        "updated_at": row.get::<String, _>("updated_at"),
                    })
                }).collect::<Vec<_>>()
            }))
        }
        "cloudware_preview_import" => {
            store(state, auth, store_id, "products:read").await?;
            let provider_arg = arg_str(args, "provider")
                .ok_or_else(|| AppError::validation("`provider` is required."))?;
            let provider = importer::parse_provider(&provider_arg)?;
            let policy = importer::ConflictPolicy::parse(
                args.get("conflict_policy")
                    .and_then(Value::as_str)
                    .unwrap_or("skip"),
            )?;
            let products = importer::resolve_products(
                state,
                store_id,
                provider,
                arg_str(args, "api_key").as_deref(),
                arg_str(args, "shop_id").as_deref(),
                args.get("payload"),
                arg_str(args, "csv").as_deref(),
            )
            .await?;
            let stats = importer::stats(&products);
            let report = serde_json::to_value(
                products
                    .iter()
                    .map(|p| json!({"name": p.name, "external_id": p.external_id}))
                    .collect::<Vec<_>>(),
            )
            .unwrap_or(json!([]));
            let job_id = importer::record_job(
                state,
                store_id,
                provider,
                "preview",
                policy,
                products.len() as i64,
                None,
                report,
                "completed",
            )
            .await?;
            Ok(json!({
                "job_id": job_id,
                "provider": provider,
                "products": products,
                "stats": stats,
                "conflict_policy": policy.as_str(),
                "dry_run": true,
            }))
        }
        "cloudware_apply_import" => {
            let store = store(state, auth, store_id, "products:write").await?;
            let provider_arg = arg_str(args, "provider")
                .ok_or_else(|| AppError::validation("`provider` is required."))?;
            let provider = importer::parse_provider(&provider_arg)?;
            let policy = importer::ConflictPolicy::parse(
                args.get("conflict_policy")
                    .and_then(Value::as_str)
                    .unwrap_or("skip"),
            )?;
            let products = if let Some(items) = args.get("products") {
                serde_json::from_value::<Vec<importer::ImportedProduct>>(items.clone())
                    .map_err(|e| AppError::validation(format!("Invalid products payload: {e}")))?
            } else {
                importer::resolve_products(
                    state,
                    store_id,
                    provider,
                    arg_str(args, "api_key").as_deref(),
                    arg_str(args, "shop_id").as_deref(),
                    args.get("payload"),
                    arg_str(args, "csv").as_deref(),
                )
                .await?
            };
            if products.is_empty() {
                return Err(AppError::validation("No products to import."));
            }
            let outcome = importer::apply(state, &store, provider, &products, policy).await?;
            let status = if outcome.failed > 0 && outcome.created + outcome.updated + outcome.skipped == 0 {
                "failed"
            } else if outcome.failed > 0 {
                "partial"
            } else {
                "completed"
            };
            let report = serde_json::to_value(&outcome.items).unwrap_or(json!([]));
            let job_id = importer::record_job(
                state,
                store_id,
                provider,
                "apply",
                policy,
                products.len() as i64,
                Some(&outcome),
                report,
                status,
            )
            .await?;
            db::audit(
                &state.db,
                Some(store_id),
                auth.actor_type(),
                auth.actor_id(),
                "catalog.imported",
                Some(&job_id),
                json!({
                    "source": "mcp",
                    "provider": provider,
                    "created": outcome.created,
                    "updated": outcome.updated,
                    "skipped": outcome.skipped,
                    "failed": outcome.failed,
                }),
                None,
            )
            .await;
            Ok(json!({
                "job_id": job_id,
                "provider": provider,
                "status": status,
                "created": outcome.created,
                "updated": outcome.updated,
                "skipped": outcome.skipped,
                "failed": outcome.failed,
                "items": outcome.items,
            }))
        }
        "cloudware_list_imports" => {
            store(state, auth, store_id, "products:read").await?;
            if let Some(job_id) = arg_str(args, "job_id") {
                let row = sqlx::query(
                    "SELECT id, provider, mode, status, conflict_policy, products_seen, created,
                            updated, skipped, failed, report_json, created_at
                     FROM import_jobs WHERE id = ? AND store_id = ?",
                )
                .bind(&job_id)
                .bind(store_id)
                .fetch_optional(&state.db)
                .await
                .map_err(|e| AppError::from_db(e, "loading import job"))?
                .ok_or_else(|| AppError::not_found("Import job not found."))?;
                return Ok(json!({
                    "id": row.get::<String, _>("id"),
                    "provider": row.get::<String, _>("provider"),
                    "mode": row.get::<String, _>("mode"),
                    "status": row.get::<String, _>("status"),
                    "conflict_policy": row.get::<String, _>("conflict_policy"),
                    "products_seen": row.get::<i64, _>("products_seen"),
                    "created": row.get::<i64, _>("created"),
                    "updated": row.get::<i64, _>("updated"),
                    "skipped": row.get::<i64, _>("skipped"),
                    "failed": row.get::<i64, _>("failed"),
                    "report": serde_json::from_str::<Value>(&row.get::<String, _>("report_json"))
                        .unwrap_or(json!([])),
                    "created_at": row.get::<String, _>("created_at"),
                }));
            }
            let limit = arg_i64(args, "limit").unwrap_or(25).clamp(1, 100);
            let rows = sqlx::query(
                "SELECT id, provider, mode, status, products_seen, created, updated, skipped, failed, created_at
                 FROM import_jobs WHERE store_id = ? ORDER BY created_at DESC LIMIT ?",
            )
            .bind(store_id)
            .bind(limit)
            .fetch_all(&state.db)
            .await
            .map_err(|e| AppError::from_db(e, "loading import jobs"))?;
            Ok(json!({
                "jobs": rows.into_iter().map(|row| json!({
                    "id": row.get::<String, _>("id"),
                    "provider": row.get::<String, _>("provider"),
                    "mode": row.get::<String, _>("mode"),
                    "status": row.get::<String, _>("status"),
                    "products_seen": row.get::<i64, _>("products_seen"),
                    "created": row.get::<i64, _>("created"),
                    "updated": row.get::<i64, _>("updated"),
                    "skipped": row.get::<i64, _>("skipped"),
                    "failed": row.get::<i64, _>("failed"),
                    "created_at": row.get::<String, _>("created_at"),
                })).collect::<Vec<_>>()
            }))
        }
        other => Err(AppError::bad_request(format!("Unknown tool `{other}`."))),
    }
}

const API_DOC: &str = r#"# CloudWare API

Base: `/api/v1`. Dashboard routes use the `cw_session` cookie plus `X-CSRF-Token`.
Server-to-server calls use `Authorization: Bearer cw_<prefix>_<secret>` with scopes.

## Public
- `GET /api/public/stores/{slug}` — storefront with variants and stock
- `POST /api/public/stores/{slug}/checkout` — idempotent checkout (`Idempotency-Key`)
- `GET /api/public/orders/{token}` — order + delivered content
- `GET /api/public/signing-keys` — Ed25519 public keys for offline license verification

## Commerce
- `GET|POST /api/v1/stores/{id}/products`
- `GET|POST /api/v1/stores/{id}/licenses`
- `GET /api/v1/stores/{id}/orders`
- `POST /api/v1/stores/{id}/orders/{id}/mark-paid`

## Licensing client API
- `POST /api/v1/client/apps/{app_id}/activate` (`X-App-Secret`)
- `POST /api/v1/client/apps/{app_id}/heartbeat` (Bearer session token)
- `POST /api/v1/client/apps/{app_id}/deactivate`

All mutations are audited. Money is integer minor units. Webhooks are signed
with `X-CloudWare-Signature: t=<unix>,v1=<hex hmac-sha256>` over `<t>.<body>`.
"#;

const MCP_DOC: &str = r#"# CloudWare MCP

Authenticate with `Authorization: Bearer cw_...`. The key is pinned to one store.
Tools map to API scopes (`products:read`, `orders:write`, `licenses:read`, ...).

Recommended loop: `cloudware_store_overview` → `cloudware_list_orders` →
`cloudware_get_order`. Destructive tools are immediate and audited:
`cloudware_refund_order`, `cloudware_set_license_status`, `cloudware_reset_hwid`.

Call `initialize`, then `tools/list`, then `tools/call` with
`{"name": "...", "arguments": {...}}`. Responses include both text content and
`structuredContent`.

## 0.1.3 workflow
- `cloudware_get_store` / `cloudware_launch_audit` — read non-secret settings and score launch readiness.
- `cloudware_get_theme` / `cloudware_update_theme` — read or replace the storefront theme.
- `cloudware_preview_import` — normalize SellAuth, Sellix or JSON/CSV without writing.
- `cloudware_apply_import` — create draft products, idempotent by external id.
- `cloudware_list_imports` — audit previous previews and applies.

Prompts are available through `prompts/list` and `prompts/get`.
"#;

const THEME_DOC: &str = r#"# Theme Studio

A theme is a JSON document stored per store and validated server-side.

## Tokens
- `preset` — midnight, aurora, solar, mono, sakura, forest, ocean, cyber, custom
- `mode` — dark or light
- `background`, `surface`, `text`, `muted`, `accent`, `accent_2`, `border` — 6-digit hex colors
- `body_font`, `heading_font` — manrope, inter, space-grotesk, dm-sans, playfair, jetbrains-mono, system
- `radius` — 0..32 px; `grid_columns` — 1..4
- `button_style` — solid, outline, soft; `card_style` — glass, solid, outline
- `background_style` — aurora, mesh, grid, plain; `density` — comfortable, compact
- `hero_eyebrow`, `hero_title`, `hero_subtitle` — hero copy
- `announcement`, `announcement_link`, `announcement_tone` (accent, dark, light)
- `footer_text`, `seo_title`, `seo_description`, `favicon_emoji`
- `show_stock`, `show_search`, `show_powered_by` — storefront toggles
- `socials` — up to 6 `{ "label": "Discord", "url": "https://..." }` links

## Custom CSS
Max 20,000 bytes. `@import`, `url(`, `expression(`, `javascript:`, `position:fixed`
and HTML tags are rejected. Custom CSS is additive; use the CSS variables
`--cw-accent`, `--cw-bg`, `--cw-surface`, `--cw-text`, `--cw-muted`, `--cw-radius`.

Apply with the Theme Studio or `cloudware_update_theme`.
"#;

const IMPORT_DOC: &str = r#"# Catalog import

## Providers
- `sellauth` — API key + numeric shop id. `GET /v1/shops/{shopId}/products`
- `sellix` — API key only. `GET /v1/products`
- `json` — paste an array or `{ "products": [...] }` in the normalized format
- CSV — columns: name, price, description, stock, sku, image, compare_at

## Normalized product
Input accepts decimal `price` / `compare_at_price`; `price_cents` is also accepted.
Preview and apply return this normalized shape:
```json
{
  "external_id": "abc",
  "name": "Product",
  "description": "...",
  "image_url": "https://...",
  "variants": [{ "name": "Default", "price_cents": 2999, "stock": 10, "sku": null }],
  "warning": null
}
```
Provider decimals are converted to integer cents. Stock `null` or negative means unlimited.

## Safety
- Imports never publish automatically: products are `draft`, delivery is static.
- Preview first. Apply with `conflict_policy` `skip` (default) or `update`.
- Re-imports are idempotent through `(store_id, external_source, external_id)`.
- API keys are encrypted with the vault key and never returned by any endpoint.
"#;
