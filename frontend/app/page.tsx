import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { listProblems } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { siteOpenGraph } from "@/lib/open-graph";
import { EmptyState } from "./_components/empty-state";
import { ProblemList } from "./_components/problem-list";

export async function generateMetadata(): Promise<Metadata> {
  const [t, openGraph] = await Promise.all([
    getTranslations(),
    siteOpenGraph(),
  ]);
  const title = t("HomePage.title");
  const siteName = t("Metadata.siteName");
  const description = t("HomePage.description");
  return {
    // The layout's title template only reaches child segments, not this page.
    title: { absolute: `${title} | ${siteName}` },
    description,
    alternates: { canonical: "/" },
    openGraph: {
      ...openGraph,
      type: "website",
      url: "/",
      title,
      description,
    },
  };
}

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export default async function HomePage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const [problems, member, query, t] = await Promise.all([
    listProblems(),
    currentMemberWithCurrentConsent(),
    searchParams,
    getTranslations("HomePage"),
  ]);

  // The API sends a person here just after they became a Member, naming which of the two ways
  // it happened, and just after they left the site; the Username comes from the API, never from
  // the URL. With an outcome this page does not know, or one that does not fit whether somebody
  // is logged in, there is no message.
  let notice: string | undefined;
  if (member && query.aviso === "bienvenida") {
    notice = t("notices.welcome", { username: member.username });
  } else if (member && query.aviso === "existente") {
    notice = t("notices.alreadyMember", { username: member.username });
  } else if (!member && query.aviso === "despedida") {
    notice = t("notices.left");
  }

  return (
    <main className="page">
      {notice && (
        <p className="form-status" role="status">
          {notice}
        </p>
      )}
      <header className="page-header list-header">
        <div>
          <h1>{t("heading")}</h1>
          <p>{t("intro")}</p>
        </div>
        {/* Also the empty list's call to action, so the empty state needs no button of its own. */}
        <Link className="button" href="/publicar">
          {t("post")}
        </Link>
      </header>
      {problems.length === 0 ? (
        <EmptyState />
      ) : (
        <ProblemList problems={problems} />
      )}
    </main>
  );
}
