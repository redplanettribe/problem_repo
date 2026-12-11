import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations("NotFound");
  return { title: t("title") };
}

// The Spanish 404 page, for an address that leads nowhere and for every notFound() a page
// calls. It names no Problem, so an address that once led to one looks as if nothing was ever
// there.
export default async function NotFound() {
  const t = await getTranslations("NotFound");
  return (
    <main className="page">
      <h1>{t("title")}</h1>
      <p>{t("body")}</p>
      <Link href="/">{t("home")}</Link>
    </main>
  );
}
