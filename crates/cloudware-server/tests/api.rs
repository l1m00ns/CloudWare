use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use cloudware_core::{verify_certificate, SignedLicense};
use cloudware_server::{app, config::Config, state::AppState};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

struct TestEnv {
    router: Router,
    cookie: String,
    csrf: String,
    store_id: String,
}

struct ApiResponse {
    status: StatusCode,
    body: Value,
    set_cookie: Option<String>,
}

async fn new_state() -> AppState {
    new_state_with_privacy(false, true).await
}

async fn new_state_with_privacy(trust_proxy: bool, store_ip_hashes: bool) -> AppState {
    let id = uuid::Uuid::new_v4();
    let dir = std::path::PathBuf::from(format!("target/test-data/{id}"));
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = std::path::PathBuf::from(format!("target/test-db/{id}.db"));
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let database_url = format!(
        "sqlite://{}",
        db_path.to_string_lossy().replace('\\', "/")
    );
    let config = Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        database_url,
        data_dir: dir,
        public_url: "http://localhost:8080".into(),
        secure_cookies: false,
        cors_origins: vec!["http://localhost:5173".into()],
        trust_proxy,
        captcha_send_ip: false,
        store_ip_hashes,
        allow_private_webhooks: false,
        domain_cname_target: None,
        master_key: [42u8; 32],
    };
    AppState::bootstrap(config).await.unwrap()
}

async fn request(
    router: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    session: Option<(&str, &str)>,
    bearer: Option<&str>,
    extra_headers: &[(&str, &str)],
) -> ApiResponse {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some((cookie, csrf)) = session {
        builder = builder
            .header(header::COOKIE, cookie)
            .header("x-csrf-token", csrf);
    }
    if let Some(token) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    for (name, value) in extra_headers {
        builder = builder.header(*name, *value);
    }
    let body = body
        .map(|value| Body::from(value.to_string()))
        .unwrap_or_else(Body::empty);
    let response = router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::to_string);
    let bytes = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let body = serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null);
    ApiResponse {
        status,
        body,
        set_cookie,
    }
}

async fn setup(router: &Router) -> TestEnv {
    let response = request(
        router,
        Method::POST,
        "/api/v1/setup",
        Some(json!({
            "name": "Nova Seller",
            "email": "owner@example.com",
            "password": "CloudWare2026!",
            "store_name": "Nova Store"
        })),
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    TestEnv {
        router: router.clone(),
        cookie: response.set_cookie.expect("session cookie"),
        csrf: response.body["csrf_token"].as_str().unwrap().to_string(),
        store_id: response.body["stores"][0]["id"].as_str().unwrap().to_string(),
    }
}

async fn create_app(env: &TestEnv, name: &str) -> (String, String) {
    let response = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/applications", env.store_id),
        Some(json!({
            "name": name,
            "version": "1.2.0",
            "min_hwid_len": 8,
            "trial_enabled": true,
            "trial_days": 7
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    (
        response.body["application"]["id"].as_str().unwrap().to_string(),
        response.body["secret"].as_str().unwrap().to_string(),
    )
}

async fn create_key_product(env: &TestEnv, app_id: &str, price: i64) -> (String, String) {
    let response = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/products", env.store_id),
        Some(json!({
            "name": "Desktop Pro",
            "description": "A lifetime desktop license.",
            "variants": [{
                "name": "Single device",
                "price_cents": price,
                "delivery_type": "license_keys",
                "license_app_id": app_id,
                "license_duration_hours": 720,
                "license_max_devices": 1,
                "license_features": ["pro", "updates"]
            }]
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let product_id = response.body["id"].as_str().unwrap().to_string();
    let variant_id = response.body["variants"][0]["id"].as_str().unwrap().to_string();
    (product_id, variant_id)
}

async fn checkout(env: &TestEnv, variant_id: &str, idempotency: &str, email: &str) -> ApiResponse {
    request(
        &env.router,
        Method::POST,
        &format!("/api/public/stores/nova-store/checkout"),
        Some(json!({
            "email": email,
            "name": "Ada Buyer",
            "items": [{ "variant_id": variant_id, "quantity": 1 }],
            "payment_method": "manual"
        })),
        None,
        None,
        &[("idempotency-key", idempotency)],
    )
    .await
}

#[tokio::test]
async fn setup_login_and_csrf_are_enforced() {
    let state = new_state().await;
    let router = app(state);
    let env = setup(&router).await;

    let response = request(
        &router,
        Method::GET,
        "/api/v1/auth/me",
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["user"]["email"], "owner@example.com");

    // A cookie-authenticated mutation without the CSRF header is rejected.
    let response = request(
        &router,
        Method::POST,
        &format!("/api/v1/stores/{}/products", env.store_id),
        Some(json!({"name": "No CSRF", "variants": []})),
        Some((&env.cookie, "wrong-token")),
        None,
        &[],
    )
    .await;
    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(response.body["error"]["code"], "forbidden");

    // Setup cannot be replayed.
    let response = request(
        &router,
        Method::POST,
        "/api/v1/setup",
        Some(json!({"name": "X", "email": "x@example.com", "password": "CloudWare2026!"})),
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(response.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn purchase_license_activation_heartbeat_and_kill_switch() {
    let state = new_state().await;
    let router = app(state);
    let env = setup(&router).await;
    let (app_id, app_secret) = create_app(&env, "Nova Desktop").await;
    let (_product_id, variant_id) = create_key_product(&env, &app_id, 4_900).await;

    let import = request(
        &env.router,
        Method::POST,
        &format!(
            "/api/v1/stores/{}/variants/{}/inventory",
            env.store_id, variant_id
        ),
        Some(json!({"keys": ["NOVA-KEY-AAAAA-BBBBB", "NOVA-KEY-CCCCC-DDDDD"]})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(import.status, StatusCode::OK, "{}", import.body);
    assert_eq!(import.body["inserted"], 2);

    let checkout_response = checkout(&env, &variant_id, "idem-1", "buyer@example.com").await;
    assert_eq!(checkout_response.status, StatusCode::OK, "{}", checkout_response.body);
    assert_eq!(checkout_response.body["order"]["total_cents"], 4_900);
    let order_id = checkout_response.body["order"]["id"].as_str().unwrap().to_string();
    let access_token = checkout_response.body["access_token"].as_str().unwrap().to_string();

    let paid = request(
        &env.router,
        Method::POST,
        &format!(
            "/api/v1/stores/{}/orders/{}/mark-paid",
            env.store_id, order_id
        ),
        Some(json!({})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(paid.status, StatusCode::OK, "{}", paid.body);
    assert_eq!(paid.body["order"]["status"], "fulfilled");
    let delivered_key = paid.body["deliveries"][0]["content"]
        .as_str()
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .trim()
        .to_string();
    assert_eq!(delivered_key, "NOVA-KEY-AAAAA-BBBBB");

    // Buyer can read the order using only the capability token.
    let public_order = request(
        &router,
        Method::GET,
        &format!("/api/public/orders/{access_token}"),
        None,
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(public_order.status, StatusCode::OK);
    assert_eq!(public_order.body["order"]["status"], "fulfilled");

    let activation = request(
        &router,
        Method::POST,
        &format!("/api/v1/client/apps/{app_id}/activate"),
        Some(json!({"license_key": delivered_key, "hwid": "HWID-DEVICE-0001"})),
        None,
        None,
        &[("x-app-secret", app_secret.as_str())],
    )
    .await;
    assert_eq!(activation.status, StatusCode::OK, "{}", activation.body);
    let session_token = activation.body["session"]["token"].as_str().unwrap().to_string();
    let license_id = activation.body["license"]["id"].as_str().unwrap().to_string();
    assert_eq!(activation.body["signing_key"]["algorithm"], "Ed25519");

    // The signed certificate verifies offline with the returned public key.
    let signed: SignedLicense = serde_json::from_value(activation.body["certificate"].clone()).unwrap();
    let public_key = activation.body["signing_key"]["public_key"].as_str().unwrap();
    let kid = activation.body["signing_key"]["kid"].as_str().unwrap();
    let verified = verify_certificate(&signed, public_key, Some(kid), chrono::Utc::now()).unwrap();
    assert_eq!(verified.license_id, license_id);
    assert_eq!(verified.features, vec!["pro", "updates"]);

    let heartbeat = request(
        &router,
        Method::POST,
        &format!("/api/v1/client/apps/{app_id}/heartbeat"),
        None,
        None,
        Some(session_token.as_str()),
        &[("x-app-secret", app_secret.as_str())],
    )
    .await;
    assert_eq!(heartbeat.status, StatusCode::OK, "{}", heartbeat.body);
    let beat_cert: SignedLicense =
        serde_json::from_value(heartbeat.body["certificate"].clone()).unwrap();
    verify_certificate(
        &beat_cert,
        public_key,
        Some(kid),
        chrono::Utc::now(),
    )
    .unwrap();

    let revoked = request(
        &env.router,
        Method::POST,
        &format!(
            "/api/v1/stores/{}/licenses/{}/status",
            env.store_id, license_id
        ),
        Some(json!({"status": "revoked"})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(revoked.status, StatusCode::OK, "{}", revoked.body);
    assert_eq!(revoked.body["status"], "revoked");

    let heartbeat_after = request(
        &router,
        Method::POST,
        &format!("/api/v1/client/apps/{app_id}/heartbeat"),
        None,
        None,
        Some(session_token.as_str()),
        &[("x-app-secret", app_secret.as_str())],
    )
    .await;
    assert!(
        heartbeat_after.status == StatusCode::UNAUTHORIZED
            || heartbeat_after.status == StatusCode::FORBIDDEN,
        "status={} body={}",
        heartbeat_after.status,
        heartbeat_after.body
    );
}

#[tokio::test]
async fn checkout_is_idempotent_and_stock_reservations_release() {
    let state = new_state().await;
    let router = app(state);
    let env = setup(&router).await;
    let product = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/products", env.store_id),
        Some(json!({
            "name": "Notion Template",
            "variants": [{
                "name": "Download",
                "price_cents": 1_500,
                "delivery_type": "static",
                "static_content": "https://example.com/private-template.zip",
                "stock": 1
            }]
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(product.status, StatusCode::CREATED, "{}", product.body);
    let variant_id = product.body["variants"][0]["id"].as_str().unwrap().to_string();

    let first = checkout(&env, &variant_id, "same-key", "buyer@example.com").await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let order_id = first.body["order"]["id"].as_str().unwrap().to_string();

    let replay = checkout(&env, &variant_id, "same-key", "buyer@example.com").await;
    assert_eq!(replay.status, StatusCode::OK);
    assert_eq!(replay.body["order"]["id"], order_id);
    assert_eq!(replay.body["access_token"], first.body["access_token"]);

    let out_of_stock = checkout(&env, &variant_id, "other-key", "buyer@example.com").await;
    assert_eq!(out_of_stock.status, StatusCode::CONFLICT, "{}", out_of_stock.body);

    let cancel = request(
        &env.router,
        Method::POST,
        &format!(
            "/api/v1/stores/{}/orders/{}/cancel",
            env.store_id, order_id
        ),
        Some(json!({})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(cancel.status, StatusCode::OK, "{}", cancel.body);

    let retry = checkout(&env, &variant_id, "third-key", "buyer@example.com").await;
    assert_eq!(retry.status, StatusCode::OK, "{}", retry.body);
    assert_eq!(retry.body["order"]["total_cents"], 1_500);
}

#[tokio::test]
async fn hwid_limit_is_enforced() {
    let state = new_state().await;
    let router = app(state);
    let env = setup(&router).await;
    let (app_id, app_secret) = create_app(&env, "Limit App").await;

    let generated = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/licenses/generate", env.store_id),
        Some(json!({
            "app_id": app_id,
            "count": 1,
            "license_type": "lifetime",
            "max_devices": 1,
            "note": "QA"
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(generated.status, StatusCode::CREATED, "{}", generated.body);
    let key = generated.body["keys"][0].as_str().unwrap().to_string();

    let first = request(
        &router,
        Method::POST,
        &format!("/api/v1/client/apps/{app_id}/activate"),
        Some(json!({"license_key": key, "hwid": "HWID-FIRST-DEVICE"})),
        None,
        None,
        &[("x-app-secret", app_secret.as_str())],
    )
    .await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);

    let second = request(
        &router,
        Method::POST,
        &format!("/api/v1/client/apps/{app_id}/activate"),
        Some(json!({"license_key": key, "hwid": "HWID-SECOND-DEVICE"})),
        None,
        None,
        &[("x-app-secret", app_secret.as_str())],
    )
    .await;
    assert_eq!(second.status, StatusCode::BAD_REQUEST, "{}", second.body);
    assert_eq!(second.body["error"]["code"], "device_limit_reached");
}

#[tokio::test]
async fn support_domain_and_payment_guards_work_end_to_end() {
    let state = new_state().await;
    let router = app(state);
    let env = setup(&router).await;

    // The support widget is enabled by default and creates a private ticket.
    let created = request(
        &router,
        Method::POST,
        "/api/public/support/nova-store/tickets",
        Some(json!({
            "email": "buyer@example.com",
            "name": "Ada",
            "subject": "Licence inaccessible",
            "message": "Bonjour, ma licence ne s'active pas."
        })),
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let ticket_id = created.body["ticket"]["id"].as_str().unwrap().to_string();
    let token = created.body["token"].as_str().unwrap().to_string();

    let public_ticket = request(
        &router,
        Method::GET,
        &format!("/api/public/support/nova-store/tickets/{token}"),
        None,
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(public_ticket.status, StatusCode::OK, "{}", public_ticket.body);
    assert_eq!(public_ticket.body["messages"].as_array().unwrap().len(), 1);

    let list = request(
        &env.router,
        Method::GET,
        &format!("/api/v1/stores/{}/support", env.store_id),
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(list.body["counts"]["open"], 1);

    let reply = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/support/{}/reply", env.store_id, ticket_id),
        Some(json!({"body": "Nous avons réinitialisé votre licence."})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);

    let updated = request(
        &env.router,
        Method::PATCH,
        &format!("/api/v1/stores/{}/support/{}", env.store_id, ticket_id),
        Some(json!({"status": "closed", "priority": "high"})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.body);

    // A custom domain gets a token served by Host before activation.
    let domain = request(
        &env.router,
        Method::PUT,
        &format!("/api/v1/stores/{}/domain", env.store_id),
        Some(json!({"domain": "shop.example.com"})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(domain.status, StatusCode::OK, "{}", domain.body);
    let verification = domain.body["domain"]["verification_token"]
        .as_str()
        .unwrap()
        .to_string();
    let well_known = request(
        &router,
        Method::GET,
        "/.well-known/cloudware-domain.txt",
        None,
        None,
        None,
        &[("host", "shop.example.com")],
    )
    .await;
    assert_eq!(well_known.status, StatusCode::OK);
    assert!(!verification.is_empty());

    // IP blacklist rules are stored as HMAC fingerprints, never as raw IPs.
    let blocked = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/blacklist", env.store_id),
        Some(json!({"kind": "ip", "value": "203.0.113.10", "reason": "fraud"})),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(blocked.status, StatusCode::CREATED, "{}", blocked.body);
    let blacklist = request(
        &env.router,
        Method::GET,
        &format!("/api/v1/stores/{}/blacklist", env.store_id),
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(blacklist.status, StatusCode::OK, "{}", blacklist.body);
    let stored = blacklist.body["entries"][0]["value"].as_str().unwrap();
    assert_ne!(stored, "203.0.113.10");
    assert_eq!(stored.len(), 64);

    // An unconfigured gateway is refused before stock is reserved.
    let product = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/products", env.store_id),
        Some(json!({
            "name": "Guard Product",
            "variants": [{"name": "Default", "price_cents": 900, "delivery_type": "static", "static_content": "ok"}]
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    let variant_id = product.body["variants"][0]["id"].as_str().unwrap();
    let refused = request(
        &router,
        Method::POST,
        "/api/public/stores/nova-store/checkout",
        Some(json!({
            "email": "buyer@example.com",
            "items": [{"variant_id": variant_id, "quantity": 1}],
            "payment_method": "paypal"
        })),
        None,
        None,
        &[("idempotency-key", "gateway-guard")],
    )
    .await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
}

#[tokio::test]
async fn sessions_and_password_change_are_managed() {
    let state = new_state().await;
    let router = app(state);
    let env = setup(&router).await;

    let sessions = request(
        &router,
        Method::GET,
        "/api/v1/auth/sessions",
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(sessions.status, StatusCode::OK, "{}", sessions.body);
    assert_eq!(sessions.body["sessions"][0]["current"], true);

    let changed = request(
        &router,
        Method::POST,
        "/api/v1/auth/password",
        Some(json!({
            "current_password": "CloudWare2026!",
            "new_password": "CloudWare2027!"
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);

    let login = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        Some(json!({
            "email": "owner@example.com",
            "password": "CloudWare2027!"
        })),
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(login.status, StatusCode::OK, "{}", login.body);
}

#[tokio::test]
async fn api_keys_and_mcp_are_scoped() {
    let state = new_state().await;
    let router = app(state);
    let env = setup(&router).await;

    let key_response = request(
        &env.router,
        Method::POST,
        &format!("/api/v1/stores/{}/api-keys", env.store_id),
        Some(json!({
            "name": "Claude MCP",
            "scopes": ["analytics:read", "products:read", "store:read"],
            "expires_in_days": 30
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(key_response.status, StatusCode::CREATED, "{}", key_response.body);
    let token = key_response.body["token"].as_str().unwrap().to_string();

    let init = request(
        &router,
        Method::POST,
        "/mcp",
        Some(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test"}}
        })),
        None,
        Some(&token),
        &[],
    )
    .await;
    assert_eq!(init.status, StatusCode::OK, "{}", init.body);
    assert_eq!(init.body["result"]["serverInfo"]["name"], "cloudware");

    let overview = request(
        &router,
        Method::POST,
        "/mcp",
        Some(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "cloudware_store_overview", "arguments": {}}
        })),
        None,
        Some(&token),
        &[],
    )
    .await;
    assert_eq!(overview.status, StatusCode::OK, "{}", overview.body);
    assert_eq!(overview.body["result"]["isError"], false);

    let forbidden = request(
        &router,
        Method::POST,
        "/mcp",
        Some(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "cloudware_create_product", "arguments": {"name": "Hack", "price_cents": 1}}
        })),
        None,
        Some(&token),
        &[],
    )
    .await;
    assert_eq!(forbidden.status, StatusCode::OK);
    assert_eq!(forbidden.body["result"]["isError"], true);
    assert!(forbidden.body["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("products:write"));

    let catalog = request(
        &router,
        Method::POST,
        "/mcp",
        Some(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/list",
            "params": {}
        })),
        None,
        Some(&token),
        &[],
    )
    .await;
    assert_eq!(catalog.status, StatusCode::OK, "{}", catalog.body);
    let names: Vec<&str> = catalog.body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(names.contains(&"cloudware_get_theme"));
    assert!(names.contains(&"cloudware_update_theme"));
    assert!(names.contains(&"cloudware_preview_import"));
    assert!(names.contains(&"cloudware_apply_import"));
    assert!(names.contains(&"cloudware_list_imports"));
    assert!(names.len() >= 23, "expected 23+ MCP tools, got {}", names.len());

    let theme = request(
        &router,
        Method::POST,
        "/mcp",
        Some(json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {"name": "cloudware_get_theme", "arguments": {}}
        })),
        None,
        Some(&token),
        &[],
    )
    .await;
    assert_eq!(theme.status, StatusCode::OK, "{}", theme.body);
    assert_eq!(theme.body["result"]["isError"], false, "{}", theme.body);
    assert_eq!(theme.body["result"]["structuredContent"]["theme"]["preset"], "midnight");
    assert_eq!(
        theme.body["result"]["structuredContent"]["presets"]
            .as_array()
            .unwrap()
            .len(),
        8
    );

    let preview = request(
        &router,
        Method::POST,
        "/mcp",
        Some(json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "cloudware_preview_import",
                "arguments": {
                    "provider": "json",
                    "payload": [{ "name": "MCP Pack", "price": 5, "stock": 2, "external_id": "mcp-1" }]
                }
            }
        })),
        None,
        Some(&token),
        &[],
    )
    .await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["result"]["isError"], false, "{}", preview.body);
    assert_eq!(
        preview.body["result"]["structuredContent"]["stats"]["products"],
        1
    );

    let prompts = request(
        &router,
        Method::POST,
        "/mcp",
        Some(json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "prompts/list",
            "params": {}
        })),
        None,
        Some(&token),
        &[],
    )
    .await;
    assert_eq!(prompts.status, StatusCode::OK, "{}", prompts.body);
    assert_eq!(prompts.body["result"]["prompts"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn theme_studio_imports_and_storefront_theme() {
    let router = app(new_state().await);
    let env = setup(&router).await;

    let default_theme = request(
        &router,
        Method::GET,
        &format!("/api/v1/stores/{}/theme", env.store_id),
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(default_theme.status, StatusCode::OK, "{}", default_theme.body);
    assert_eq!(default_theme.body["theme"]["preset"], "midnight");
    assert_eq!(default_theme.body["presets"].as_array().unwrap().len(), 8);

    let updated = request(
        &router,
        Method::PUT,
        &format!("/api/v1/stores/{}/theme", env.store_id),
        Some(json!({
            "theme": {
                "preset": "cyber",
                "mode": "dark",
                "accent": "#F0ABFC",
                "accent_2": "#22d3ee",
                "hero_title": "Le futur est ici",
                "announcement": "Lancement vendredi",
                "grid_columns": 9,
                "socials": [{ "label": "Discord", "url": "https://discord.gg/cloudware" }]
            },
            "custom_css": ".cw-grid { gap: 2rem; }"
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.body);
    assert_eq!(updated.body["theme"]["accent"], "#f0abfc");
    assert_eq!(updated.body["theme"]["grid_columns"], 4);
    assert_eq!(updated.body["preset"], "cyber");

    let rejected = request(
        &router,
        Method::PUT,
        &format!("/api/v1/stores/{}/theme", env.store_id),
        Some(json!({
            "theme": { "preset": "cyber" },
            "custom_css": "@import url(https://evil.test/x.css);"
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(rejected.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", rejected.body);

    let saved = request(
        &router,
        Method::PUT,
        &format!("/api/v1/stores/{}/integrations/sellauth", env.store_id),
        Some(json!({ "api_key": "sk_test_sellauth", "shop_id": "12345" })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(saved.body["configured"], true);
    let integrations = request(
        &router,
        Method::GET,
        &format!("/api/v1/stores/{}/integrations", env.store_id),
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(integrations.status, StatusCode::OK, "{}", integrations.body);
    let sellauth = &integrations.body["integrations"][0];
    assert_eq!(sellauth["provider"], "sellauth");
    assert_eq!(sellauth["shop_id"], "12345");
    assert!(sellauth.get("api_key").is_none());
    assert!(sellauth.get("key_enc").is_none());

    let preview = request(
        &router,
        Method::POST,
        &format!("/api/v1/stores/{}/imports/preview", env.store_id),
        Some(json!({
            "provider": "json",
            "conflict_policy": "skip",
            "payload": [{
                "name": "Imported Pack",
                "description": "A normalized import.",
                "price": 12.5,
                "stock": 8,
                "image_url": "https://images.example.com/pack.png",
                "external_id": "ext-001"
            }]
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["stats"]["products"], 1);
    assert_eq!(preview.body["stats"]["min_price_cents"], 1250);
    assert_eq!(preview.body["dry_run"], true);

    let applied = request(
        &router,
        Method::POST,
        &format!("/api/v1/stores/{}/imports", env.store_id),
        Some(json!({
            "provider": "json",
            "conflict_policy": "skip",
            "products": preview.body["products"].clone()
        })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(applied.status, StatusCode::CREATED, "{}", applied.body);
    assert_eq!(applied.body["created"], 1);
    assert_eq!(applied.body["failed"], 0);

    let products = request(
        &router,
        Method::GET,
        &format!("/api/v1/stores/{}/products", env.store_id),
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(products.status, StatusCode::OK, "{}", products.body);
    let imported = products.body["products"]
        .as_array()
        .unwrap()
        .iter()
        .find(|product| product["name"] == "Imported Pack")
        .expect("imported product");
    assert_eq!(imported["status"], "draft");
    assert_eq!(imported["external_source"], "json");
    assert_eq!(imported["image_url"], "https://images.example.com/pack.png");
    let imported_id = imported["id"].as_str().unwrap().to_string();

    let published = request(
        &router,
        Method::PATCH,
        &format!("/api/v1/stores/{}/products/{imported_id}", env.store_id),
        Some(json!({ "status": "active" })),
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);

    let storefront = request(
        &router,
        Method::GET,
        "/api/public/stores/nova-store",
        None,
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(storefront.status, StatusCode::OK, "{}", storefront.body);
    assert_eq!(storefront.body["store"]["theme"]["accent"], "#f0abfc");
    assert_eq!(storefront.body["store"]["theme"]["hero_title"], "Le futur est ici");
    assert_eq!(storefront.body["store"]["custom_css"], ".cw-grid { gap: 2rem; }");
    assert_eq!(storefront.body["products"][0]["image_url"], "https://images.example.com/pack.png");
}

#[tokio::test]
async fn health_endpoint_checks_sqlite() {
    let router = app(new_state().await);
    let response = request(&router, Method::GET, "/healthz", None, None, None, &[]).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["status"], "ok");
    assert_eq!(response.body["database"], "ok");
}

#[tokio::test]
async fn zero_ip_retention_mode_never_persists_an_ip_fingerprint() {
    let state = new_state_with_privacy(true, false).await;
    let db = state.db.clone();
    let router = app(state);
    let response = request(
        &router,
        Method::POST,
        "/api/v1/setup",
        Some(json!({
            "name": "No Trace",
            "email": "owner@example.com",
            "password": "CloudWare2026!",
            "store_name": "No Trace Store"
        })),
        None,
        None,
        &[("x-forwarded-for", "203.0.113.77")],
    )
    .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);

    let sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
        .fetch_one(&db)
        .await
        .unwrap();
    let audits: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_logs")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(sessions > 0 && audits > 0);

    let stored: i64 = sqlx::query_scalar(
        "SELECT
           (SELECT COUNT(*) FROM sessions WHERE ip_hash IS NOT NULL)
         + (SELECT COUNT(*) FROM audit_logs WHERE ip_hash IS NOT NULL)
         + (SELECT COUNT(*) FROM orders WHERE ip_hash IS NOT NULL)
         + (SELECT COUNT(*) FROM app_devices WHERE last_ip_hash IS NOT NULL)
         + (SELECT COUNT(*) FROM app_sessions WHERE ip_hash IS NOT NULL)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(stored, 0, "zero-retention mode must not store IP fingerprints");
}

#[tokio::test]
async fn console_is_served_from_the_embedded_bundle_with_spa_fallback() {
    let router = app(new_state().await);
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/app/launch")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/html")),
        "the fallback must return the SPA shell"
    );
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_lowercase();
    assert!(html.contains("<!doctype html"), "unexpected console body");
}

#[tokio::test]
async fn launch_audit_reports_blocking_checks_and_requires_auth() {
    let state = new_state().await;
    let router = app(state);
    let unauthenticated = request(
        &router,
        Method::GET,
        "/api/v1/stores/missing/launch-audit",
        None,
        None,
        None,
        &[],
    )
    .await;
    assert!(matches!(
        unauthenticated.status,
        StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND
    ));

    let env = setup(&router).await;
    let audit = request(
        &env.router,
        Method::GET,
        &format!("/api/v1/stores/{}/launch-audit", env.store_id),
        None,
        Some((&env.cookie, &env.csrf)),
        None,
        &[],
    )
    .await;
    assert_eq!(audit.status, StatusCode::OK, "{}", audit.body);
    assert_eq!(audit.body["ready"], false);
    assert_eq!(audit.body["checks"].as_array().unwrap().len(), 8);
    assert_eq!(audit.body["summary"]["active_products"], 0);
    assert!(audit.body["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|check| check["id"] == "catalog" && check["status"] == "fail"));
}
