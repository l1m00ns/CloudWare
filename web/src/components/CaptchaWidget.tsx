import { useEffect, useRef } from "react";

type Provider = "turnstile" | "hcaptcha" | string;

type CaptchaApi = {
  render: (
    container: HTMLElement,
    options: {
      sitekey: string;
      callback: (token: string) => void;
      "expired-callback"?: () => void;
      "error-callback"?: () => void;
      theme?: "dark" | "light" | "auto";
    },
  ) => string | number;
  reset: (widgetId?: string | number) => void;
};

declare global {
  interface Window {
    turnstile?: CaptchaApi;
    hcaptcha?: CaptchaApi;
  }
}

const SCRIPTS: Record<string, string> = {
  turnstile: "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit",
  hcaptcha: "https://js.hcaptcha.com/1/api.js?render=explicit",
};

function loadScript(provider: string): Promise<void> {
  const src = SCRIPTS[provider];
  if (!src) return Promise.reject(new Error("Captcha inconnu."));
  const existing = document.querySelector<HTMLScriptElement>(`script[src="${src}"]`);
  if (existing) {
    if (existing.dataset.loaded === "true") return Promise.resolve();
    return new Promise((resolve, reject) => {
      existing.addEventListener("load", () => resolve(), { once: true });
      existing.addEventListener("error", () => reject(new Error("Captcha indisponible.")), {
        once: true,
      });
    });
  }
  return new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = src;
    script.async = true;
    script.defer = true;
    script.addEventListener(
      "load",
      () => {
        script.dataset.loaded = "true";
        resolve();
      },
      { once: true },
    );
    script.addEventListener("error", () => reject(new Error("Captcha indisponible.")), {
      once: true,
    });
    document.head.appendChild(script);
  });
}

export function CaptchaWidget({
  provider,
  siteKey,
  onToken,
}: {
  provider: Provider;
  siteKey: string;
  onToken: (token: string | null) => void;
}) {
  const container = useRef<HTMLDivElement>(null);
  const widget = useRef<string | number | null>(null);

  useEffect(() => {
    let cancelled = false;
    if (!provider || provider === "none" || !siteKey) {
      onToken(null);
      return;
    }
    loadScript(provider)
      .then(() => {
        if (cancelled || !container.current) return;
        const api = provider === "hcaptcha" ? window.hcaptcha : window.turnstile;
        if (!api) return;
        widget.current = api.render(container.current, {
          sitekey: siteKey,
          theme: "dark",
          callback: (token) => onToken(token),
          "expired-callback": () => onToken(null),
          "error-callback": () => onToken(null),
        });
      })
      .catch(() => onToken(null));
    return () => {
      cancelled = true;
      onToken(null);
    };
    // The token callback is intentionally read once per widget instance.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [provider, siteKey]);

  if (!provider || provider === "none" || !siteKey) return null;
  return <div ref={container} className="flex min-h-[65px] justify-center py-1" />;
}
