import { cn } from "../lib/utils";

export function LogoMark({ size = 34, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      className={cn("shrink-0", className)}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="cw-mark" x1="4" y1="4" x2="29" y2="29" gradientUnits="userSpaceOnUse">
          <stop stopColor="#22d3ee" />
          <stop offset="1" stopColor="#8b5cf6" />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="9" fill="#070b14" stroke="rgba(148,163,184,0.14)" />
      <path
        d="M9.2 22.1a5.1 5.1 0 0 1-.65-10.16A6.6 6.6 0 0 1 21.6 9.9a4.55 4.55 0 0 1 1.2 9.03v.02H9.2Z"
        fill="url(#cw-mark)"
      />
      <path d="M16.85 13.1 13.2 18.4h2.6l-.55 3.8 4.1-5.6h-2.75l.25-3.5Z" fill="#05070d" />
    </svg>
  );
}

export function Logo({ compact = false, className }: { compact?: boolean; className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <LogoMark />
      {!compact && (
        <span className="text-[17px] font-bold tracking-tight text-mist">
          Cloud<span className="text-neon">Ware</span>
        </span>
      )}
    </span>
  );
}
