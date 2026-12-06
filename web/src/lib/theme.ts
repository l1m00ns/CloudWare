import type { CSSProperties } from "react";
import type { StoreTheme } from "./types";

export const FONT_STACKS: Record<string, string> = {
  manrope: "'Manrope Variable', 'Avenir Next', ui-sans-serif, system-ui, sans-serif",
  inter: "Inter, 'Segoe UI', ui-sans-serif, system-ui, sans-serif",
  "space-grotesk": "'Space Grotesk', 'Avenir Next', ui-sans-serif, sans-serif",
  "dm-sans": "'DM Sans', 'Avenir Next', ui-sans-serif, sans-serif",
  playfair: "Playfair Display, Georgia, 'Times New Roman', serif",
  "jetbrains-mono": "'JetBrains Mono', ui-monospace, monospace",
  system: "ui-sans-serif, system-ui, -apple-system, sans-serif",
};

export const FONT_OPTIONS: [string, string][] = [
  ["manrope", "Manrope"],
  ["inter", "Inter"],
  ["space-grotesk", "Space Grotesk"],
  ["dm-sans", "DM Sans"],
  ["playfair", "Playfair Display"],
  ["jetbrains-mono", "JetBrains Mono"],
  ["system", "Système"],
];

export function themeVars(theme: StoreTheme): CSSProperties {
  return {
    "--cw-bg": theme.background,
    "--cw-surface": theme.surface,
    "--cw-text": theme.text,
    "--cw-muted": theme.muted,
    "--cw-accent": theme.accent,
    "--cw-accent-2": theme.accent_2,
    "--cw-border": theme.border,
    "--cw-radius": `${theme.radius}px`,
    "--cw-cols": String(theme.grid_columns),
  } as CSSProperties;
}

export function backgroundStyle(theme: StoreTheme): CSSProperties {
  const image =
    theme.background_style === "aurora"
      ? `radial-gradient(circle at 18% 0%, ${theme.accent}40, transparent 42%), radial-gradient(circle at 85% 12%, ${theme.accent_2}30, transparent 38%)`
      : theme.background_style === "mesh"
        ? `radial-gradient(at 10% 10%, ${theme.accent}2e, transparent 50%), radial-gradient(at 90% 80%, ${theme.accent_2}26, transparent 45%)`
        : theme.background_style === "grid"
          ? `linear-gradient(${theme.border}66 1px, transparent 1px), linear-gradient(90deg, ${theme.border}66 1px, transparent 1px)`
          : "none";
  return {
    backgroundImage: image,
    backgroundSize: theme.background_style === "grid" ? "32px 32px" : "auto",
  };
}

/** Pick black or white text for a colored button/background. */
export function readableOn(hex: string): string {
  const value = hex.replace("#", "");
  const full =
    value.length === 3
      ? value
          .split("")
          .map((char) => char + char)
          .join("")
      : value;
  const number = Number.parseInt(full, 16);
  if (!Number.isFinite(number) || full.length !== 6) return "#ffffff";
  const r = (number >> 16) & 255;
  const g = (number >> 8) & 255;
  const b = number & 255;
  const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  return luminance > 0.62 ? "#071018" : "#ffffff";
}

export function headingFont(theme: StoreTheme): string {
  return FONT_STACKS[theme.heading_font] ?? FONT_STACKS.manrope;
}

export function bodyFont(theme: StoreTheme): string {
  return FONT_STACKS[theme.body_font] ?? FONT_STACKS.manrope;
}
