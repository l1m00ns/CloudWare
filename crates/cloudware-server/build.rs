use std::path::Path;

/// The SPA is embedded into the binary with `rust-embed`. A fresh checkout has
/// no `web/dist` (it is generated and gitignored), so create a tiny fallback
/// before the derive macro reads the folder. CI and releases always build the
/// real Vite bundle first and therefore embed the full console.
fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let dist = Path::new(&manifest).join("../../web/dist");
    let index = dist.join("index.html");
    if !index.exists() {
        std::fs::create_dir_all(dist.join("assets")).expect("create web/dist");
        std::fs::write(
            &index,
            r#"<!doctype html><html lang="fr"><head><meta charset="utf-8"><title>CloudWare</title></head>
<body style="margin:0;background:#05070d;color:#e4ecfa;font-family:system-ui;display:grid;place-items:center;height:100vh">
<main style="max-width:620px;padding:2rem"><h1>CloudWare API is running.</h1>
<p>Cette console de développement n'a pas été compilée. Lancez <code>cd web &amp;&amp; npm ci &amp;&amp; npm run build</code>, puis rebuild CloudWare.</p>
<p><a style="color:#22d3ee" href="/healthz">/healthz</a> · <code>/api/v1</code> · <code>/mcp</code></p></main></body></html>"#,
        )
        .expect("write placeholder index");
        println!("cargo:warning=web/dist missing: embedded a placeholder console. Run `cd web && npm run build` for the real UI.");
    }
    println!("cargo:rerun-if-changed=../../web/dist");
}
