//! Read-only launch audit.
//!
//! The audit is intentionally deterministic and based on data the operator can
//! already see in the console. It never mutates a store and never returns
//! encrypted values. The same result powers the Launch Center and the
//! `cloudware_launch_audit` MCP tool.

use std::collections::HashMap;

use serde_json::{json, Value};
use sqlx::Row;

use crate::error::AppError;
use crate::models::Store;
use crate::state::AppState;
use crate::theme;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Pass,
    Warn,
    Fail,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }

    fn factor(self) -> f64 {
        match self {
            Self::Pass => 1.0,
            Self::Warn => 0.55,
            Self::Fail => 0.0,
        }
    }
}

struct Check {
    id: &'static str,
    label: &'static str,
    status: Status,
    detail: String,
    action: &'static str,
    action_label: &'static str,
    required: bool,
    weight: i64,
}

struct ProductState {
    active: bool,
    image: bool,
    priced: bool,
    ready: bool,
}

pub async fn evaluate(state: &AppState, store_id: &str) -> Result<Value, AppError> {
    let store = sqlx::query_as::<_, Store>("SELECT * FROM stores WHERE id = ?")
        .bind(store_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|e| AppError::from_db(e, "loading launch audit store"))?
        .ok_or_else(|| AppError::not_found("Store not found."))?;

    let rows = sqlx::query(
        "SELECT p.id AS product_id, p.status AS product_status, p.image_url,
                v.active AS variant_active, v.price_cents, v.delivery_type,
                v.static_content, v.file_id, v.license_app_id, v.dynamic_url,
                (SELECT COUNT(*) FROM inventory_items i
                  WHERE i.variant_id = v.id AND i.status = 'available') AS available_keys
         FROM products p
         LEFT JOIN product_variants v ON v.product_id = p.id
         WHERE p.store_id = ?
         ORDER BY p.created_at ASC, v.sort_order ASC",
    )
    .bind(store_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::from_db(e, "loading launch audit products"))?;

    let mut products: HashMap<String, ProductState> = HashMap::new();
    for row in &rows {
        let id: String = row.get("product_id");
        let entry = products.entry(id).or_insert_with(|| ProductState {
            active: false,
            image: false,
            priced: false,
            ready: false,
        });
        entry.active = row.get::<String, _>("product_status") == "active";
        entry.image = row
            .get::<Option<String>, _>("image_url")
            .is_some_and(|value| !value.trim().is_empty());

        let variant_id: Option<String> = row.get("variant_active");
        if variant_id.is_none() {
            continue;
        }
        if row.get::<Option<i64>, _>("variant_active") != Some(1) {
            continue;
        }
        let price = row.get::<Option<i64>, _>("price_cents").unwrap_or(0);
        if price <= 0 {
            continue;
        }
        entry.priced = true;

        let delivery = row
            .get::<Option<String>, _>("delivery_type")
            .unwrap_or_default();
        let ready = match delivery.as_str() {
            "license_keys" => row.get::<i64, _>("available_keys") > 0,
            "generated_license" => row.get::<Option<String>, _>("license_app_id").is_some(),
            "file" => row.get::<Option<String>, _>("file_id").is_some(),
            "static" => row
                .get::<Option<String>, _>("static_content")
                .is_some_and(|value| !value.trim().is_empty()),
            "dynamic" => row
                .get::<Option<String>, _>("dynamic_url")
                .is_some_and(|value| value.starts_with("http://") || value.starts_with("https://")),
            _ => false,
        };
        entry.ready |= ready;
    }

    let total_products = products.len();
    let active_products = products.values().filter(|product| product.active).count();
    let publishable = products
        .values()
        .filter(|product| product.active && product.priced && product.ready)
        .count();
    let delivery_issues = products
        .values()
        .filter(|product| product.active && product.priced && !product.ready)
        .count();
    let missing_images = products
        .values()
        .filter(|product| product.active && !product.image)
        .count();
    let unpriced = products
        .values()
        .filter(|product| product.active && !product.priced)
        .count();

    let drafts: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM products WHERE store_id = ? AND status = 'draft'",
    )
    .bind(store_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let open_orders: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE store_id = ? AND status IN ('pending', 'fulfilling')",
    )
    .bind(store_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let integrations: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM store_integrations WHERE store_id = ?")
            .bind(store_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(0);
    let api_keys: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM api_keys WHERE store_id = ? AND revoked_at IS NULL",
    )
    .bind(store_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let webhooks: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM webhook_endpoints WHERE store_id = ? AND active = 1",
    )
    .bind(store_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let verified_domains: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM store_domains WHERE store_id = ? AND status = 'active'",
    )
    .bind(store_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let pending_domains: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM store_domains WHERE store_id = ? AND status = 'pending'",
    )
    .bind(store_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let theme = theme::for_store(&store);
    let has_payment = store.stripe_configured()
        || store.paypal_configured()
        || store.mollie_configured()
        || store.coinbase_configured()
        || store
            .manual_instructions
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
    let has_theme_identity = store.theme_preset != "midnight"
        || !store.custom_css.trim().is_empty()
        || !theme.hero_title.trim().is_empty()
        || !theme.logo_url.trim().is_empty()
        || !theme.seo_title.trim().is_empty();

    let mut checks = Vec::new();

    checks.push(Check {
        id: "store",
        label: "Boutique en ligne",
        status: if store.status == "active" {
            Status::Pass
        } else {
            Status::Fail
        },
        detail: if store.status == "active" {
            "La boutique accepte les commandes.".into()
        } else {
            "La boutique est en pause : le checkout est fermé.".into()
        },
        action: "/app/settings",
        action_label: "Réglages",
        required: true,
        weight: 20,
    });

    checks.push(Check {
        id: "catalog",
        label: "Catalogue prêt à vendre",
        status: if active_products == 0 {
            Status::Fail
        } else if publishable == 0 {
            Status::Fail
        } else if publishable < active_products {
            Status::Warn
        } else {
            Status::Pass
        },
        detail: if active_products == 0 {
            "Aucun produit actif. Publiez au moins un produit.".into()
        } else if publishable == 0 {
            format!(
                "{active_products} produit(s) actif(s), mais aucun n'a de prix et de livraison valides."
            )
        } else if publishable < active_products {
            format!(
                "{publishable}/{active_products} produits actifs sont complets. {unpriced} sans prix, {delivery_issues} sans livraison."
            )
        } else {
            format!("{publishable} produit(s) actif(s) avec prix et livraison.")
        },
        action: "/app/products",
        action_label: "Catalogue",
        required: true,
        weight: 25,
    });

    checks.push(Check {
        id: "delivery",
        label: "Livraison configurée",
        status: if delivery_issues == 0 && publishable > 0 {
            Status::Pass
        } else if publishable == 0 {
            Status::Fail
        } else {
            Status::Warn
        },
        detail: if publishable == 0 {
            "Aucune variante n'est prête à livrer.".into()
        } else if delivery_issues > 0 {
            format!(
                "{delivery_issues} produit(s) actif(s) utilisent une livraison incomplète (fichier, licence, clés, URL ou contenu)."
            )
        } else {
            "Toutes les variantes actives ont une source de livraison.".into()
        },
        action: "/app/products",
        action_label: "Corriger",
        required: true,
        weight: 20,
    });

    checks.push(Check {
        id: "payments",
        label: "Encaissement",
        status: if has_payment {
            Status::Pass
        } else {
            Status::Fail
        },
        detail: if has_payment {
            "Au moins un moyen de paiement est disponible.".into()
        } else {
            "Aucun moyen de paiement configuré : Stripe, PayPal, Mollie, Coinbase ou instructions manuelles.".into()
        },
        action: "/app/payments",
        action_label: "Paiements",
        required: true,
        weight: 20,
    });

    checks.push(Check {
        id: "email",
        label: "E-mails transactionnels",
        status: if store.smtp_configured() && store.support_email.is_some() {
            Status::Pass
        } else if store.smtp_configured() || store.support_email.is_some() {
            Status::Warn
        } else {
            Status::Fail
        },
        detail: if store.smtp_configured() && store.support_email.is_some() {
            "SMTP configuré et adresse de support renseignée.".into()
        } else if store.smtp_configured() {
            "SMTP configuré, mais aucune adresse de support n'est publée.".into()
        } else if store.support_email.is_some() {
            "Adresse de support renseignée, mais SMTP non configuré : les reçus ne partiront pas.".into()
        } else {
            "Ni SMTP ni adresse de support. Les clients ne recevront pas leurs reçus.".into()
        },
        action: "/app/email",
        action_label: "Configurer",
        required: false,
        weight: 5,
    });

    checks.push(Check {
        id: "theme",
        label: "Identité du storefront",
        status: if has_theme_identity {
            Status::Pass
        } else {
            Status::Warn
        },
        detail: if has_theme_identity {
            "Le storefront a une identité personnalisée.".into()
        } else {
            "Thème par défaut : ajoutez au moins un logo, un titre de hero, un preset ou du CSS.".into()
        },
        action: "/app/theme",
        action_label: "Studio",
        required: false,
        weight: 5,
    });

    checks.push(Check {
        id: "domain",
        label: "Domaine personnalisé",
        status: if verified_domains > 0 {
            Status::Pass
        } else if pending_domains > 0 {
            Status::Warn
        } else {
            Status::Warn
        },
        detail: if verified_domains > 0 {
            "Un domaine actif sert le storefront.".into()
        } else if pending_domains > 0 {
            "Un domaine est en attente de vérification CNAME.".into()
        } else {
            "Aucun domaine personnalisé : le storefront utilise /s/{slug}.".into()
        },
        action: "/app/domain",
        action_label: "Ajouter",
        required: false,
        weight: 5,
    });

    checks.push(Check {
        id: "security",
        label: "Protection du checkout",
        status: if store.captcha_configured() {
            Status::Pass
        } else {
            Status::Warn
        },
        detail: if store.captcha_configured() {
            "Un captcha protège les formulaires publics.".into()
        } else {
            "Aucun captcha : le checkout reste exposé au spam automatisé.".into()
        },
        action: "/app/security",
        action_label: "Sécurité",
        required: false,
        weight: 5,
    });

    let earned: f64 = checks
        .iter()
        .map(|check| check.weight as f64 * check.status.factor())
        .sum();
    let total: i64 = checks.iter().map(|check| check.weight).sum();
    let score = (earned / total as f64 * 100.0).round() as i64;
    let ready = checks
        .iter()
        .filter(|check| check.required)
        .all(|check| check.status != Status::Fail);
    let grade = match score {
        90..=100 => "A",
        75..=89 => "B",
        55..=74 => "C",
        _ => "D",
    };
    let goals = checks.iter().filter(|check| check.status != Status::Pass).count();

    let check_values: Vec<Value> = checks
        .iter()
        .map(|check| {
            json!({
                "id": check.id,
                "label": check.label,
                "status": check.status.as_str(),
                "detail": check.detail,
                "action": check.action,
                "action_label": check.action_label,
                "required": check.required,
            })
        })
        .collect();

    Ok(json!({
        "ready": ready,
        "score": score,
        "grade": grade,
        "headline": if ready {
            "La boutique est prête pour le lancement."
        } else {
            "Quelques étapes bloquent encore le lancement."
        },
        "goals_remaining": goals,
        "checks": check_values,
        "summary": {
            "products": total_products,
            "active_products": active_products,
            "publishable_products": publishable,
            "draft_products": drafts,
            "delivery_issues": delivery_issues,
            "missing_images": missing_images,
            "open_orders": open_orders,
            "integrations": integrations,
            "api_keys": api_keys,
            "webhooks": webhooks,
            "verified_domains": verified_domains,
        },
        "generated_at": crate::db::now(),
    }))
}
