import Link from "next/link";
import { getTranslations } from "next-intl/server";
import {
  PostingBlocked,
  problemLimitInWords,
} from "@/components/posting-limits";
import type { PostingState, Wait } from "@/lib/api/problems";
import { listPath } from "@/lib/list-address";

type Refusal = NonNullable<PostingState["refusal"]>;

// What replaces the form while the Member may not post: the block, or the cap reached and the
// wait the API rounded up, then the way back to the list. Nothing to write in means no text to
// lose; a post refused on its way here is the page's to tell of.
export async function PostingClosed({
  refusal,
  wait,
}: {
  refusal: Refusal;
  wait: Wait | null;
}) {
  const t = await getTranslations("PostingPage.closed");
  const headings: Partial<Record<Refusal, string>> = {
    siteWide: t("siteWideHeading"),
    firstDay: t("dailyHeading"),
    perDay: t("dailyHeading"),
  };
  const heading = headings[refusal];
  const message =
    refusal === "blocked" ? (
      <PostingBlocked />
    ) : (
      await problemLimitInWords(refusal, wait)
    );

  return (
    <div className="posting-summary" role="status">
      {heading && <h2>{heading}</h2>}
      <p>{message}</p>
      <p>
        <Link href={listPath()}>{t("toList")}</Link>
      </p>
    </div>
  );
}
