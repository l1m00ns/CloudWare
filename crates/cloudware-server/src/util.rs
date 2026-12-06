use sqlx::SqlitePool;

use crate::error::AppError;

pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_dash = false;
    for ch in input.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "item".into()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn suffix() -> String {
    uuid::Uuid::new_v4().to_string()[..6].to_string()
}

pub async fn unique_store_slug(pool: &SqlitePool, name: &str) -> String {
    let base = slugify(name);
    let mut candidate = base.clone();
    for _ in 0..20 {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM stores WHERE slug = ?")
            .bind(&candidate)
            .fetch_one(pool)
            .await
            .unwrap_or(0);
        if exists == 0 {
            return candidate;
        }
        candidate = format!("{base}-{}", suffix());
    }
    format!("{base}-{}", uuid::Uuid::new_v4())
}

pub async fn unique_product_slug(pool: &SqlitePool, store_id: &str, name: &str) -> String {
    let base = slugify(name);
    let mut candidate = base.clone();
    for _ in 0..20 {
        let exists: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM products WHERE store_id = ? AND slug = ?")
                .bind(store_id)
                .bind(&candidate)
                .fetch_one(pool)
                .await
                .unwrap_or(0);
        if exists == 0 {
            return candidate;
        }
        candidate = format!("{base}-{}", suffix());
    }
    format!("{base}-{}", uuid::Uuid::new_v4())
}

pub async fn unique_app_slug(pool: &SqlitePool, store_id: &str, name: &str) -> String {
    let base = slugify(name);
    let mut candidate = base.clone();
    for _ in 0..20 {
        let exists: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM applications WHERE store_id = ? AND slug = ?")
                .bind(store_id)
                .bind(&candidate)
                .fetch_one(pool)
                .await
                .unwrap_or(0);
        if exists == 0 {
            return candidate;
        }
        candidate = format!("{base}-{}", suffix());
    }
    format!("{base}-{}", uuid::Uuid::new_v4())
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_ascii_lowercase()
}

pub fn valid_email(email: &str) -> bool {
    let email = email.trim();
    if email.len() < 5 || email.len() > 254 || email.contains(char::is_whitespace) {
        return false;
    }
    let (local, domain) = match email.rsplit_once('@') {
        Some(parts) => parts,
        None => return false,
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}

pub fn validate_password(password: &str) -> Result<(), AppError> {
    if password.len() < 10 {
        return Err(AppError::validation(
            "Password must be at least 10 characters.",
        ));
    }
    if password.len() > 256 {
        return Err(AppError::validation("Password is too long."));
    }
    let classes = [
        password.chars().any(|c| c.is_ascii_lowercase()),
        password.chars().any(|c| c.is_ascii_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
    ];
    if classes.iter().filter(|v| **v).count() < 2 {
        return Err(AppError::validation(
            "Password must mix at least two of: lowercase, uppercase, digits.",
        ));
    }
    Ok(())
}

pub fn valid_currency(currency: &str) -> bool {
    let c = currency.trim();
    c.len() == 3
        && c.chars().all(|ch| ch.is_ascii_uppercase())
        && matches!(
            c,
            "EUR"
                | "USD"
                | "GBP"
                | "CHF"
                | "CAD"
                | "AUD"
                | "JPY"
                | "BRL"
                | "MXN"
                | "SEK"
                | "NOK"
                | "DKK"
                | "PLN"
                | "CZK"
                | "RON"
                | "TRY"
                | "INR"
                | "AED"
                | "SGD"
                | "HKD"
                | "NZD"
                | "ZAR"
        )
}

pub fn valid_brand_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

const DISPOSABLE_DOMAINS: &[&str] = &[
    "10minutemail.com",
    "guerrillamail.com",
    "guerrillamail.net",
    "mailinator.com",
    "mailinator.net",
    "tempmail.com",
    "temp-mail.org",
    "throwawaymail.com",
    "yopmail.com",
    "yopmail.net",
    "sharklasers.com",
    "trashmail.com",
    "getnada.com",
    "dispostable.com",
    "fakeinbox.com",
    "maildrop.cc",
    "mintemail.com",
    "mytemp.email",
    "spam4.me",
    "tempail.com",
    "tmail.ws",
    "mailnesia.com",
    "burnermail.io",
    "anonaddy.me",
    "emailondeck.com",
];

pub fn is_disposable_email(email: &str) -> bool {
    let domain = email
        .trim()
        .rsplit_once('@')
        .map(|(_, d)| d.to_ascii_lowercase())
        .unwrap_or_default();
    DISPOSABLE_DOMAINS
        .iter()
        .any(|blocked| domain == *blocked || domain.ends_with(&format!(".{blocked}")))
}

pub fn valid_http_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://")) && url.len() < 2048
}

pub fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("file");
    let sanitized: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches('.').trim();
    if trimmed.is_empty() {
        "file".into()
    } else {
        trimmed.chars().take(120).collect()
    }
}

pub fn json_string_list(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

pub fn mask_secret(secret: &str) -> String {
    if secret.len() <= 8 {
        "••••".into()
    } else {
        format!("{}••••{}", &secret[..4], &secret[secret.len() - 4..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_clean() {
        assert_eq!(slugify("Ma Super Boutique !"), "ma-super-boutique");
        assert_eq!(slugify("éàü"), "item");
        assert_eq!(slugify("A--B"), "a-b");
    }

    #[test]
    fn email_validation() {
        assert!(valid_email("buyer@example.com"));
        assert!(!valid_email("nope"));
        assert!(!valid_email("a@b"));
        assert!(!valid_email("a b@example.com"));
    }

    #[test]
    fn filenames_are_sanitized() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("my file.zip"), "my file.zip");
    }
}
