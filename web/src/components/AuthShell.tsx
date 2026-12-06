import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { ArrowLeft, Boxes, KeyRound, ShieldCheck } from "lucide-react";
import { Logo } from "./Logo";

export function AuthShell({ children }: { children: ReactNode }) {
  return (
    <div className="relative flex min-h-screen overflow-hidden">
      <div className="grid-bg pointer-events-none absolute inset-0 opacity-70" />
      <div className="hero-glow pointer-events-none absolute -left-48 top-1/4 h-[520px] w-[520px] rounded-full opacity-50" />

      <aside className="relative hidden w-[46%] flex-col justify-between border-r border-line/70 bg-panel/35 p-10 lg:flex xl:p-14">
        <div>
          <Link to="/" className="inline-flex items-center gap-2 text-sm text-muted transition hover:text-mist">
            <ArrowLeft size={15} />
            Retour au site
          </Link>
          <div className="mt-16">
            <Logo />
            <p className="mt-10 max-w-md text-3xl font-semibold leading-[1.2] tracking-tight text-mist xl:text-4xl">
              Vos clients. Vos clés.
              <br />
              <span className="glow-text">Votre infrastructure.</span>
            </p>
            <p className="mt-5 max-w-md text-sm leading-relaxed text-muted">
              CloudWare réunit une boutique numérique, un système de licences
              Ed25519 et une API MCP dans un seul serveur que vous contrôlez.
            </p>
          </div>

          <div className="mt-10 grid max-w-md gap-3">
            {[
              {
                icon: ShieldCheck,
                title: "Licences inviolables",
                body: "Certificats signés Ed25519, vérifiables hors ligne.",
              },
              {
                icon: KeyRound,
                title: "Chaque secret chiffré",
                body: "AES-256-GCM avec clé maîtresse auto-hébergée.",
              },
              {
                icon: Boxes,
                title: "Aucune commission",
                body: "Vous gardez 100 % de vos revenus et vos données.",
              },
            ].map(({ icon: Icon, title, body }) => (
              <div key={title} className="flex gap-3 rounded-xl border border-line/70 bg-panel/50 p-4">
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-neon/10 text-neon">
                  <Icon size={17} />
                </div>
                <div>
                  <p className="text-sm font-semibold text-mist">{title}</p>
                  <p className="mt-0.5 text-xs leading-relaxed text-muted">{body}</p>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between text-[11px] text-faint">
          <span>AGPL-3.0 · Rust · Self-hosted</span>
          <span className="flex items-center gap-1.5">
            <span className="h-1.5 w-1.5 rounded-full bg-lime" />
            Zéro télémétrie
          </span>
        </div>
      </aside>

      <main className="relative flex w-full flex-col items-center justify-center px-5 py-10 lg:w-[54%]">
        <div className="mb-8 flex w-full max-w-md items-center justify-between lg:hidden">
          <Logo />
          <Link to="/" className="text-xs text-muted hover:text-mist">
            Accueil
          </Link>
        </div>
        <div className="w-full max-w-md">{children}</div>
        <p className="mt-8 text-center text-[11px] text-faint">
          CloudWare {new Date().getFullYear()} · Logiciel libre, sans verrouillage.
        </p>
      </main>
    </div>
  );
}
