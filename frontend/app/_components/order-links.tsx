import Link from "next/link";
import { getTranslations } from "next-intl/server";

// The two orders of the list, each a link to its own address, so either can be shared; the
// current one is bold and marked for assistive technology.
export async function OrderLinks({ byVotes }: { byVotes: boolean }) {
  const t = await getTranslations("HomePage.orders");
  return (
    <nav className="list-order" aria-label={t("label")}>
      <Link href="/" aria-current={byVotes ? undefined : "page"}>
        {t("newest")}
      </Link>
      <Link href="/?orden=votos" aria-current={byVotes ? "page" : undefined}>
        {t("mostVoted")}
      </Link>
    </nav>
  );
}
