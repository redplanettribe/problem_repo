import Link from "next/link";
import { useTranslations } from "next-intl";

// Not async and without "use client", so the root layout renders it on the server and
// global-error.tsx, which replaces the layout, can import it too.
export function SiteFooter() {
  const t = useTranslations("Footer");
  return (
    <footer className="site-footer">
      <Link href="/privacidad">{t("privacy")}</Link>
      <Link href="/normas">{t("postingRules")}</Link>
    </footer>
  );
}
