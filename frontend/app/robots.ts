import type { MetadataRoute } from "next";
import { siteUrl } from "@/lib/site-url";

// Read SITE_URL on each request, not at build time, so the image stays host-agnostic.
export const dynamic = "force-dynamic";

export default function robots(): MetadataRoute.Robots {
  return {
    // The API behind the /api rewrite is JSON for the page, not content to index.
    rules: { userAgent: "*", allow: "/", disallow: "/api/" },
    sitemap: new URL("/sitemap.xml", siteUrl()).href,
  };
}
