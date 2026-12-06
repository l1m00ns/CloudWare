export interface User {
  id: string;
  email: string;
  name: string;
  role: string;
}

export interface Store {
  id: string;
  owner_id?: string;
  name: string;
  slug: string;
  description: string;
  currency: string;
  support_email: string | null;
  logo_url: string | null;
  brand_color: string;
  status: "active" | "paused";
  stripe_publishable_key: string | null;
  stripe_configured: boolean;
  manual_instructions: string | null;
  paypal_client_id?: string | null;
  paypal_webhook_id?: string | null;
  paypal_mode?: string;
  paypal_configured?: boolean;
  mollie_configured?: boolean;
  coinbase_configured?: boolean;
  smtp_host?: string | null;
  smtp_port?: number | null;
  smtp_username?: string | null;
  smtp_from_email?: string | null;
  smtp_from_name?: string | null;
  smtp_security?: string;
  smtp_configured?: boolean;
  email_order_enabled?: boolean;
  email_delivery_enabled?: boolean;
  captcha_provider?: "none" | "turnstile" | "hcaptcha";
  captcha_site_key?: string | null;
  captcha_configured?: boolean;
  discord_configured?: boolean;
  telegram_configured?: boolean;
  telegram_chat_id?: string | null;
  support_widget_enabled?: boolean;
  embed_enabled?: boolean;
  theme_preset?: string;
  custom_css_bytes?: number;
  payment_methods?: string[];
  created_at: string;
  updated_at?: string;
}

export interface Session {
  user: User;
  csrf_token: string;
  stores: Store[];
}

export type DeliveryType =
  | "license_keys"
  | "generated_license"
  | "file"
  | "static"
  | "dynamic";

export interface Variant {
  id: string;
  product_id: string;
  name: string;
  sku: string | null;
  price_cents: number;
  currency: string;
  stock: number | null;
  stock_available: number | null;
  pool_count: number;
  delivery_type: DeliveryType;
  static_content: string | null;
  file_id: string | null;
  file_name: string | null;
  license_app_id: string | null;
  license_app_name: string | null;
  license_duration_hours: number | null;
  license_max_devices: number;
  license_features: string[];
  dynamic_url: string | null;
  max_downloads: number;
  download_expiry_hours: number;
  sort_order: number;
  active: boolean;
  created_at: string;
}

export interface Product {
  id: string;
  store_id: string;
  name: string;
  slug: string;
  description: string;
  status: "active" | "draft" | "archived";
  image_url?: string | null;
  external_source?: string | null;
  external_id?: string | null;
  featured?: boolean;
  variants: Variant[];
  sales: number;
  created_at: string;
  updated_at: string;
}

export interface ProductFile {
  id: string;
  name: string;
  original_name: string;
  content_type: string;
  size_bytes: number;
  sha256: string;
  created_at: string;
}

export type OrderStatus =
  | "pending"
  | "fulfilling"
  | "fulfilled"
  | "refunded"
  | "cancelled"
  | "failed";

export interface Order {
  id: string;
  store_id?: string;
  number: string;
  customer_email: string;
  customer_name: string;
  status: OrderStatus;
  currency: string;
  total_cents: number;
  subtotal_cents?: number;
  discount_cents?: number;
  payment_method: string;
  payment_url: string | null;
  coupon_code?: string | null;
  notes?: string;
  created_at: string;
  paid_at: string | null;
  fulfilled_at: string | null;
}

export interface OrderItem {
  id: string;
  product_id: string;
  variant_id: string;
  product_name: string;
  variant_name: string;
  delivery_type: DeliveryType;
  unit_price_cents: number;
  quantity: number;
  total_cents: number;
}

export interface Delivery {
  id: string;
  order_item_id: string;
  kind: string;
  status: string;
  content: string | null;
  download_url: string | null;
  download_count: number;
  max_downloads: number | null;
  expires_at: string | null;
  notes: string | null;
  created_at: string;
}

export interface OrderDetail {
  order: Order;
  items: OrderItem[];
  deliveries: Delivery[];
}

export interface RevenuePoint {
  date: string;
  revenue_cents: number;
  orders: number;
}

export interface TopProduct {
  product_id: string;
  name: string;
  units: number;
  revenue_cents: number;
}

export interface Analytics {
  revenue_cents: number;
  orders: number;
  customers: number;
  average_order_cents: number;
  refunded_cents: number;
  conversion_rate: number;
  views: number;
  active_licenses: number;
  activations: number;
  series: RevenuePoint[];
  top_products: TopProduct[];
}

export interface Application {
  id: string;
  store_id: string;
  name: string;
  slug: string;
  version: string;
  status: "active" | "paused";
  hwid_lock: boolean;
  force_hwid: boolean;
  min_hwid_len: number;
  trial_enabled: boolean;
  trial_days: number;
  update_url: string | null;
  secret_masked: string;
  license_count: number;
  active_licenses: number;
  banned_licenses: number;
  device_count: number;
  live_sessions: number;
  created_at: string;
  updated_at: string;
}

export type LicenseStatus =
  | "inactive"
  | "active"
  | "paused"
  | "banned"
  | "expired"
  | "revoked";

export interface License {
  id: string;
  app_id: string;
  app_name: string;
  key: string | null;
  key_masked: string;
  status: LicenseStatus;
  license_type: string;
  duration_hours: number | null;
  max_devices: number;
  note: string;
  customer_email: string | null;
  order_id: string | null;
  plan: string;
  features: string[];
  activated_at: string | null;
  expires_at: string | null;
  revoked_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface Device {
  id: string;
  license_id: string;
  hwid_masked: string;
  first_seen: string;
  last_seen: string;
}

export interface LicenseSession {
  id: string;
  device_id: string;
  app_version: string | null;
  created_at: string;
  last_seen_at: string;
  expires_at: string;
  revoked_at: string | null;
}

export interface LicenseDetail {
  license: License;
  application: Application;
  devices: Device[];
  sessions: LicenseSession[];
  hwid_resets: {
    id: string;
    actor: string;
    status: string;
    new_hwid_masked: string | null;
    created_at: string;
  }[];
}

export interface Coupon {
  id: string;
  store_id: string;
  code: string;
  discount_type: "percent" | "fixed";
  amount: number;
  min_order_cents: number;
  max_uses: number | null;
  times_used: number;
  active: boolean;
  expires_at: string | null;
  created_at: string;
}

export interface Customer {
  email: string;
  name: string;
  orders: number;
  spent_cents: number;
  last_order: string;
  first_order: string;
}

export interface BlacklistEntry {
  id: string;
  kind: "email" | "domain" | "ip" | "country";
  value: string;
  reason: string;
  created_at: string;
}

export interface ApiKey {
  id: string;
  name: string;
  prefix: string;
  masked: string;
  scopes: string[];
  last_used_at: string | null;
  expires_at: string | null;
  revoked_at: string | null;
  created_at: string;
}

export interface WebhookEndpoint {
  id: string;
  url: string;
  description: string;
  events: string[];
  active: boolean;
  secret_masked: string;
  created_at: string;
}

export interface WebhookDelivery {
  id: string;
  event: string;
  status: string;
  attempts: number;
  response_status: number | null;
  last_error: string | null;
  next_attempt_at: string;
  created_at: string;
  delivered_at: string | null;
  payload: unknown;
}

export interface AppVersion {
  id: string;
  app_id: string;
  version: string;
  channel: string;
  download_url: string;
  notes: string;
  mandatory: boolean;
  created_at: string;
}

export interface AppVariable {
  id: string;
  key: string;
  value: string;
  sensitive: boolean;
  updated_at: string;
}

export interface StorefrontVariant {
  id: string;
  name: string;
  price_cents: number;
  currency: string;
  stock_available: number | null;
  instant: boolean;
  license: boolean;
}

export interface StorefrontProduct {
  id: string;
  name: string;
  slug: string;
  description: string;
  image_url: string | null;
  featured: boolean;
  variants: StorefrontVariant[];
}

export interface ThemeSocialLink {
  label: string;
  url: string;
}

export interface StoreTheme {
  preset: string;
  mode: "dark" | "light";
  background: string;
  surface: string;
  text: string;
  muted: string;
  accent: string;
  accent_2: string;
  border: string;
  body_font: string;
  heading_font: string;
  radius: number;
  button_style: "solid" | "outline" | "soft";
  card_style: "glass" | "solid" | "outline";
  background_style: "aurora" | "mesh" | "grid" | "plain";
  density: "comfortable" | "compact";
  grid_columns: number;
  hero_eyebrow: string;
  hero_title: string;
  hero_subtitle: string;
  hero_image_url: string;
  hero_cta_label: string;
  hero_cta_url: string;
  logo_url: string;
  nav_links: ThemeSocialLink[];
  show_featured: boolean;
  announcement: string;
  announcement_link: string;
  announcement_tone: "accent" | "dark" | "light";
  footer_text: string;
  seo_title: string;
  seo_description: string;
  favicon_emoji: string;
  show_stock: boolean;
  show_search: boolean;
  show_powered_by: boolean;
  socials: ThemeSocialLink[];
}

export interface ThemePreset {
  id: string;
  name: string;
  tagline: string;
  mode: "dark" | "light";
  colors: string[];
  theme: StoreTheme;
}

export interface LaunchCheck {
  id: string;
  label: string;
  status: "pass" | "warn" | "fail";
  detail: string;
  action: string;
  action_label: string;
  required: boolean;
}

export interface LaunchAudit {
  ready: boolean;
  score: number;
  grade: string;
  headline: string;
  goals_remaining: number;
  checks: LaunchCheck[];
  summary: {
    products: number;
    active_products: number;
    publishable_products: number;
    draft_products: number;
    delivery_issues: number;
    missing_images: number;
    open_orders: number;
    integrations: number;
    api_keys: number;
    webhooks: number;
    verified_domains: number;
  };
  generated_at: string;
}

export interface ThemeResponse {
  theme: StoreTheme;
  preset: string;
  custom_css: string;
  presets?: ThemePreset[];
  custom_css_limit?: number;
}

export interface ImportVariant {
  name: string;
  price_cents: number;
  stock: number | null;
  sku: string | null;
}

export interface ImportProduct {
  external_id: string;
  name: string;
  description: string;
  image_url: string | null;
  variants: ImportVariant[];
  warning: string | null;
}

export interface ImportStats {
  products: number;
  variants: number;
  min_price_cents: number;
  max_price_cents: number;
  total_stock: number;
  unlimited_variants: number;
  warnings: number;
}

export interface ImportIntegration {
  provider: string;
  configured: boolean;
  shop_id: string | null;
  status: string;
  last_checked_at: string | null;
  last_error: string | null;
  updated_at: string;
}

export interface ImportProviderInfo {
  id: string;
  name: string;
  requires_shop_id: boolean;
  key_hint: string;
  docs: string;
}

export interface ImportJob {
  id: string;
  provider: string;
  mode: "preview" | "apply";
  status: string;
  conflict_policy?: string;
  products_seen: number;
  created: number;
  updated: number;
  skipped: number;
  failed: number;
  created_at: string;
  report?: unknown;
}

export interface ImportPreviewResponse {
  job_id: string;
  provider: string;
  products: ImportProduct[];
  stats: ImportStats;
  conflict_policy: string;
  dry_run: boolean;
}

export interface ImportApplyResponse {
  job_id: string;
  provider: string;
  status: string;
  created: number;
  updated: number;
  skipped: number;
  failed: number;
  items: {
    name: string;
    external_id: string;
    status: string;
    product_id: string | null;
    variants: number;
    error?: string | null;
  }[];
  conflict_policy: string;
  note: string;
}

export interface Storefront {
  store: {
    id: string;
    name: string;
    slug: string;
    description: string;
    currency: string;
    support_email: string | null;
    logo_url: string | null;
    brand_color: string;
    status: "active" | "paused";
    payment_methods: string[];
    captcha: { provider: string; site_key: string } | null;
    support_enabled: boolean;
    embed_enabled: boolean;
    theme: StoreTheme;
    custom_css: string;
  };
  products: StorefrontProduct[];
}

export interface SupportMessage {
  id: string;
  ticket_id: string;
  author_type: "customer" | "owner" | "system" | "staff";
  author_name: string;
  body: string;
  created_at: string;
}

export interface SupportTicket {
  id: string;
  store_id?: string;
  email: string;
  name: string;
  subject: string;
  status: "open" | "pending" | "closed";
  priority: "low" | "normal" | "high" | "urgent";
  source?: string;
  created_at: string;
  updated_at: string;
  last_message_at: string;
  message_count?: number;
  last_message?: string | null;
}

export interface SupportTicketDetail {
  ticket: SupportTicket;
  messages: SupportMessage[];
}

export interface StoreDomain {
  id: string;
  store_id: string;
  domain: string;
  status: "pending" | "active" | "failed";
  verification_token: string;
  last_checked_at: string | null;
  verified_at: string | null;
  created_at: string;
}

export interface EmailOutboxRow {
  id: string;
  recipient: string;
  subject: string | null;
  kind: string;
  status: string;
  attempts: number;
  last_error: string | null;
  created_at: string;
  sent_at: string | null;
}

export interface AuditLog {
  id: string;
  actor_type: string;
  actor_id: string | null;
  action: string;
  target: string | null;
  metadata: unknown;
  ip_hash: string | null;
  created_at: string;
}

export interface SessionRow {
  id: string;
  current: boolean;
  created_at: string;
  expires_at: string;
  ip_hash: string | null;
  user_agent: string | null;
}

export interface PublicOrder {
  order: Order;
  store: {
    name: string;
    slug: string;
    support_email: string | null;
    brand_color: string;
  };
  items: OrderItem[];
  deliveries: Delivery[];
  payment: {
    method: string;
    checkout_url: string | null;
    instructions: string | null;
  };
  access_token: string | null;
  order_url: string | null;
}
