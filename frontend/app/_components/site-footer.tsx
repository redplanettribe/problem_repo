import Link from "next/link";
import { useTranslations } from "next-intl";

// Not async and without "use client", so the root layout renders it on the server and
// global-error.tsx, which replaces the layout, can import it too. The site's name, which the
// header no longer holds, is plain text here, so every page says which site it is (spec #383).
export function SiteFooter() {
  const t = useTranslations();
  return (
    <footer className="site-footer">
      <span>{t("Metadata.siteName")}</span>
      <Link href="/privacidad">{t("Footer.privacy")}</Link>
      <Link href="/normas">{t("Footer.postingRules")}</Link>
    </footer>
  );
}
