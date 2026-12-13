import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { PageLinks } from "@/components/page-links";
import { ProblemList } from "@/components/problem-list";
import type { ProblemSearchResults } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { pageNumber } from "@/lib/page-number";
import {
  lastSearchPage,
  searchAt,
  searchPath,
  searchedWordsOf,
} from "@/lib/search-address";
import {
  SEARCHED_WORDS_MAX,
  SEARCH_FIELD,
  SEARCH_PATH,
} from "@/lib/searched-words";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

/**
 * What the address asks for: the words typed and the page. With no words the page asks the
 * API nothing, and has its one page; `tipo` is not read while only Problems can be found.
 */
async function searchOf(searchParams: SearchParams): Promise<{
  words: string;
  page: number;
  results: ProblemSearchResults | null;
}> {
  const query = await searchParams;
  const page = pageNumber(query.pagina);
  const words = searchedWordsOf(query[SEARCH_FIELD]);
  if (words === "") {
    if (page > 1) notFound();
    return { words, page, results: null };
  }
  const results = await searchAt(words, page);
  // Words that clean to nothing, such as a few spaces, are the page with no words too.
  return { words, page, results: results.query === "" ? null : results };
}

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  const [{ results }, t] = await Promise.all([
    searchOf(searchParams),
    getTranslations("SearchPage"),
  ]);
  return {
    title: results
      ? t("resultsTitle", { query: results.query })
      : t("emptyTitle"),
    // Every search is a page of its own, endlessly many: search engines index none of them and
    // follow their links to the Problems (ADR 0018), with the canonical at the home list.
    robots: { index: false, follow: true },
    alternates: { canonical: "/" },
  };
}

// The results of a search, in one column as a Public page is: the words as a heading, the line
// of counts, then the home list's cards with the page links under them. The words shown are the
// API's `query`, the words as cleaned, and React writes them as text, never as HTML.
//
// When nothing matches exactly the API may answer similar Problems, which come under a line
// saying so with the count still 0 and no page links; when nothing is similar either, the page
// offers to post the Problem, since that is how a person asks for a Solution.
export default async function SearchPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const [{ words, page, results }, member, t] = await Promise.all([
    searchOf(searchParams),
    currentMemberWithCurrentConsent(),
    getTranslations("SearchPage"),
  ]);

  if (!results) {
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

  const { query, similar, items } = results;
  return (
    <main className="page">
      <header className="page-header">
        <h1 className="search-heading">{t("resultsTitle", { query })}</h1>
      </header>
      {/* One entry while only Problems can be found; "Soluciones (N)" joins it when they can,
          and the two become links to each other. Similar Problems are not matches: 0. */}
      <p className="public-page-counts">
        <strong>{t("problems", { count: similar ? 0 : results.total })}</strong>
      </p>
      {items.length === 0 ? (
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
          {/* Pressed here, a pill sends no `desde`, so the API lands on the Problem's page:
              returning to /buscar would put the words searched among the places a Vote returns
              to. Logged out, it leads to the login that comes back to that Problem. */}
          <ProblemList problems={items} loggedIn={member !== null} />
          <PageLinks
            page={page}
            last={lastSearchPage(results)}
            pathOf={(to) => searchPath(words, to)}
          />
        </>
      )}
    </main>
  );
}
