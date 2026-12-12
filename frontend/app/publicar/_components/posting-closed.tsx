import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import type { PostingState, Wait } from "@/lib/api/problems";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { PostingRefused } from "./posting-refused";

type Refusal = NonNullable<PostingState["refusal"]>;

// What replaces the form while the Member may not post: the block, or the cap reached and the
// wait the API rounded up, then the way back to the list. A page merely requested had no text
// to lose; one a refused post came back to (`refused`) says first that the post was not
// published and that Back recovers it.
export async function PostingClosed({
  refusal,
  wait,
  refused,
}: {
  refusal: Refusal;
  wait: Wait | null;
  refused: boolean;
}) {
  const t = await getTranslations("PostingPage.closed");
  const waitCopy =
    wait === null
      ? ""
      : "minutes" in wait
        ? t("minutes", { count: wait.minutes })
        : t("hours", { count: wait.hours });

  const copy: Record<Refusal, { heading?: string; message: ReactNode }> = {
    blocked: {
      message: t.rich("blocked", {
        email: OPERATOR_EMAIL,
        contact: (chunks: ReactNode) => (
          <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
        ),
      }),
    },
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
    <>
      {refused && <PostingRefused />}
      <div className="posting-summary" role="status">
        {heading && <h2>{heading}</h2>}
        <p>{message}</p>
        <p>
          <Link href="/">{t("toList")}</Link>
        </p>
      </div>
    </>
  );
}
