import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { openGraphLocale } from "@/i18n/locale";
import { listProblems } from "@/lib/api/problems";
import { EmptyState } from "./_components/empty-state";
import { ProblemList } from "./_components/problem-list";

export async function generateMetadata(): Promise<Metadata> {
  const t = await getTranslations();
  const title = t("HomePage.title");
  const siteName = t("Metadata.siteName");
  const description = t("HomePage.description");
  return {
    // The layout's title template only reaches child segments, not this page.
    title: { absolute: `${title} | ${siteName}` },
    description,
    alternates: { canonical: "/" },
    openGraph: {
      type: "website",
      url: "/",
      siteName,
      locale: openGraphLocale,
      title,
      description,
    },
  };
}

export default async function HomePage() {
  const [problems, t] = await Promise.all([
    listProblems(),
    getTranslations("HomePage"),
  ]);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("heading")}</h1>
        <p>{t("intro")}</p>
      </header>
      {problems.length === 0 ? (
        <EmptyState />
      ) : (
        <ProblemList problems={problems} />
      )}
    </main>
  );
}
