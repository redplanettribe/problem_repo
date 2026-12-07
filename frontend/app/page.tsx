import type { Metadata } from "next";
import { getFormatter, getTranslations } from "next-intl/server";
import { openGraphLocale } from "@/i18n/locale";
import { api } from "@/lib/api";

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

async function listProblems() {
  // A network failure rejects; an error status is thrown here. Either way the error page
  // renders, because an empty list would claim there are no Problems.
  const { data, response } = await api.GET("/api/v1/problems", {
    cache: "no-store",
  });
  if (!data) {
    throw new Error(`GET /api/v1/problems answered ${response.status}`);
  }
  return data.items;
}

export default async function HomePage() {
  const [problems, t, format] = await Promise.all([
    listProblems(),
    getTranslations("HomePage"),
    getFormatter(),
  ]);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("heading")}</h1>
        <p>{t("intro")}</p>
      </header>
      {problems.length === 0 ? (
        <section className="empty-state" aria-labelledby="empty-state-title">
          <svg
            className="empty-state-icon"
            viewBox="0 0 48 48"
            aria-hidden="true"
            focusable="false"
          >
            <rect x="8" y="6" width="32" height="36" rx="4" />
            <path d="M16 18h16M16 26h16M16 34h8" />
          </svg>
          <h2 id="empty-state-title">{t("empty.title")}</h2>
          <p>{t("empty.body")}</p>
        </section>
      ) : (
        <ol className="problem-list">
          {problems.map((problem) => (
            <li key={problem.id}>
              <article className="problem">
                <h2>{problem.title}</h2>
                <p>{problem.description}</p>
                <p className="problem-date">
                  <time dateTime={problem.createdAt}>
                    {t("publishedOn", {
                      date: format.dateTime(new Date(problem.createdAt), {
                        dateStyle: "long",
                      }),
                    })}
                  </time>
                </p>
              </article>
            </li>
          ))}
        </ol>
      )}
    </main>
  );
}
