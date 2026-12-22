import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { ProblemList } from "@/components/problem-list";
import { SolutionList } from "@/components/solution-list";
import { VoteBlockedNotice } from "@/components/vote-blocked-notice";
import { currentMember } from "@/lib/api/members";
import { SOLUTION_POSTING_PATH } from "@/lib/api/solutions";
import type { VotedFrom } from "@/lib/api/votes";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { isKeyOf } from "@/lib/is-key-of";
import { listAt, listPath, redirectOldListAddress } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";
import { solutionListAt, solutionListPath } from "@/lib/solution-list-address";
import { HomeSection } from "./_components/home-section";

// The two outcomes of a removal, each with the notice of the kind of post removed.
const REMOVED_NOTICES = {
  "problema-eliminado": "notices.problemRemoved",
  "solucion-eliminada": "notices.solutionRemoved",
} as const;

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

// How many posts each section shows: the first of its list by Votes.
const SHOWN = 6;

// What the pill of every card here sends, so that the API returns to this page, at the card.
const FROM_HOME: VotedFrom = { desde: "inicio" };

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  // Here too, so an old address of the list redirects before the page renders anything.
  redirectOldListAddress(await searchParams);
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

// The home page: the six most voted Problems and the six most voted Solutions, newest first among
// equals, in two sections of the same shape (spec #402). The cards are the lists', and a press of
// a pill comes back here. Logged out, a pill leads to the login that comes back to its post.
export default async function HomePage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const query = await searchParams;
  redirectOldListAddress(query);
  const [problems, solutions, member, t, tPosting] = await Promise.all([
    listAt({ order: "votes" }, 1),
    solutionListAt("votes", 1),
    currentMember(),
    getTranslations("HomePage"),
    getTranslations("PostingLinks"),
  ]);
  // Where the API lands a Member who just removed a Problem or a Solution they posted, consent or
  // not: the notice that it worked is theirs to read, so a Member on an older consent is let
  // through with this outcome and sent to the re-consent page without it (lib/consent.ts). Typed by hand, the
  // address lets them read the page and no more, as their own Public page does: a Vote pressed
  // from it still lands on the re-consent page.
  const removed = isKeyOf(REMOVED_NOTICES, query.aviso)
    ? REMOVED_NOTICES[query.aviso]
    : null;
  requireCurrentConsentUnlessTheirs(member, removed !== null);

  // The API sends a person here just after they became a Member, naming which of the two ways
  // it happened, just after they removed a post of theirs, and just after they left the
  // site; the Username comes from the API, never from the URL. With an outcome this page does
  // not know, or one that does not fit whether somebody is logged in, there is no message.
  let notice: string | undefined;
  if (member && query.aviso === "bienvenida") {
    notice = t("notices.welcome", { username: member.username });
  } else if (member && query.aviso === "existente") {
    notice = t("notices.alreadyMember", { username: member.username });
  } else if (member && removed !== null) {
    notice = t(removed);
  } else if (!member && query.aviso === "despedida") {
    notice = t("notices.left");
  }
  // The API sends a Blocked Member back here with `error=voto-bloqueado` when it refused their
  // press of a pill. A Vote cast or withdrawn has no notice: the pill's new state and count say it.
  const voteBlocked = member !== null && query.error === "voto-bloqueado";

  const loggedIn = member !== null;

  return (
    <main className="page home-page">
      {notice && (
        <p className="form-status" role="status">
          {notice}
        </p>
      )}
      {voteBlocked && <VoteBlockedNotice />}
      <header className="page-header">
        <h1>{t("heading")}</h1>
        <p>{t("intro")}</p>
      </header>
      <div className="home-sections">
        <HomeSection
          kind="problems"
          listHref={listPath()}
          postHref="/publicar"
          postLabel={tPosting("problem")}
          isEmpty={problems.items.length === 0}
        >
          <ProblemList
            problems={problems.items.slice(0, SHOWN)}
            loggedIn={loggedIn}
            from={FROM_HOME}
            heading="h3"
          />
        </HomeSection>
        <HomeSection
          kind="solutions"
          listHref={solutionListPath()}
          postHref={SOLUTION_POSTING_PATH}
          postLabel={tPosting("solution")}
          isEmpty={solutions.items.length === 0}
        >
          <SolutionList
            solutions={solutions.items.slice(0, SHOWN)}
            loggedIn={loggedIn}
            from={FROM_HOME}
            heading="h3"
          />
        </HomeSection>
      </div>
    </main>
  );
}
