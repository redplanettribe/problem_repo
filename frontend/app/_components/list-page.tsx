import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { CategoryRow } from "@/components/category-row";
import { PageLinks } from "@/components/page-links";
import { ProblemList } from "@/components/problem-list";
import { type ProblemListPage, listCategories } from "@/lib/api/problems";
import { type ListView, listPath } from "@/lib/list-address";
import { lastPageOf } from "@/lib/page-number";
import { EmptyState } from "./empty-state";
import { OrderLinks } from "./order-links";

/**
 * The list of Problems, at `/` and narrowed at /problemas: the heading, the row of Categories,
 * the order links, the cards and the page links. Every link keeps the rest of `view`.
 *
 * Narrowed by a Category, its name is the heading and the intro goes; narrowed by a Tag, a line
 * under the heading names it with a link that takes it off. A press of a pill on a narrowed list
 * lands on the Problem's page, as one in the search results does, since the API sends a Vote
 * back only to the home list in either order.
 */
export async function ListPage({
  view,
  page,
  list,
  loggedIn,
  notices,
}: {
  view: ListView;
  page: number;
  list: ProblemListPage;
  loggedIn: boolean;
  notices?: ReactNode;
}) {
  const [categories, t] = await Promise.all([
    listCategories(),
    getTranslations("HomePage"),
  ]);
  const narrowed = view.category !== undefined || view.tag !== undefined;
  const byVotes = view.order === "votes";
  return (
    <main className="page">
      {notices}
      <header className="page-header list-header">
        <div>
          <h1>{list.category?.name ?? t("heading")}</h1>
          {list.category === null && <p>{t("intro")}</p>}
          {list.tag !== null && (
            <p className="list-narrowed-by">
              {t.rich("narrowed.byTag", {
                tag: list.tag,
                remove: (text) => (
                  <Link href={listPath({ ...view, tag: undefined })}>
                    {text}
                  </Link>
                ),
              })}
            </p>
          )}
        </div>
        {/* Also the empty list's call to action, so the empty state needs no button of its own. */}
        <Link className="button" href="/publicar">
          {t("post")}
        </Link>
      </header>
      <CategoryRow
        categories={categories}
        chosen={view.category}
        pathOf={(category) => listPath({ ...view, category })}
      />
      {list.items.length === 0 ? (
        narrowed ? (
          <EmptyState title={t("narrowed.empty")} />
        ) : (
          <EmptyState title={t("empty.title")} body={t("empty.body")} />
        )
      ) : (
        <>
          <OrderLinks view={view} />
          {/* Logged out, a pill on the home list leads to the login page, and logging in lands
              back on the list newest first by default, and on the list by Votes with
              `destino=mas-votados`; on a narrowed list, to the login that comes back to its
              Problem. */}
          <ProblemList
            problems={list.items}
            loggedIn={loggedIn}
            from={narrowed ? undefined : byVotes ? "mas-votados" : "lista"}
            loginPath={
              narrowed
                ? undefined
                : byVotes
                  ? "/entrar?destino=mas-votados"
                  : "/entrar"
            }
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
