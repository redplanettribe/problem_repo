import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { VotedPost } from "@/lib/api/votes";
import type { ListView } from "@/lib/list-address";

/** One order of what a page lists: its address, its words, and whether it is the one being read. */
type OrderLink = { href: string; words: string; current: boolean };

/**
 * The orders of a list or of a thread, each a link to its own address, so either can be shared; the
 * current one is bold and marked for assistive technology, and `label` names them to it.
 */
export function OrderNav({
  label,
  links,
}: {
  label: string;
  links: OrderLink[];
}) {
  return (
    <nav className="list-order" aria-label={label}>
      {links.map(({ href, words, current }) => (
        <Link
          key={href}
          href={href}
          aria-current={current ? "page" : undefined}
        >
          {words}
        </Link>
      ))}
    </nav>
  );
}

// The two orders of a list, of Problems or of Solutions, whose addresses `pathOf` builds. Each keeps
// the rest of the list's view and leads to its first page, since another order has other posts on each
// page. `post` is the kind listed, which the words agree with.
export async function OrderLinks({
  post,
  view,
  pathOf,
}: {
  post: VotedPost;
  view: ListView;
  pathOf: (view: ListView) => string;
}) {
  const t = await getTranslations("OrderLinks");
  const byVotes = view.order === "votes";
  return (
    <OrderNav
      label={t("label")}
      links={[
        {
          href: pathOf({ ...view, order: "newest" }),
          words: t("newest"),
          current: !byVotes,
        },
        {
          href: pathOf({ ...view, order: "votes" }),
          words: t("mostVoted", { post }),
          current: byVotes,
        },
      ]}
    />
  );
}
