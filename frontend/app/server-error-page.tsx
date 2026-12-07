"use client";

import Link from "next/link";
import { useTranslations } from "next-intl";

// The Spanish 500 page, shared by error.tsx (inside the root layout) and global-error.tsx
// (when the root layout itself fails).
export function ServerErrorPage() {
  const t = useTranslations("ServerError");
  return (
    <main className="page server-error">
      <title>{t("title")}</title>
      <meta name="robots" content="noindex" />
      <p className="server-error-status">{t("status")}</p>
      <h1>{t("title")}</h1>
      <p>{t("body")}</p>
      <Link href="/">{t("home")}</Link>
    </main>
  );
}
