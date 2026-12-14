import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { VoteBlockedNotice } from "@/components/vote-blocked-notice";
import { PageLinks } from "@/components/page-links";
import { currentMember } from "@/lib/api/members";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { listAt, listOrderOf, listPath } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";
import { lastPageOf, pageNumber } from "@/lib/page-number";
import { EmptyState } from "./_components/empty-state";
import { OrderLinks } from "./_components/order-links";
import { ProblemList } from "@/components/problem-list";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  const query = await searchParams;
  // Read here too, so a `pagina` that names no page of the list is the 404 page with its real
  // status, as on /buscar, before the page renders anything.
  const [, t, openGraph] = await Promise.all([
    listAt(listOrderOf(query.orden), pageNumber(query.pagina)),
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
    // The list by Votes is the same list in another order, and a later page the same list
    // further on, so `/` is the canonical address of every page in either order.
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

export default async function HomePage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const query = await searchParams;
  // Any `orden` but `votos` is the default order, newest first.
  const view = { order: listOrderOf(query.orden) };
  const byVotes = view.order === "votes";
  const page = pageNumber(query.pagina);
  const [list, member, t] = await Promise.all([
    listAt(view.order, page),
    currentMember(),
    getTranslations("HomePage"),
  ]);
  // Where the API lands a Member who just removed a Problem they posted, consent or not: the
  // notice that it worked is theirs to read, so a Member on an older consent is let through with
  // this outcome and sent to the re-consent page without it (lib/consent.ts). Typed by hand, the
  // address lets them read the list and no more, as their own Public page does: a Vote pressed
  // from it still lands on the re-consent page.
  const removed = query.aviso === "problema-eliminado";
  requireCurrentConsentUnlessTheirs(member, removed);

  // The API sends a person here just after they became a Member, naming which of the two ways
  // it happened, just after they removed a Problem they posted, and just after they left the
  // site; the Username comes from the API, never from the URL. With an outcome this page does
  // not know, or one that does not fit whether somebody is logged in, there is no message.
  let notice: string | undefined;
  if (member && query.aviso === "bienvenida") {
    notice = t("notices.welcome", { username: member.username });
  } else if (member && query.aviso === "existente") {
    notice = t("notices.alreadyMember", { username: member.username });
  } else if (member && removed) {
    notice = t("notices.removed");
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
      {voteBlocked && <VoteBlockedNotice />}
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
      {list.items.length === 0 ? (
        <EmptyState />
      ) : (
        <>
          <OrderLinks view={view} />
          {/* Logged out, the pill leads to the login page, and logging in lands back on the list newest first by
              default, and on the list by Votes with `destino=mas-votados`. */}
          <ProblemList
            problems={list.items}
            loggedIn={member !== null}
            from={byVotes ? "mas-votados" : "lista"}
            loginPath={byVotes ? "/entrar?destino=mas-votados" : "/entrar"}
          />
          <PageLinks
            page={page}
            last={lastPageOf(list)}
            pathOf={(to) => listPath(view, to)}
          />
        </>
      )}
    </main>
  );
}
