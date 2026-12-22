import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { ProblemList } from "@/components/problem-list";
import { SolutionList } from "@/components/solution-list";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  VOTE_ERRORS,
  VoteRefusedNotice,
} from "@/components/vote-refused-notice";
import { currentMember } from "@/lib/api/members";
import type { HomePageError, HomePageNotice } from "@/lib/api/problems";
import type { VotedFrom } from "@/lib/api/votes";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { listAt, redirectOldListAddress } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { solutionListAt } from "@/lib/solution-list-address";
import { HomeSection } from "./_components/home-section";

const ERRORS = {
  ...VOTE_ERRORS,
} as const satisfies OutcomeCopy<HomePageError>;

// Each notice, and who it is for, since anybody can open its address: a `member`; a `remover`, a
// Member who just removed a post of theirs, whatever Privacy notice they consented to; or a
// `visitor`, who is not logged in.
const NOTICES = {
  bienvenida: { copy: "notices.welcome", reader: "member" },
  existente: { copy: "notices.alreadyMember", reader: "member" },
  despedida: { copy: "notices.left", reader: "visitor" },
  "problema-eliminado": { copy: "notices.problemRemoved", reader: "remover" },
  "solucion-eliminada": { copy: "notices.solutionRemoved", reader: "remover" },
} as const satisfies OutcomeCopy<
  HomePageNotice,
  { copy: string; reader: "member" | "remover" | "visitor" }
>;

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
  const [problems, solutions, member, t] = await Promise.all([
    listAt({ order: "votes" }, 1),
    solutionListAt("votes", 1),
    currentMember(),
    getTranslations("HomePage"),
  ]);
  // Where the API lands a Member who just removed a Problem or a Solution they posted, consent or
  // not: the notice that it worked is theirs to read, so a Member on an older consent is let
  // through with this outcome and sent to the re-consent page without it (lib/consent.ts). Typed by hand, the
  // address lets them read the page and no more, as their own Public page does: a Vote pressed
  // from it still lands on the re-consent page.
  const { copy: outcome } = readOutcome(NOTICES, query.aviso);
  requireCurrentConsentUnlessTheirs(member, outcome?.reader === "remover");

  const loggedIn = member !== null;
  // The Username comes from the API, never from the URL. A notice that does not fit whether somebody
  // is logged in is not shown.
  const notice =
    outcome !== null && loggedIn === (outcome.reader !== "visitor")
      ? t(outcome.copy, { username: member?.username ?? "" })
      : null;
  // A Vote cast or withdrawn has no notice: the pill's new state and count say it.
  const refusal = readOutcome(ERRORS, query.error);

  return (
    <main className="page home-page">
      {refusal.unknown && <UnknownRefusal />}
      {notice && (
        <p className="form-status" role="status">
          {notice}
        </p>
      )}
      {refusal.copy && loggedIn && <VoteRefusedNotice copy={refusal.copy} />}
      <header className="page-header">
        <h1>{t("heading")}</h1>
        <p>{t("intro")}</p>
      </header>
      <div className="home-sections">
        <HomeSection kind="problems" isEmpty={problems.items.length === 0}>
          <ProblemList
            problems={problems.items.slice(0, SHOWN)}
            loggedIn={loggedIn}
            from={FROM_HOME}
            heading="h3"
          />
        </HomeSection>
        <HomeSection kind="solutions" isEmpty={solutions.items.length === 0}>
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
