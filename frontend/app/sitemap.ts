import type { MetadataRoute } from "next";
import { siteUrl } from "@/lib/site-url";

// Read SITE_URL on each request, not at build time, so the image stays host-agnostic.
export const dynamic = "force-dynamic";

export default function sitemap(): MetadataRoute.Sitemap {
  // Problems have no pages of their own yet; the home page lists them. Pages behind a login
  // stay out.
  return [
    { url: new URL("/", siteUrl()).href, changeFrequency: "daily" },
    { url: new URL("/privacidad", siteUrl()).href },
  ];
}
