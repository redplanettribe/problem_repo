import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { PageLinks } from "@/components/page-links";
import { ProblemList } from "@/components/problem-list";
import { SolutionList } from "@/components/solution-list";
import type { ProblemSearchResults } from "@/lib/api/problems";
import type { SolutionSearchResults } from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { listPath } from "@/lib/list-address";
import { pageNumber } from "@/lib/page-number";
import {
  type KindResults,
  type SearchKind,
  exactMatches,
  lastSearchPage,
  searchAt,
  searchKindOf,
  searchProblemsAt,
  searchSolutionsAt,
  searchPath,
  searchedWordsOf,
} from "@/lib/search-address";
import {
  SEARCHED_WORDS_MAX,
  SEARCH_FIELD,
  SEARCH_PATH,
} from "@/lib/searched-words";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

type Search = {
  words: string;
  page: number;
  found: {
    problems: ProblemSearchResults;
    solutions: SolutionSearchResults;
    shown: KindResults;
  } | null;
};

/**
 * What the address asks for: the words typed, the kind and the page. With no words the page asks
 * the API nothing, and has its one page.
 *
 * Both kinds are searched for their first page, which gives the line of counts and the rule that
 * picks the kind when `tipo` names none: Solutions only when no Problem matches exactly and at
 * least one Solution does, so words that match only Solutions do not open on an empty list. The
 * page is the shown kind's, each kind paged on its own.
 */
async function searchOf(searchParams: SearchParams): Promise<Search> {
  const query = await searchParams;
  const page = pageNumber(query.pagina);
  const words = searchedWordsOf(query[SEARCH_FIELD]);
  if (words === "") {
    if (page > 1) notFound();
    return { words, page, found: null };
  }
  const [problems, solutions] = await Promise.all([
    searchProblemsAt(words, 1),
    searchSolutionsAt(words, 1),
  ]);
  // Words that clean to nothing, such as a few spaces, are the page with no words too.
  if (problems.query === "") {
    if (page > 1) notFound();
    return { words, page, found: null };
  }
  const kind =
    searchKindOf(query.tipo) ??
    (exactMatches(problems) === 0 && exactMatches(solutions) > 0
      ? "solutions"
      : "problems");
  const shown: KindResults =
    page > 1
      ? await searchAt(words, kind, page)
      : kind === "problems"
        ? { kind, results: problems }
        : { kind, results: solutions };
  return {
    words,
    page,
    found: {
      problems,
      solutions,
      shown,
    },
  };
}

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  const [{ found }, t] = await Promise.all([
    searchOf(searchParams),
    getTranslations("SearchPage"),
  ]);
  return {
    title: found
      ? t("resultsTitle", { query: found.shown.results.query })
      : t("emptyTitle"),
    // Every search is a page of its own, endlessly many: search engines index none of them and
    // follow their links to the Problems and the Solutions (ADR 0018), with the canonical at the
    // list of Problems.
    robots: { index: false, follow: true },
    alternates: { canonical: listPath() },
  };
}

// The results of a search, in one column as a Public page is: the words as a heading, the line
// of counts of both kinds, each a link to its own results, then the shown kind's cards with the
// page links under them. A Solution's card is the Public page's. The words shown are the API's
// `query`, the words as cleaned, and React writes them as text, never as HTML.
//
// When nothing of the shown kind matches exactly the API may answer similar ones, which come under
// a line saying so with the count still 0 and no page links. When there is none of the shown kind
// at all but there is of the other, the page says so and links to them; on the Problems' side it
// also invites to post the Problem. When neither kind has anything, it offers to post the Problem,
// since that is how a person asks for a Solution.
export default async function SearchPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const [{ words, page, found }, member, t] = await Promise.all([
    searchOf(searchParams),
    currentMemberWithCurrentConsent(),
    getTranslations("SearchPage"),
  ]);

  if (!found) {
    return (
      <main className="page">
        <header className="page-header">
          <h1>{t("emptyTitle")}</h1>
          <p>{t("emptyIntro")}</p>
        </header>
        {/* A second box, wider than the header's, for a person who came with nothing typed. */}
        <form
          className="search-page-form"
          method="get"
          action={SEARCH_PATH}
          role="search"
        >
          <label className="visually-hidden" htmlFor="search-page-words">
            {t("label")}
          </label>
          <input
            id="search-page-words"
            type="search"
            name={SEARCH_FIELD}
            maxLength={SEARCHED_WORDS_MAX}
            placeholder={t("placeholder")}
          />
          <button type="submit">{t("search")}</button>
        </form>
      </main>
    );
  }

  const { problems, solutions, shown } = found;
  const { query, similar, items } = shown.results;
  // The kind not shown, which the sentence of an empty side links to: how many of it match
  // exactly, or that similar ones are there.
  const otherKind: SearchKind =
    shown.kind === "problems" ? "solutions" : "problems";
  const other = shown.kind === "problems" ? solutions : problems;
  const seeOther = other.similar
    ? t(
        otherKind === "solutions"
          ? "seeSimilarSolutions"
          : "seeSimilarProblems",
      )
    : t(otherKind === "solutions" ? "seeSolutions" : "seeProblems", {
        count: other.total,
      });
  // One string with its space, so the link follows it with no comment between two text nodes.
  const noneOfShown = t(
    shown.kind === "problems" ? "noProblem" : "noSolution",
    { query },
  );
  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("resultsTitle", { query })}</h1>
      </header>
      {/* Similar results are not matches: they count 0. */}
      <p className="list-counts">
        <Link
          href={searchPath(words, "problems")}
          aria-current={shown.kind === "problems" ? "page" : undefined}
        >
          {t("problems", { count: exactMatches(problems) })}
        </Link>
        {" · "}
        <Link
          href={searchPath(words, "solutions")}
          aria-current={shown.kind === "solutions" ? "page" : undefined}
        >
          {t("solutions", { count: exactMatches(solutions) })}
        </Link>
      </p>
      {items.length === 0 && other.items.length > 0 ? (
        <div className="search-nothing">
          <p className="search-nothing-found">
            {`${noneOfShown} `}
            <Link href={searchPath(words, otherKind)}>{seeOther}</Link>
          </p>
          {/* Only beside the Problems: a Solution is proposed from a Problem's page. */}
          {shown.kind === "problems" && (
            <p>
              {t.rich("postIt", {
                post: (chunks: ReactNode) => (
                  <Link href="/publicar">{chunks}</Link>
                ),
              })}
            </p>
          )}
        </div>
      ) : items.length === 0 ? (
        <div className="search-nothing">
          <p className="search-nothing-found">{t("nothing", { query })}</p>
          <p>{t("askForIt")}</p>
          <p>
            <Link className="button" href="/publicar">
              {t("post")}
            </Link>
          </p>
        </div>
      ) : (
        <>
          {similar && (
            <p className="search-similar">{t("similar", { query })}</p>
          )}
          {/* A pill, pressed here, sends no `desde`, so the API lands on the post's own page:
              returning to /buscar would put the words searched among the places a Vote
              returns to. Logged out, it leads to the login that comes back to that post. */}
          {shown.kind === "problems" ? (
            <ProblemList
              problems={shown.results.items}
              loggedIn={member !== null}
            />
          ) : (
            <SolutionList
              solutions={shown.results.items}
              loggedIn={member !== null}
            />
          )}
          <PageLinks
            page={page}
            last={lastSearchPage(shown.results)}
            pathOf={(to) => searchPath(words, shown.kind, to)}
          />
        </>
      )}
    </main>
  );
}
