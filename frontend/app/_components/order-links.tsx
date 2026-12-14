import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { type ListView, listPath } from "@/lib/list-address";

// The two orders of the list, each a link to its own address, so either can be shared; the
// current one is bold and marked for assistive technology. Each keeps the rest of the list's
// view and leads to its first page, since another order has other Problems on each page.
export async function OrderLinks({ view }: { view: ListView }) {
  const t = await getTranslations("HomePage.orders");
  const byVotes = view.order === "votes";
  return (
    <nav className="list-order" aria-label={t("label")}>
      <Link
        href={listPath({ ...view, order: "newest" })}
        aria-current={byVotes ? undefined : "page"}
      >
        {t("newest")}
      </Link>
      <Link
        href={listPath({ ...view, order: "votes" })}
        aria-current={byVotes ? "page" : undefined}
      >
        {t("mostVoted")}
      </Link>
    </nav>
  );
}
