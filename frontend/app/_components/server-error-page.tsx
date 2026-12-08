"use client";

import Link from "next/link";
import { useTranslations } from "next-intl";

// The Spanish 500 page, shared by error.tsx (inside the root layout) and global-error.tsx
// (when the root layout itself fails). `reference` is the code a visitor quotes when reporting
// the error; it matches the error's log line.
export function ServerErrorPage({ reference }: { reference?: string }) {
  const t = useTranslations("ServerError");
  return (
    <main className="page server-error">
      <title>{t("title")}</title>
      <meta name="robots" content="noindex" />
      <p className="server-error-status">{t("status")}</p>
      <h1>{t("title")}</h1>
      <p>{t("body")}</p>
      {reference && (
        <p className="server-error-reference">
          {t("reference")} <code>{reference}</code>
        </p>
      )}
      <Link href="/">{t("home")}</Link>
    </main>
  );
}
