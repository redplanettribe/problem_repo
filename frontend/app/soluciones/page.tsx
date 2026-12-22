import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { EmptyState } from "@/components/empty-state";
import { ListFrame } from "@/components/list-frame";
import { SolutionList } from "@/components/solution-list";
import { VoteBlockedNotice } from "@/components/vote-blocked-notice";
import { listSolutionCategories } from "@/lib/api/solutions";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { isNarrowed, listPath, votedInList } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";
import { solutionListOf, solutionListPath } from "@/lib/solution-list-address";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  // Read here too, so what the API answers 404 for, and a `pagina` past the last page, are the
  // 404 page with its real status, before the page renders anything.
  const [{ view, list }, t, openGraph] = await Promise.all([
    solutionListOf(await searchParams),
    getTranslations("SolutionList"),
    siteOpenGraph(),
  ]);
  let title = t("title");
  if (list.category) {
    title = t("narrowed.categoryTitle", { name: list.category.name });
  } else if (list.tag !== null) {
    title = t("narrowed.tagTitle", { tag: list.tag });
  }
  const description = list.category
    ? t("narrowed.categoryDescription", { name: list.category.name })
    : t("description");
  // As the lists of Problems are (ADR 0026): another order or a later page is the same list, so
  // each has one canonical address, without `orden` or `pagina`. Search engines index the whole list, and a
  // Category's once it holds a Solution; an empty one, and any list with a Tag, they only follow.
  const canonical = solutionListPath({
    category: view.category,
    tag: view.tag,
  });
  const indexed =
    !isNarrowed(view) || (view.tag === undefined && list.total > 0);
  return {
    title,
    description,
    alternates: { canonical },
    ...(indexed ? {} : { robots: { index: false, follow: true } }),
    openGraph: {
      ...openGraph,
      type: "website",
      url: canonical,
      title,
      description,
    },
  };
}

// The list of every Solution anyone can see, at /soluciones, newest first or, at ?orden=votos, by
// Votes, 20 to a page, on the Public page's cards; narrowed at ?categoria=<slug> and ?etiqueta=<tag>, alone or together, to
// those filed under that Category and carrying that Tag themselves (ADR 0027). It has the frame of
// the list of Problems; its row links only the Categories that hold a Solution. A press of a pill
// comes back to the same page of the same list, at the card.
export default async function SolutionListPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const query = await searchParams;
  const [{ view, page, list }, categories, t, member] = await Promise.all([
    solutionListOf(query),
    listSolutionCategories(),
    getTranslations("SolutionList"),
    currentMemberWithCurrentConsent(),
  ]);
  // The API sends a Blocked Member back here with `error=voto-bloqueado`, as to the list of Problems.
  const voteBlocked = member !== null && query.error === "voto-bloqueado";
  return (
    <ListFrame
      post="Solution"
      view={view}
      page={page}
      list={list}
      pathOf={solutionListPath}
      categories={categories}
      heading={t("heading")}
      intro={t("intro")}
      notices={voteBlocked && <VoteBlockedNotice />}
      empty={
        isNarrowed(view) ? (
          <EmptyState title={t("narrowed.empty")} />
        ) : (
          <EmptyState
            title={t("empty.title")}
            body={t("empty.body")}
            action={
              <Link className="button" href={listPath()}>
                {t("empty.toProblems")}
              </Link>
            }
          />
        )
      }
    >
      <SolutionList
        solutions={list.items}
        loggedIn={member !== null}
        from={votedInList(view, page)}
      />
    </ListFrame>
  );
}
