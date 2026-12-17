import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { PostingBlocked, waitInWords } from "@/components/posting-limits";
import type { PostingState, Wait } from "@/lib/api/problems";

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
  const waitCopy = await waitInWords(wait);

  const copy: Record<Refusal, { heading?: string; message: ReactNode }> = {
    blocked: { message: <PostingBlocked /> },
    siteWide: { heading: t("siteWideHeading"), message: t("siteWide") },
    perMinute: { message: t("perMinute") },
    firstDay: {
      heading: t("dailyHeading"),
      message: t("firstDay", { wait: waitCopy }),
    },
    perDay: {
      heading: t("dailyHeading"),
      message: t("perDay", { wait: waitCopy }),
    },
  };
  const { heading, message } = copy[refusal];

  return (
    <div className="posting-summary" role="status">
      {heading && <h2>{heading}</h2>}
      <p>{message}</p>
      <p>
        <Link href="/">{t("toList")}</Link>
      </p>
    </div>
  );
}
