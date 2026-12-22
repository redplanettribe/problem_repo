import Link from "next/link";
import { useTranslations } from "next-intl";

// Not async and without "use client", so the root layout renders it on the server and
// global-error.tsx, which replaces the layout, can import it too. The site's name, which the
// header no longer holds, is here, so every page says which site it is (spec #383), and it is the
// way home, since "Problemas" in the header leads to the list (spec #402).
export function SiteFooter() {
  const t = useTranslations();
  return (
    <footer className="site-footer">
      <Link href="/">{t("Metadata.siteName")}</Link>
      <Link href="/privacidad">{t("Footer.privacy")}</Link>
      <Link href="/normas">{t("Footer.postingRules")}</Link>
    </footer>
  );
}
