import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { listProblems } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { siteOpenGraph } from "@/lib/open-graph";
import { EmptyState } from "./_components/empty-state";
import { OrderLinks } from "./_components/order-links";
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
    // The list by Votes is the same list in another order, so `/` is its canonical address too.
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
  const query = await searchParams;
  // Any `orden` but `votos` is the default order, newest first.
  const byVotes = query.orden === "votos";
  const [problems, member, t, tVote] = await Promise.all([
    listProblems(byVotes ? "votes" : "newest"),
    currentMemberWithCurrentConsent(),
    getTranslations("HomePage"),
    getTranslations("Vote"),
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
  // The API sends a Blocked Member back here with `error=voto-bloqueado` when it refused their
  // press of a pill. A Vote cast or withdrawn has no notice: the pill's new state and count say it.
  const voteBlocked = member !== null && query.error === "voto-bloqueado";

  return (
    <main className="page">
      {notice && (
        <p className="form-status" role="status">
          {notice}
        </p>
      )}
      {voteBlocked && (
        <p className="form-status" role="status">
          {tVote.rich("blocked", {
            email: OPERATOR_EMAIL,
            contact: (chunks: ReactNode) => (
              <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
            ),
          })}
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
        <>
          <OrderLinks byVotes={byVotes} />
          {/* Logged out, the pill leads to the login page, and logging in lands back on the list newest first by
              default, and on the list by Votes with `destino=mas-votados`. */}
          <ProblemList
            problems={problems}
            loggedIn={member !== null}
            from={byVotes ? "mas-votados" : "lista"}
            loginPath={byVotes ? "/entrar?destino=mas-votados" : "/entrar"}
          />
        </>
      )}
    </main>
  );
}
