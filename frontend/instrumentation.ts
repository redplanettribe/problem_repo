import { siteUrl } from "@/lib/site-url";

// Runs once when the server starts: in production it refuses to start without a valid
// `SITE_URL` (domain decision #26) instead of serving pages with wrong canonical URLs.
export function register() {
  if (process.env.NEXT_RUNTIME === "nodejs") {
    try {
      siteUrl();
    } catch (error) {
      console.error(error);
      process.exit(1);
    }
  }
}
