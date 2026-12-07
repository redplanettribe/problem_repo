// The canonical origin of the site, from the server-only `SITE_URL` (domain decision #26). It
// has no NEXT_PUBLIC_ prefix, so it is read at runtime and never inlined into a client bundle;
// the image stays host-agnostic. It feeds `metadataBase`, `sitemap.xml` and `robots.txt`.
const developmentDefault = "http://localhost:3000";

export function siteUrl(): URL {
  const value = process.env.SITE_URL;
  if (!value) {
    if (process.env.NODE_ENV === "production") {
      throw new Error(
        "SITE_URL must be set in production, e.g. https://example.org",
      );
    }
    return new URL(developmentDefault);
  }
  return new URL(value);
}
