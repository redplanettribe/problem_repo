import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { CategoryRow } from "@/components/category-row";
import { OrderLinks } from "@/components/order-links";
import { PageLinks } from "@/components/page-links";
import { PostingLinks } from "@/components/posting-links";
import type { Category } from "@/lib/api/problems";
import type { VotedPost } from "@/lib/api/votes";
import type { ListView } from "@/lib/list-address";
import { lastPageOf } from "@/lib/page-number";

/**
 * What the list of Problems and the list of Solutions share: the heading, the row of Categories,
 * the order links, the cards and the page links. Each list gives its own words, its cards and `pathOf`, the
 * address of a page of one of its views, so every link stays within that list and keeps the rest
 * of `view`.
 *
 * Narrowed by a Category, its name is the heading and the intro goes; narrowed by a Tag, a line
 * under the heading names it with a link that takes it off.
 */
export async function ListFrame({
  post,
  view,
  page,
  list,
  pathOf,
  categories,
  heading,
  intro,
  notices,
  empty,
  children,
}: {
  /** The kind of post listed. */
  post: VotedPost;
  view: ListView;
  page: number;
  list: {
    category: Category | null;
    tag: string | null;
    total: number;
    perPage: number;
  };
  pathOf: (view: ListView, page?: number) => string;
  /** The Categories the row links to, in their order. */
  categories: Category[];
  /** The heading and the line under it of the list no Category narrows. */
  heading: string;
  intro: string;
  /** What is said above the heading. */
  notices?: ReactNode;
  /** What stands for the cards when the list has none. */
  empty: ReactNode;
  /** The cards. */
  children: ReactNode;
}) {
  const t = await getTranslations("ListFrame");
  return (
    <main className="page">
      {notices}
      <header className="page-header list-header">
        <div>
          <h1>{list.category?.name ?? heading}</h1>
          {list.category === null && <p>{intro}</p>}
          {list.tag !== null && (
            <p className="list-narrowed-by">
              {t.rich("byTag", {
                tag: list.tag,
                remove: (text) => (
                  <Link href={pathOf({ ...view, tag: undefined })}>{text}</Link>
                ),
              })}
            </p>
          )}
        </div>
        <PostingLinks />
      </header>
      <CategoryRow
        categories={categories}
        chosen={view.category}
        pathOf={(category) => pathOf({ ...view, category })}
      />
      {list.total === 0 ? (
        empty
      ) : (
        <>
          <OrderLinks post={post} view={view} pathOf={pathOf} />
          {children}
          <PageLinks
            page={page}
            last={lastPageOf(list)}
            pathOf={(to) => pathOf(view, to)}
          />
        </>
      )}
    </main>
  );
}
