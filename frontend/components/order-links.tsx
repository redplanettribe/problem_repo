import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { VotedPost } from "@/lib/api/votes";
import type { ListView } from "@/lib/list-address";

// The two orders of a list, of Problems or of Solutions, each a link to its own address, which
// `pathOf` builds, so either can be shared; the current one is bold and marked for assistive
// technology. Each keeps the rest of the list's view and leads to its first page, since another
// order has other posts on each page. `post` is the kind listed, which the words agree with.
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
    <nav className="list-order" aria-label={t("label")}>
      <Link
        href={pathOf({ ...view, order: "newest" })}
        aria-current={byVotes ? undefined : "page"}
      >
        {t("newest")}
      </Link>
      <Link
        href={pathOf({ ...view, order: "votes" })}
        aria-current={byVotes ? "page" : undefined}
      >
        {t("mostVoted", { post })}
      </Link>
    </nav>
  );
}
