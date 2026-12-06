import { useEffect, useMemo, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { useMutation, useQuery } from "@tanstack/react-query";
import {
  ArrowRight,
  Bitcoin,
  Check,
  ChevronRight,
  CreditCard,
  Download,
  Landmark,
  Loader2,
  Lock,
  Mail,
  Package,
  Search,
  ShieldCheck,
  ShoppingBag,
  Sparkles,
  Star,
  Store as StoreIcon,
  Wallet,
  Zap,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { money } from "../lib/format";
import type { PublicOrder, Storefront as StorefrontData, StorefrontProduct, StorefrontVariant } from "../lib/types";
import { Button, Field, Input, Modal, Select, Textarea } from "../components/ui";
import { CaptchaWidget } from "../components/CaptchaWidget";
import { SupportWidget } from "../components/SupportWidget";
import { useToast } from "../lib/toast";
import { cn } from "../lib/utils";
import { backgroundStyle, bodyFont, headingFont, readableOn, themeVars } from "../lib/theme";

const PAYMENT_COPY: Record<
  string,
  { label: string; hint: string; icon: typeof CreditCard; tone: string }
> = {
  stripe: {
    label: "Carte bancaire · Stripe",
    hint: "Visa, Mastercard, Apple Pay et Google Pay via une page sécurisée.",
    icon: CreditCard,
    tone: "text-neon",
  },
  paypal: {
    label: "PayPal",
    hint: "Payez avec votre solde PayPal ou une carte, sans quitter PayPal.",
    icon: Wallet,
    tone: "text-[#60a5fa]",
  },
  mollie: {
    label: "Mollie",
    hint: "iDEAL, Bancontact, cartes et portefeuilles locaux européens.",
    icon: Landmark,
    tone: "text-violet",
  },
  coinbase: {
    label: "Crypto · Coinbase Commerce",
    hint: "BTC, ETH, USDC et autres actifs, confirmation on-chain.",
    icon: Bitcoin,
    tone: "text-amber",
  },
  manual: {
    label: "Paiement manuel",
    hint: "Virement, crypto ou instructions personnalisées du vendeur.",
    icon: ShoppingBag,
    tone: "text-muted",
  },
};

function PublicHeader({ data }: { data: StorefrontData }) {
  const { store } = data;
  const theme = store.theme;
  return (
    <header
      className="sticky top-0 z-40 border-b backdrop-blur-xl"
      style={{
        borderColor: theme.border,
        background: `${theme.surface}e8`,
        color: theme.text,
        fontFamily: bodyFont(theme),
      }}
    >
      <div className="mx-auto flex h-16 max-w-6xl items-center justify-between px-4 sm:px-6">
        <div className="flex min-w-0 items-center gap-3">
          {theme.logo_url || store.logo_url ? (
            <img
              src={theme.logo_url || store.logo_url || ""}
              alt={store.name}
              referrerPolicy="no-referrer"
              className="h-9 w-9 rounded-lg border object-cover"
              style={{ borderColor: theme.border }}
            />
          ) : (
            <div
              className="flex h-9 w-9 items-center justify-center rounded-lg text-xs font-bold"
              style={{ background: theme.accent, color: readableOn(theme.accent) }}
            >
              {store.name.slice(0, 2).toUpperCase()}
            </div>
          )}
          <div className="min-w-0">
            <p className="truncate text-sm font-bold" style={{ color: theme.text }}>
              {store.name}
            </p>
            <p className="flex items-center gap-1 text-[9px]" style={{ color: theme.muted }}>
              <Lock size={8} /> Paiement sécurisé
            </p>
          </div>
        </div>
        <div className="flex items-center gap-3">
          {theme.nav_links.length > 0 ? (
            theme.nav_links.slice(0, 4).map((link) => (
              <a
                key={`${link.label}-${link.url}`}
                href={link.url}
                target={link.url.startsWith("#") ? undefined : "_blank"}
                rel={link.url.startsWith("#") ? undefined : "noreferrer"}
                className="hidden text-xs transition hover:opacity-80 sm:block"
                style={{ color: theme.muted }}
              >
                {link.label}
              </a>
            ))
          ) : store.support_email ? (
            <a
              href={`mailto:${store.support_email}`}
              className="hidden text-xs transition hover:opacity-80 sm:block"
              style={{ color: theme.muted }}
            >
              Support
            </a>
          ) : null}
          <a
            href="#catalogue"
            className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-[11px] font-semibold transition hover:opacity-80"
            style={{ borderColor: theme.border, color: theme.text, background: `${theme.accent}10` }}
          >
            <ShoppingBag size={13} /> Catalogue
          </a>
        </div>
      </div>
    </header>
  );
}

export function Storefront({
  embedded = false,
  slugOverride,
}: {
  embedded?: boolean;
  slugOverride?: string;
} = {}) {
  const params = useParams();
  const slug = slugOverride ?? params.slug ?? "";
  const navigate = useNavigate();
  const toast = useToast();
  const tracked = useRef(false);
  const [captchaToken, setCaptchaToken] = useState<string | null>(null);
  const [captchaNonce, setCaptchaNonce] = useState(0);
  const [search, setSearch] = useState("");
  const [buying, setBuying] = useState<{
    product: StorefrontProduct;
    variant: StorefrontVariant;
  } | null>(null);
  const [checkoutForm, setCheckoutForm] = useState({
    email: "",
    name: "",
    coupon_code: "",
    payment_method: "manual",
    notes: "",
    agreement: false,
  });

  useEffect(() => {
    if (!embedded) return;
    const notify = () => {
      window.parent.postMessage(
        {
          type: "cloudware:resize",
          height: Math.max(document.documentElement.scrollHeight, 560),
        },
        "*",
      );
    };
    notify();
    const observer = new ResizeObserver(notify);
    observer.observe(document.documentElement);
    return () => observer.disconnect();
  }, [embedded]);

  const storefrontQuery = useQuery({
    queryKey: ["storefront", slug],
    queryFn: () => api<StorefrontData>(`/public/stores/${slug}`),
    retry: false,
  });

  const data = storefrontQuery.data;

  const filteredProducts = useMemo(() => {
    const list = data?.products ?? [];
    const needle = search.trim().toLowerCase();
    const matching = needle
      ? list.filter(
          (product) =>
            product.name.toLowerCase().includes(needle) ||
            product.description.toLowerCase().includes(needle) ||
            product.variants.some((variant) => variant.name.toLowerCase().includes(needle)),
        )
      : list;
    if (!data?.store.theme.show_featured) return matching;
    return [...matching].sort((a, b) => Number(b.featured) - Number(a.featured));
  }, [data, search]);

  useEffect(() => {
    if (!data) return;
    const theme = data.store.theme;
    const previousTitle = document.title;
    document.title = theme.seo_title || `${data.store.name} · Boutique`;
    let meta = document.querySelector('meta[name="description"]') as HTMLMetaElement | null;
    const createdMeta = !meta;
    const previousDescription = meta?.content ?? "";
    if (!meta) {
      meta = document.createElement("meta");
      meta.name = "description";
      document.head.appendChild(meta);
    }
    meta.content = theme.seo_description || data.store.description;
    let icon = document.querySelector('link[rel="icon"]') as HTMLLinkElement | null;
    const createdIcon = !icon;
    const previousIcon = icon?.href ?? "";
    if (theme.favicon_emoji) {
      if (!icon) {
        icon = document.createElement("link");
        icon.rel = "icon";
        document.head.appendChild(icon);
      }
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><text y=".9em" font-size="90">${theme.favicon_emoji}</text></svg>`;
      icon.href = `data:image/svg+xml,${encodeURIComponent(svg)}`;
    }
    return () => {
      document.title = previousTitle;
      if (createdMeta) meta?.remove();
      else if (meta) meta.content = previousDescription;
      if (icon) {
        if (createdIcon) icon.remove();
        else icon.href = previousIcon;
      }
    };
  }, [data]);

  useEffect(() => {
    if (!data || tracked.current) return;
    tracked.current = true;
    api(`/public/stores/${slug}/events`, {
      method: "POST",
      json: { kind: "view" },
    }).catch(() => undefined);
  }, [data, slug]);

  useEffect(() => {
    if (!buying) return;
    const available = data?.store.payment_methods ?? ["manual"];
    if (!available.includes(checkoutForm.payment_method)) {
      setCheckoutForm((current) => ({ ...current, payment_method: available[0] }));
    }
  }, [buying, data?.store.payment_methods, checkoutForm.payment_method]);

  const checkoutMutation = useMutation({
    mutationFn: async () => {
      if (!buying) throw new Error("Aucun produit sélectionné.");
      return api<PublicOrder>(`/public/stores/${slug}/checkout`, {
        method: "POST",
        json: {
          email: checkoutForm.email,
          name: checkoutForm.name,
          coupon_code: checkoutForm.coupon_code || undefined,
          payment_method: checkoutForm.payment_method,
          notes: checkoutForm.notes,
          captcha_token: captchaToken,
          items: [{ variant_id: buying.variant.id, quantity: 1 }],
        },
      });
    },
    onSuccess: (order) => {
      const target =
        order.payment.checkout_url ??
        (order.access_token ? `/s/${slug}/order/${order.access_token}` : null);
      if (embedded && target) {
        window.parent.postMessage(
          { type: "cloudware:redirect", url: new URL(target, window.location.origin).href },
          "*",
        );
        return;
      }
      if (order.payment.checkout_url) {
        window.location.assign(order.payment.checkout_url);
        return;
      }
      if (order.access_token) {
        navigate(`/s/${slug}/order/${order.access_token}`);
      } else {
        toast.error("Commande créée", "Contactez le support pour récupérer votre lien.");
      }
    },
    onError: () => {
      setCaptchaToken(null);
      setCaptchaNonce((value) => value + 1);
    },
  });

  const paymentMethods = data?.store.payment_methods ?? ["manual"];

  async function startCheckout(product: StorefrontProduct, variant: StorefrontVariant) {
    setCheckoutForm((current) => ({
      ...current,
      payment_method: paymentMethods.includes(current.payment_method)
        ? current.payment_method
        : paymentMethods[0],
    }));
    setBuying({ product, variant });
    api(`/public/stores/${slug}/events`, {
      method: "POST",
      json: { kind: "checkout_start", product_id: product.id },
    }).catch(() => undefined);
  }

  if (storefrontQuery.isLoading) {
    return (
      <div className="flex min-h-screen items-center justify-center">
        <div className="flex flex-col items-center gap-3 text-muted">
          <Loader2 className="h-6 w-6 animate-spin text-neon" />
          <span className="text-xs uppercase tracking-[0.2em]">Ouverture de la boutique</span>
        </div>
      </div>
    );
  }

  if (storefrontQuery.isError || !data) {
    return (
      <div className="flex min-h-screen items-center justify-center px-4">
        <div className="card w-full max-w-md p-8 text-center">
          <StoreIcon size={28} className="mx-auto text-faint" />
          <h1 className="mt-4 text-lg font-bold text-mist">Boutique introuvable</h1>
          <p className="mt-2 text-sm leading-relaxed text-muted">
            Ce lien n'existe pas ou a été désactivé. Vérifiez l'adresse communiquée par le vendeur.
          </p>
          <Link to="/" className="btn btn-secondary mt-5">
            Retour à CloudWare
          </Link>
        </div>
      </div>
    );
  }

  const { store, products } = data;
  const theme = store.theme;
  const pricing = products.flatMap((product) => product.variants.map((variant) => variant.price_cents));
  const from = pricing.length ? Math.min(...pricing) : 0;
  const currency = store.currency;
  const announcementBackground =
    theme.announcement_tone === "accent"
      ? theme.accent
      : theme.announcement_tone === "light"
        ? "#f4f4f5"
        : "#09090b";
  const announcementText =
    theme.announcement_tone === "accent"
      ? readableOn(theme.accent)
      : theme.announcement_tone === "light"
        ? "#18181b"
        : "#fafafa";

  return (
    <div
      className="min-h-screen"
      style={{
        ...themeVars(theme),
        background: theme.background,
        ...backgroundStyle(theme),
        color: theme.text,
        fontFamily: bodyFont(theme),
      }}
    >
      {store.custom_css && <style>{store.custom_css}</style>}
      {!embedded && <PublicHeader data={data} />}

      {theme.announcement && (
        <div
          className="relative px-4 py-2 text-center text-[11px] font-semibold"
          style={{ background: announcementBackground, color: announcementText }}
        >
          {theme.announcement_link ? (
            <a
              href={theme.announcement_link}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1 hover:underline"
            >
              {theme.announcement} <ArrowRight size={11} />
            </a>
          ) : (
            theme.announcement
          )}
        </div>
      )}

      {store.status === "paused" && (
        <div className="relative border-b border-amber/20 bg-amber/10 px-4 py-2.5 text-center text-[11px] font-medium text-amber">
          Cette boutique n'accepte pas de nouvelles commandes pour le moment.
        </div>
      )}

      <main
        className={cn(
          "relative mx-auto max-w-6xl px-4",
          embedded ? "pb-8 pt-5" : "pb-20 sm:px-6",
        )}
      >
        {!embedded && (
        <section
          className={cn("relative text-center", theme.density === "compact" ? "py-12 sm:py-16" : "py-16 sm:py-24")}
          style={
            theme.hero_image_url
              ? {
                  backgroundImage: `linear-gradient(${theme.background}d9, ${theme.background}f0), url(${theme.hero_image_url})`,
                  backgroundSize: "cover",
                  backgroundPosition: "center",
                  borderRadius: `${theme.radius}px`,
                }
              : undefined
          }
        >
          <div
            className="mx-auto flex h-16 w-16 items-center justify-center overflow-hidden border text-xl font-bold shadow-2xl"
            style={{
              background: theme.accent,
              color: readableOn(theme.accent),
              borderColor: theme.border,
              borderRadius: `${Math.max(8, theme.radius)}px`,
            }}
          >
            {theme.logo_url || store.logo_url ? (
              <img
                src={theme.logo_url || store.logo_url || ""}
                alt=""
                referrerPolicy="no-referrer"
                className="h-full w-full object-cover"
              />
            ) : (
              store.name.slice(0, 2).toUpperCase()
            )}
          </div>
          <div
            className="mt-6 inline-flex items-center gap-2 rounded-full border px-3 py-1 text-[10px] font-semibold uppercase tracking-[0.18em]"
            style={{ borderColor: theme.border, background: `${theme.surface}b3`, color: theme.muted }}
          >
            <span className="h-1.5 w-1.5 rounded-full" style={{ background: theme.accent }} />
            {theme.hero_eyebrow || "Boutique vérifiée · livraison instantanée"}
          </div>
          <h1
            className="mx-auto mt-5 max-w-3xl text-4xl font-bold tracking-[-0.03em] sm:text-5xl"
            style={{ color: theme.text, fontFamily: headingFont(theme) }}
          >
            {theme.hero_title || store.name}
          </h1>
          <p
            className="mx-auto mt-4 max-w-xl whitespace-pre-line text-sm leading-relaxed sm:text-base"
            style={{ color: theme.muted }}
          >
            {theme.hero_subtitle ||
              store.description ||
              "Des produits numériques soigneusement sélectionnés, livrés automatiquement après paiement."}
          </p>
          <div className="mt-7 flex flex-wrap items-center justify-center gap-x-5 gap-y-2 text-[11px]" style={{ color: theme.muted }}>
            <span className="flex items-center gap-1.5">
              <Zap size={12} style={{ color: theme.accent }} /> Livraison immédiate
            </span>
            <span className="flex items-center gap-1.5">
              <ShieldCheck size={12} style={{ color: theme.accent }} /> Paiement sécurisé
            </span>
            <span className="flex items-center gap-1.5">
              <Mail size={12} style={{ color: theme.accent_2 }} /> Support {store.support_email ? "réactif" : "vendeur"}
            </span>
          </div>
          {products.length > 0 && (
            <a
              href={theme.hero_cta_url || "#catalogue"}
              target={theme.hero_cta_url && !theme.hero_cta_url.startsWith("#") ? "_blank" : undefined}
              rel={theme.hero_cta_url && !theme.hero_cta_url.startsWith("#") ? "noreferrer" : undefined}
              className="mt-8 inline-flex items-center gap-2 px-6 py-3 text-sm font-bold transition hover:brightness-105"
              style={{
                background:
                  theme.button_style === "solid"
                    ? theme.accent
                    : theme.button_style === "soft"
                      ? `${theme.accent}1f`
                      : "transparent",
                color:
                  theme.button_style === "solid" ? readableOn(theme.accent) : theme.accent,
                border: `1px solid ${theme.accent}`,
                borderRadius:
                  theme.button_style === "soft" ? "999px" : `${Math.max(6, theme.radius / 2)}px`,
              }}
            >
              {theme.hero_cta_label || "Découvrir le catalogue"}
              <ArrowRight size={16} />
            </a>
          )}
          {products.length > 0 && (
            <p className="mt-3 text-[11px]" style={{ color: theme.muted }}>
              À partir de <span className="font-semibold" style={{ color: theme.text }}>{money(from, currency)}</span>
            </p>
          )}
        </section>
        )}

        <section id="catalogue" className={embedded ? "pt-2" : "scroll-mt-24"}>
          <div className="mb-6 flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
            <div>
              <p className="text-[10px] font-bold uppercase tracking-[0.2em]" style={{ color: theme.muted }}>
                {theme.show_search ? "Recherche & catalogue" : "Catalogue"}
              </p>
              <h2
                className="mt-2 text-2xl font-bold tracking-tight"
                style={{ color: theme.text, fontFamily: headingFont(theme) }}
              >
                Choisissez votre produit.
              </h2>
            </div>
            <div className="flex flex-wrap items-center gap-3">
              {theme.show_search && (
                <div className="relative">
                  <Search
                    size={13}
                    className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2"
                    style={{ color: theme.muted }}
                  />
                  <input
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                    placeholder="Rechercher…"
                    className="h-9 w-48 rounded-lg border pl-8 pr-3 text-xs outline-none sm:w-56"
                    style={{
                      borderColor: theme.border,
                      background: `${theme.surface}b3`,
                      color: theme.text,
                      borderRadius: `${Math.max(6, theme.radius / 2)}px`,
                    }}
                  />
                </div>
              )}
              <span className="text-xs" style={{ color: theme.muted }}>
                {filteredProducts.length} produit{filteredProducts.length > 1 ? "s" : ""}
                {search ? ` sur ${products.length}` : " disponible" + (filteredProducts.length > 1 ? "s" : "")}
                {embedded ? " · checkout embarqué" : ""}
              </span>
            </div>
          </div>

          {filteredProducts.length === 0 ? (
            <div
              className="border border-dashed py-20 text-center"
              style={{ borderColor: theme.border, borderRadius: `${theme.radius}px` }}
            >
              <Package size={28} className="mx-auto" style={{ color: theme.muted }} />
              <h3 className="mt-4 text-sm font-semibold" style={{ color: theme.text }}>
                {search ? "Aucun produit ne correspond." : "Le catalogue arrive bientôt"}
              </h3>
              <p className="mt-1 text-xs" style={{ color: theme.muted }}>
                {search
                  ? "Essayez un autre mot-clé ou effacez la recherche."
                  : store.support_email
                    ? "Contactez le vendeur pour être informé du lancement."
                    : "Revenez dans quelques jours."}
              </p>
              {search && (
                <button
                  onClick={() => setSearch("")}
                  className="mt-4 text-xs font-semibold underline decoration-dotted"
                  style={{ color: theme.accent }}
                >
                  Effacer la recherche
                </button>
              )}
            </div>
          ) : (
            <div
              className="cw-grid"
              style={{ gap: theme.density === "compact" ? "0.85rem" : "1.25rem" }}
            >
              {filteredProducts.map((product) => (
                <article
                  key={product.id}
                  className="group flex flex-col overflow-hidden border transition hover:brightness-[1.03]"
                  style={{
                    borderRadius: `${theme.radius}px`,
                    borderColor: theme.border,
                    background:
                      theme.card_style === "glass"
                        ? `${theme.surface}a8`
                        : theme.card_style === "solid"
                          ? theme.surface
                          : "transparent",
                    backdropFilter: theme.card_style === "glass" ? "blur(14px)" : undefined,
                  }}
                >
                  <div
                    className="relative flex h-36 items-center justify-center overflow-hidden"
                    style={{
                      background: product.image_url
                        ? undefined
                        : `linear-gradient(135deg, ${theme.accent}22, ${theme.accent_2}10), ${theme.surface}`,
                    }}
                  >
                    {product.image_url ? (
                      <img
                        src={product.image_url}
                        alt={product.name}
                        loading="lazy"
                        className="h-full w-full object-cover transition duration-500 group-hover:scale-[1.04]"
                      />
                    ) : (
                      <>
                        <div
                          className="absolute -right-6 -top-6 h-24 w-24 rounded-full opacity-20 blur-2xl"
                          style={{ background: theme.accent }}
                        />
                        <Package
                          size={34}
                          strokeWidth={1.4}
                          className="relative transition duration-300 group-hover:scale-110"
                          style={{ color: theme.accent }}
                        />
                      </>
                    )}
                    {product.featured ? (
                      <span
                        className="absolute left-3 top-3 inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[9px] font-bold uppercase tracking-wider"
                        style={{ background: theme.accent, color: readableOn(theme.accent) }}
                      >
                        <Star size={8} /> À la une
                      </span>
                    ) : (
                      <span
                        className="absolute left-3 top-3 rounded-full border px-2 py-0.5 text-[9px] font-bold uppercase tracking-wider"
                        style={{
                          borderColor: `${theme.accent}44`,
                          background: `${theme.background}b3`,
                          color: theme.accent,
                        }}
                      >
                        Instantané
                      </span>
                    )}
                  </div>
                  <div className={cn("flex flex-1 flex-col", theme.density === "compact" ? "p-4" : "p-5")}>
                    <h3 className="text-base font-bold" style={{ color: theme.text, fontFamily: headingFont(theme) }}>
                      {product.name}
                    </h3>
                    <p
                      className="mt-1.5 line-clamp-3 flex-1 text-xs leading-relaxed"
                      style={{ color: theme.muted }}
                    >
                      {product.description || "Livraison automatique après paiement."}
                    </p>
                    <div className="mt-4 space-y-2">
                      {product.variants.map((variant) => (
                        <button
                          key={variant.id}
                          disabled={store.status !== "active"}
                          onClick={() => startCheckout(product, variant)}
                          className={cn(
                            "flex w-full items-center justify-between gap-2 border px-3 py-2.5 text-left transition",
                            store.status === "active"
                              ? "hover:brightness-110"
                              : "cursor-not-allowed opacity-50",
                          )}
                          style={{
                            borderColor: theme.border,
                            background: `${theme.accent}0a`,
                            borderRadius: `${Math.max(6, theme.radius * 0.65)}px`,
                          }}
                        >
                          <div className="min-w-0">
                            <p className="truncate text-xs font-semibold" style={{ color: theme.text }}>
                              {variant.name}
                            </p>
                            <p className="mt-0.5 text-[9px]" style={{ color: theme.muted }}>
                              {variant.license ? "Licence logicielle" : "Téléchargement protégé"}
                              {theme.show_stock && variant.stock_available !== null
                                ? ` · ${variant.stock_available} restant${variant.stock_available > 1 ? "s" : ""}`
                                : ""}
                            </p>
                          </div>
                          <div className="flex shrink-0 items-center gap-1.5">
                            <span className="text-xs font-bold" style={{ color: theme.accent }}>
                              {money(variant.price_cents, variant.currency)}
                            </span>
                            <ChevronRight size={13} style={{ color: theme.muted }} />
                          </div>
                        </button>
                      ))}
                    </div>
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>

        {!embedded && (
        <section className="mt-20 grid gap-4 sm:grid-cols-3">
          {[
            [Zap, "Livraison instantanée", "Votre contenu ou licence apparaît dès la confirmation du paiement."],
            [ShieldCheck, "Paiement protégé", "Stripe ou instructions vérifiées, aucun stockage de carte."],
            [Mail, "Support direct", store.support_email || "Contactez le vendeur depuis votre page de commande."],
          ].map(([Icon, title, body]) => {
            const IconComponent = Icon as typeof Zap;
            return (
              <div
                key={String(title)}
                className="border p-5"
                style={{
                  borderColor: theme.border,
                  background: theme.card_style === "outline" ? "transparent" : `${theme.surface}99`,
                  borderRadius: `${theme.radius}px`,
                }}
              >
                <IconComponent size={18} style={{ color: theme.accent }} />
                <h3 className="mt-3 text-sm font-bold" style={{ color: theme.text }}>
                  {title as string}
                </h3>
                <p className="mt-1 text-[11px] leading-relaxed" style={{ color: theme.muted }}>
                  {body as string}
                </p>
              </div>
            );
          })}
        </section>
        )}
      </main>

      {!embedded && (
      <footer className="border-t py-8" style={{ borderColor: theme.border }}>
        <div className="mx-auto flex max-w-6xl flex-col items-center justify-between gap-5 px-4 text-center sm:flex-row sm:px-6 sm:text-left">
          <div>
            <p className="text-xs font-semibold" style={{ color: theme.text }}>{store.name}</p>
            <p className="mt-1 text-[10px]" style={{ color: theme.muted }}>
              {theme.footer_text || "Boutique indépendante · paiement sécurisé"}
            </p>
          </div>
          {theme.socials.length > 0 && (
            <div className="flex flex-wrap items-center justify-center gap-2">
              {theme.socials.map((social) => (
                <a
                  key={`${social.label}-${social.url}`}
                  href={social.url}
                  target="_blank"
                  rel="noreferrer"
                  className="rounded-full border px-3 py-1.5 text-[10px] font-semibold transition hover:opacity-80"
                  style={{ borderColor: theme.border, color: theme.muted }}
                >
                  {social.label}
                </a>
              ))}
            </div>
          )}
          <div className="flex items-center gap-3 text-[10px]">
            <span className="flex items-center gap-1" style={{ color: theme.muted }}>
              <Lock size={10} /> HTTPS
            </span>
            <span className="flex items-center gap-1" style={{ color: theme.muted }}>
              <CreditCard size={10} /> {paymentMethods.length} moyen{paymentMethods.length > 1 ? "s" : ""} de paiement
            </span>
          </div>
        </div>
        {theme.show_powered_by && (
          <div className="mt-5 text-center text-[9px]" style={{ color: theme.muted }}>
            Propulsé par{" "}
            <Link to="/" className="underline decoration-dotted hover:opacity-80">
              CloudWare
            </Link>{" "}
            · self-hosted · zéro télémétrie
          </div>
        )}
      </footer>
      )}

      {store.support_enabled && (
        <SupportWidget slug={slug} brandColor={theme.accent} captcha={store.captcha} />
      )}

      <Modal
        open={Boolean(buying)}
        onClose={() => {
          if (!checkoutMutation.isPending) setBuying(null);
        }}
        title="Finaliser la commande"
        description={buying ? `${buying.product.name} · ${buying.variant.name}` : undefined}
        size="md"
        footer={
          <>
            <Button
              variant="ghost"
              onClick={() => setBuying(null)}
              disabled={checkoutMutation.isPending}
            >
              Annuler
            </Button>
            <Button
              onClick={() => checkoutMutation.mutate()}
              loading={checkoutMutation.isPending}
              disabled={
                !checkoutForm.email ||
                !checkoutForm.agreement ||
                store.status !== "active" ||
                (Boolean(store.captcha) && !captchaToken)
              }
            >
              {checkoutForm.payment_method === "stripe" ||
              checkoutForm.payment_method === "paypal" ? (
                <>
                  <CreditCard size={14} /> Payer {buying ? money(buying.variant.price_cents, currency) : ""}
                </>
              ) : checkoutForm.payment_method === "manual" ? (
                <>
                  <ShoppingBag size={14} /> Commander
                </>
              ) : (
                <>
                  <Wallet size={14} /> Payer {buying ? money(buying.variant.price_cents, currency) : ""}
                </>
              )}
            </Button>
          </>
        }
      >
        {buying && (
          <div className="space-y-4">
            <div className="flex items-center justify-between rounded-xl border border-line bg-panel-2/50 p-3">
              <div>
                <p className="text-xs font-semibold text-mist">{buying.product.name}</p>
                <p className="mt-0.5 text-[10px] text-faint">{buying.variant.name}</p>
              </div>
              <p className="text-sm font-bold" style={{ color: theme.accent }}>
                {money(buying.variant.price_cents, currency)}
              </p>
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="E-mail" className="sm:col-span-2" hint="La livraison et le lien de suivi y seront associés.">
                <Input
                  type="email"
                  autoFocus
                  value={checkoutForm.email}
                  onChange={(event) =>
                    setCheckoutForm((current) => ({ ...current, email: event.target.value }))
                  }
                  placeholder="vous@exemple.com"
                />
              </Field>
              <Field label="Prénom / nom (optionnel)">
                <Input
                  value={checkoutForm.name}
                  onChange={(event) =>
                    setCheckoutForm((current) => ({ ...current, name: event.target.value }))
                  }
                  placeholder="Alex Martin"
                />
              </Field>
              <Field label="Code promo (optionnel)">
                <Input
                  value={checkoutForm.coupon_code}
                  onChange={(event) =>
                    setCheckoutForm((current) => ({
                      ...current,
                      coupon_code: event.target.value.toUpperCase(),
                    }))
                  }
                  placeholder="LAUNCH20"
                  className="font-mono"
                />
              </Field>
            </div>

            <div>
              <p className="label">Paiement</p>
              <div className="space-y-2">
                {paymentMethods.map((method) => {
                  const copy = PAYMENT_COPY[method] ?? PAYMENT_COPY.manual;
                  const Icon = copy.icon;
                  return (
                    <label
                      key={method}
                      className={cn(
                        "flex cursor-pointer items-center gap-3 rounded-xl border p-3 transition",
                        checkoutForm.payment_method === method
                          ? "border-neon/40 bg-neon/5"
                          : "border-line bg-panel-2/30 hover:border-white/20",
                      )}
                    >
                      <input
                        type="radio"
                        name="payment"
                        checked={checkoutForm.payment_method === method}
                        onChange={() =>
                          setCheckoutForm((current) => ({ ...current, payment_method: method }))
                        }
                        className="accent-cyan-400"
                      />
                      <Icon size={16} className={copy.tone} />
                      <div className="flex-1">
                        <p className="text-xs font-semibold text-mist">{copy.label}</p>
                        <p className="text-[10px] text-faint">{copy.hint}</p>
                      </div>
                    </label>
                  );
                })}
              </div>
            </div>

            {store.captcha && (
              <div className="rounded-xl border border-line bg-panel-2/30 px-3 py-2">
                <p className="mb-1 text-center text-[9px] font-semibold uppercase tracking-wider text-faint">
                  Vérification anti-robot
                </p>
                <CaptchaWidget
                  key={captchaNonce}
                  provider={store.captcha.provider}
                  siteKey={store.captcha.site_key}
                  onToken={setCaptchaToken}
                />
              </div>
            )}

            <Field label="Note pour le vendeur (optionnel)">
              <Textarea
                value={checkoutForm.notes}
                onChange={(event) =>
                  setCheckoutForm((current) => ({ ...current, notes: event.target.value }))
                }
                className="min-h-16"
                placeholder="Pseudo Discord, précisions…"
              />
            </Field>

            <label className="flex items-start gap-2.5 text-[11px] leading-relaxed text-muted">
              <input
                type="checkbox"
                checked={checkoutForm.agreement}
                onChange={(event) =>
                  setCheckoutForm((current) => ({ ...current, agreement: event.target.checked }))
                }
                className="mt-0.5 accent-cyan-400"
              />
              <span>
                J'accepte que ce produit numérique soit livré immédiatement et je reconnais
                renoncer au droit de rétractation une fois le contenu accessible.{" "}
                {store.support_email && (
                  <a href={`mailto:${store.support_email}`} className="text-neon hover:underline">
                    Besoin d'aide ?
                  </a>
                )}
              </span>
            </label>

            {checkoutMutation.isError && (
              <div className="rounded-xl border border-rose/25 bg-rose/5 p-3 text-xs text-rose">
                {errorMessage(checkoutMutation.error)}
              </div>
            )}

            <div className="flex items-center justify-center gap-1.5 text-[10px] text-faint">
              <Sparkles size={11} /> Stock réservé pendant la création de la commande.
            </div>
          </div>
        )}
      </Modal>
    </div>
  );
}

export const StorefrontIcons = { Check, Download, Select };
