import type { NextConfig } from "next";
import createNextIntlPlugin from "next-intl/plugin";

import { apiInternalUrl } from "./lib/api-internal-url";

const nextConfig: NextConfig = {
  output: "standalone",
  // Put metadata in <head> for every crawler instead of streaming it (ADR 0001).
  htmlLimitedBots: /.*/,
  images: { unoptimized: true },
  // The project writes its own agent instructions; `next dev` must not add an AGENTS.md to
  // the checkout.
  agentRules: false,
  experimental: { agentUpgrade: false },
  // Browsers call the API at same-origin /api; Next forwards it to Rust (ADR 0003).
  async rewrites() {
    return [
      { source: "/api/:path*", destination: `${apiInternalUrl}/api/:path*` },
    ];
  },
};

// Finds the request configuration in i18n/request.ts.
const withNextIntl = createNextIntlPlugin();

export default withNextIntl(nextConfig);
