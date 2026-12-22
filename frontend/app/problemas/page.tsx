import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { EmptyState } from "@/components/empty-state";
import { ListFrame } from "@/components/list-frame";
import { ProblemList } from "@/components/problem-list";
import { VoteBlockedNotice } from "@/components/vote-blocked-notice";
import { listCategories } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { isNarrowed, listOf, listPath, votedInList } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

export async function generateMetadata({
  searchParams,
}: {
  searchParams: SearchParams;
}): Promise<Metadata> {
  // Read here too, so what the API answers 404 for, and a `pagina` past the last page, are the
  // 404 page with its real status, before the page renders anything.
  const [{ view, list }, t, openGraph] = await Promise.all([
    listOf(await searchParams),
    getTranslations("ProblemList"),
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
  // Another order or a later page is the same list, so each list, whole or narrowed, has one
  // canonical address. Search engines index the whole list, and a Category's once it holds a
  // Problem (ADR 0018); an empty one, and any list with a Tag, which a Member typed and nobody
  // reviewed, they only follow to its Problems.
  const canonical = listPath({ category: view.category, tag: view.tag });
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

// The list of every Problem anyone can see, at /problemas, newest first or, at ?orden=votos, by
// Votes; narrowed at ?categoria=<slug> and ?etiqueta=<tag>, alone or together (ADR 0026). It has
// the frame of the list of Solutions, with every Category in its row.
export default async function ProblemListPage({
  searchParams,
}: {
  searchParams: SearchParams;
}) {
  const query = await searchParams;
  const [{ view, page, list }, categories, t, member] = await Promise.all([
    listOf(query),
    listCategories(),
    getTranslations("ProblemList"),
    currentMemberWithCurrentConsent(),
  ]);
  const narrowed = isNarrowed(view);
  // The API sends a Blocked Member back here with `error=voto-bloqueado` when it refused their
  // press of a pill. A Vote cast or withdrawn has no notice: the pill's new state and count say it.
  const voteBlocked = member !== null && query.error === "voto-bloqueado";
  return (
    <ListFrame
      post="Problem"
      view={view}
      page={page}
      list={list}
      pathOf={listPath}
      categories={categories}
      heading={t("heading")}
      intro={t("intro")}
      notices={voteBlocked && <VoteBlockedNotice />}
      empty={
        narrowed ? (
          <EmptyState title={t("narrowed.empty")} />
        ) : (
          <EmptyState title={t("empty.title")} body={t("empty.body")} />
        )
      }
    >
      {/* A press of a pill on the whole list comes back to its page, at the card; on a narrowed
          one it lands on the Problem's page, as in the search results. Logged out, the pill leads
          to the login that comes back to the Problem, or to the list by Votes. */}
      <ProblemList
        problems={list.items}
        loggedIn={member !== null}
        from={narrowed ? undefined : votedInList(view, page)}
        loginPath={
          !narrowed && view.order === "votes"
            ? "/entrar?destino=mas-votados"
            : undefined
        }
      />
    </ListFrame>
  );
}
