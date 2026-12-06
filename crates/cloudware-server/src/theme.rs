//! Storefront theming.
//!
//! A theme is a validated, JSON-serializable document stored per store. The
//! server is the source of truth: it clamps numeric values, whitelists layout
//! choices and rejects CSS that could load remote assets or break out of the
//! stylesheet. The public storefront then maps the theme to CSS variables.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::models::Store;
use crate::util::valid_brand_color;

pub const MAX_CSS_BYTES: usize = 20_000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SocialLink {
    pub label: String,
    pub url: String,
}

impl Default for SocialLink {
    fn default() -> Self {
        Self {
            label: String::new(),
            url: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Theme {
    pub preset: String,
    pub mode: String,
    pub background: String,
    pub surface: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub accent_2: String,
    pub border: String,
    pub body_font: String,
    pub heading_font: String,
    pub radius: i64,
    pub button_style: String,
    pub card_style: String,
    pub background_style: String,
    pub density: String,
    pub grid_columns: i64,
    pub hero_eyebrow: String,
    pub hero_title: String,
    pub hero_subtitle: String,
    pub hero_image_url: String,
    pub hero_cta_label: String,
    pub hero_cta_url: String,
    pub logo_url: String,
    pub nav_links: Vec<SocialLink>,
    pub show_featured: bool,
    pub announcement: String,
    pub announcement_link: String,
    pub announcement_tone: String,
    pub footer_text: String,
    pub seo_title: String,
    pub seo_description: String,
    pub favicon_emoji: String,
    pub show_stock: bool,
    pub show_search: bool,
    pub show_powered_by: bool,
    pub socials: Vec<SocialLink>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            preset: "midnight".into(),
            mode: "dark".into(),
            background: "#05070d".into(),
            surface: "#0a0f1d".into(),
            text: "#e4ecfa".into(),
            muted: "#8c9bb3".into(),
            accent: "#22d3ee".into(),
            accent_2: "#8b5cf6".into(),
            border: "#1c2740".into(),
            body_font: "manrope".into(),
            heading_font: "manrope".into(),
            radius: 16,
            button_style: "solid".into(),
            card_style: "glass".into(),
            background_style: "aurora".into(),
            density: "comfortable".into(),
            grid_columns: 3,
            hero_eyebrow: "Boutique vérifiée · livraison instantanée".into(),
            hero_title: String::new(),
            hero_subtitle: String::new(),
            hero_image_url: String::new(),
            hero_cta_label: "Découvrir le catalogue".into(),
            hero_cta_url: String::new(),
            logo_url: String::new(),
            nav_links: Vec::new(),
            show_featured: true,
            announcement: String::new(),
            announcement_link: String::new(),
            announcement_tone: "accent".into(),
            footer_text: String::new(),
            seo_title: String::new(),
            seo_description: String::new(),
            favicon_emoji: String::new(),
            show_stock: true,
            show_search: false,
            show_powered_by: true,
            socials: Vec::new(),
        }
    }
}

impl Theme {
    /// Apply a built-in preset while keeping store-specific copy (hero and
    /// SEO text) intact. Unknown presets fall back to Midnight.
    pub fn preset(id: &str) -> Self {
        let mut theme = Self::default();
        theme.preset = id.to_string();
        match id {
            "aurora" => {
                theme.background = "#070b16".into();
                theme.surface = "#0e1426".into();
                theme.text = "#eef2ff".into();
                theme.muted = "#9aa7c7".into();
                theme.accent = "#a78bfa".into();
                theme.accent_2 = "#22d3ee".into();
                theme.border = "#1f2a4a".into();
                theme.background_style = "aurora".into();
                theme.radius = 20;
            }
            "solar" => {
                theme.mode = "light".into();
                theme.background = "#fbf7ef".into();
                theme.surface = "#ffffff".into();
                theme.text = "#1c1917".into();
                theme.muted = "#6b6560".into();
                theme.accent = "#ea580c".into();
                theme.accent_2 = "#0891b2".into();
                theme.border = "#e7dfd3".into();
                theme.background_style = "mesh".into();
                theme.card_style = "solid".into();
                theme.radius = 14;
                theme.heading_font = "playfair".into();
            }
            "mono" => {
                theme.mode = "light".into();
                theme.background = "#fafafa".into();
                theme.surface = "#ffffff".into();
                theme.text = "#111113".into();
                theme.muted = "#6b7280".into();
                theme.accent = "#111113".into();
                theme.accent_2 = "#52525b".into();
                theme.border = "#e4e4e7".into();
                theme.background_style = "grid".into();
                theme.card_style = "outline".into();
                theme.button_style = "solid".into();
                theme.heading_font = "space-grotesk".into();
                theme.radius = 8;
                theme.background_style = "grid".into();
            }
            "sakura" => {
                theme.mode = "light".into();
                theme.background = "#fff7fa".into();
                theme.surface = "#ffffff".into();
                theme.text = "#2a1721".into();
                theme.muted = "#8d6b7b".into();
                theme.accent = "#db2777".into();
                theme.accent_2 = "#7c3aed".into();
                theme.border = "#f3dbe6".into();
                theme.background_style = "aurora".into();
                theme.radius = 22;
                theme.heading_font = "playfair".into();
                theme.card_style = "solid".into();
            }
            "forest" => {
                theme.background = "#07120d".into();
                theme.surface = "#0c1a13".into();
                theme.text = "#e8f5ec".into();
                theme.muted = "#90ab9b".into();
                theme.accent = "#4ade80".into();
                theme.accent_2 = "#eab308".into();
                theme.border = "#193427".into();
                theme.background_style = "mesh".into();
                theme.radius = 14;
            }
            "ocean" => {
                theme.background = "#04121c".into();
                theme.surface = "#071d2b".into();
                theme.text = "#e0f2fe".into();
                theme.muted = "#7ea8bd".into();
                theme.accent = "#38bdf8".into();
                theme.accent_2 = "#2dd4bf".into();
                theme.border = "#123344".into();
                theme.background_style = "aurora".into();
                theme.radius = 12;
                theme.grid_columns = 4;
            }
            "cyber" => {
                theme.background = "#08040f".into();
                theme.surface = "#120a20".into();
                theme.text = "#f5e9ff".into();
                theme.muted = "#9d8bb5".into();
                theme.accent = "#f0abfc".into();
                theme.accent_2 = "#22d3ee".into();
                theme.border = "#2c1b44".into();
                theme.background_style = "grid".into();
                theme.radius = 6;
                theme.button_style = "soft".into();
                theme.card_style = "outline".into();
                theme.heading_font = "space-grotesk".into();
            }
            _ => {}
        }
        theme
    }

    /// Validate and normalize user input. Errors are user-facing and safe to
    /// return from the API.
    pub fn validate(mut self) -> Result<Self, String> {
        if !matches!(self.mode.as_str(), "dark" | "light") {
            return Err("Theme mode must be dark or light.".into());
        }
        for (label, color) in [
            ("background", &mut self.background),
            ("surface", &mut self.surface),
            ("text", &mut self.text),
            ("muted", &mut self.muted),
            ("accent", &mut self.accent),
            ("accent 2", &mut self.accent_2),
            ("border", &mut self.border),
        ] {
            let value = color.trim().to_ascii_lowercase();
            if !valid_brand_color(&value) {
                return Err(format!(
                    "Theme {label} must be a hex color like #22d3ee."
                ));
            }
            *color = value;
        }
        const FONTS: &[&str] = &[
            "manrope",
            "inter",
            "space-grotesk",
            "dm-sans",
            "playfair",
            "jetbrains-mono",
            "system",
        ];
        if !FONTS.contains(&self.body_font.as_str()) {
            return Err("Unknown body font.".into());
        }
        if !FONTS.contains(&self.heading_font.as_str()) {
            return Err("Unknown heading font.".into());
        }
        if !matches!(self.button_style.as_str(), "solid" | "outline" | "soft") {
            return Err("Unknown button style.".into());
        }
        if !matches!(self.card_style.as_str(), "glass" | "solid" | "outline") {
            return Err("Unknown card style.".into());
        }
        if !matches!(
            self.background_style.as_str(),
            "aurora" | "mesh" | "grid" | "plain"
        ) {
            return Err("Unknown background style.".into());
        }
        if !matches!(self.density.as_str(), "comfortable" | "compact") {
            return Err("Unknown density.".into());
        }
        if !matches!(self.announcement_tone.as_str(), "accent" | "dark" | "light") {
            return Err("Unknown announcement tone.".into());
        }
        self.radius = self.radius.clamp(0, 32);
        self.grid_columns = self.grid_columns.clamp(1, 4);
        self.preset = clean_token(&self.preset, 40);

        clean(&mut self.hero_eyebrow, 120);
        clean(&mut self.hero_title, 120);
        clean(&mut self.hero_subtitle, 500);
        clean(&mut self.hero_cta_label, 40);
        clean(&mut self.announcement, 200);
        clean(&mut self.footer_text, 240);
        clean(&mut self.seo_title, 70);
        clean(&mut self.seo_description, 200);
        clean(&mut self.favicon_emoji, 8);

        let link = self.announcement_link.trim().to_string();
        if !link.is_empty() && !valid_link(&link) {
            return Err("Announcement link must be an http(s) URL.".into());
        }
        self.announcement_link = link;

        for (label, value) in [
            ("Logo", &mut self.logo_url),
            ("Hero image", &mut self.hero_image_url),
        ] {
            let url = value.trim().to_string();
            if !url.is_empty() && !valid_link(&url) {
                return Err(format!("{label} must be an http(s) URL."));
            }
            *value = url;
        }
        let cta = self.hero_cta_url.trim().to_string();
        if !cta.is_empty() && !valid_nav_href(&cta) {
            return Err("Hero CTA must be an anchor or an http(s) URL.".into());
        }
        self.hero_cta_url = cta;
        if self.hero_cta_label.is_empty() {
            self.hero_cta_label = "Découvrir le catalogue".into();
        }

        if self.nav_links.len() > 5 {
            return Err("A theme supports at most 5 navigation links.".into());
        }
        let mut nav_links = Vec::with_capacity(self.nav_links.len());
        for link in self.nav_links.into_iter() {
            let url = link.url.trim().to_string();
            if url.is_empty() {
                continue;
            }
            if !valid_nav_href(&url) {
                return Err("Navigation links must be anchors (#catalogue) or http(s) URLs.".into());
            }
            let mut label = link.label;
            clean(&mut label, 24);
            if label.is_empty() {
                label = "Lien".into();
            }
            nav_links.push(SocialLink { label, url });
        }
        self.nav_links = nav_links;

        if self.socials.len() > 6 {
            return Err("A theme supports at most 6 social links.".into());
        }
        let mut socials = Vec::with_capacity(self.socials.len());
        for social in self.socials.into_iter() {
            let url = social.url.trim().to_string();
            if url.is_empty() {
                continue;
            }
            if !valid_link(&url) {
                return Err("Social links must be http(s) URLs.".into());
            }
            let mut label = social.label;
            clean(&mut label, 24);
            if label.is_empty() {
                label = "Lien".into();
            }
            socials.push(SocialLink { label, url });
        }
        self.socials = socials;
        Ok(self)
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }
}

/// Load a store's theme, falling back to the default when the stored document
/// is missing or no longer valid.
pub fn for_store(store: &Store) -> Theme {
    serde_json::from_str::<Theme>(&store.theme_json)
        .unwrap_or_default()
        .validate()
        .unwrap_or_default()
}

pub fn value_for_store(store: &Store) -> Value {
    json!({
        "theme": for_store(store),
        "preset": store.theme_preset,
        "custom_css": store.custom_css,
    })
}

pub fn preset_catalog() -> Value {
    let presets = [
        ("midnight", "Midnight", "Le sombre signature CloudWare, cyan et violet."),
        ("aurora", "Aurora", "Indigo profond, halos violets et coins généreux."),
        ("solar", "Solar", "Clair, chaleureux, éditorial. Idéal pour les créateurs."),
        ("mono", "Mono", "Minimal noir et blanc, grille technique, zéro bruit."),
        ("sakura", "Sakura", "Rose poudré et lilas, doux et premium."),
        ("forest", "Forest", "Vert forêt, or discret, ambiance atelier."),
        ("ocean", "Ocean", "Bleu profond et turquoise, catalogues denses."),
        ("cyber", "Cyber", "Néon magenta, grille, énergie arcade."),
    ];
    Value::Array(
        presets
            .iter()
            .map(|(id, name, tagline)| {
                let theme = Theme::preset(id);
                json!({
                    "id": id,
                    "name": name,
                    "tagline": tagline,
                    "mode": theme.mode,
                    "colors": [theme.background, theme.surface, theme.accent, theme.accent_2, theme.text],
                    "theme": theme,
                })
            })
            .collect(),
    )
}

/// Strip constructs that could fetch remote assets, escape the stylesheet or
/// execute script. This is a defense-in-depth layer: the CSS is only served to
/// the public storefront and never injected into the console.
pub fn sanitize_css(raw: &str) -> Result<String, String> {
    if raw.len() > MAX_CSS_BYTES {
        return Err(format!(
            "Custom CSS is limited to {} KB.",
            MAX_CSS_BYTES / 1000
        ));
    }
    let lower = raw.to_ascii_lowercase();
    for forbidden in [
        "@import",
        "url(",
        "expression(",
        "javascript:",
        "behavior:",
        "-moz-binding",
        "<",
        "</style",
        "position:fixed",
        "position: fixed",
    ] {
        if lower.contains(forbidden) {
            return Err(format!(
                "Custom CSS may not contain `{forbidden}`. Remote assets and fixed overlays are blocked."
            ));
        }
    }
    Ok(raw.trim().to_string())
}

fn valid_link(value: &str) -> bool {
    (value.starts_with("https://") || value.starts_with("http://")) && value.len() <= 300
}

fn valid_nav_href(value: &str) -> bool {
    (value.starts_with('#') && value.len() <= 80) || valid_link(value)
}

fn clean(value: &mut String, max: usize) {
    let trimmed = value.trim();
    let filtered: String = trimmed
        .chars()
        .filter(|ch| !ch.is_control() || *ch == '\n')
        .take(max)
        .collect();
    *value = filtered;
}

fn clean_token(value: &str, max: usize) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(max)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_presets_are_valid() {
        assert!(Theme::default().validate().is_ok());
        for id in [
            "midnight", "aurora", "solar", "mono", "sakura", "forest", "ocean", "cyber",
        ] {
            let theme = Theme::preset(id).validate().unwrap();
            assert_eq!(theme.preset, id);
        }
        assert_eq!(Theme::preset("unknown").preset, "unknown");
    }

    #[test]
    fn theme_validation_clamps_and_rejects() {
        let mut theme = Theme::default();
        theme.radius = 999;
        theme.grid_columns = 0;
        let theme = theme.validate().unwrap();
        assert_eq!(theme.radius, 32);
        assert_eq!(theme.grid_columns, 1);

        let mut bad = Theme::default();
        bad.accent = "red".into();
        assert!(bad.validate().is_err());

        let mut bad = Theme::default();
        bad.socials = vec![SocialLink {
            label: "X".into(),
            url: "javascript:alert(1)".into(),
        }];
        assert!(bad.validate().is_err());

        let mut bad = Theme::default();
        bad.nav_links = vec![SocialLink {
            label: "Admin".into(),
            url: "//evil.test".into(),
        }];
        assert!(bad.validate().is_err());

        let mut good = Theme::default();
        good.logo_url = "https://cdn.example.com/logo.png".into();
        good.hero_image_url = "https://cdn.example.com/hero.webp".into();
        good.hero_cta_url = "#catalogue".into();
        good.nav_links = vec![SocialLink {
            label: "Catalogue".into(),
            url: "#catalogue".into(),
        }];
        assert!(good.validate().is_ok());
    }

    #[test]
    fn css_is_sanitized() {
        assert!(sanitize_css(".hero { color: red; }").is_ok());
        assert!(sanitize_css("@import url(https://evil.test/x.css);").is_err());
        assert!(sanitize_css(".x { background: url(https://evil.test/a.png); }").is_err());
        assert!(sanitize_css(".x { position: fixed; inset: 0; }").is_err());
        assert!(sanitize_css("</style><script>alert(1)</script>").is_err());
    }
}
