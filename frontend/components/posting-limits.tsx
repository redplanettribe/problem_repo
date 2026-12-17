import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import type { Wait } from "@/lib/api/problems";
import { OPERATOR_EMAIL } from "@/lib/operator";

/**
 * That a Blocked Member may not post, and whom to write to (ADR 0020): one sentence, so the form
 * at /publicar and the block that proposes a Solution say it the same way.
 */
export async function PostingBlocked() {
  const t = await getTranslations("PostingPage.closed");
  return t.rich("blocked", {
    email: OPERATOR_EMAIL,
    contact: (chunks: ReactNode) => (
      <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
    ),
  });
}

/** The wait of a limit in words, "3 horas"; empty when the API gave none. */
export async function waitInWords(wait: Wait | null): Promise<string> {
  const t = await getTranslations("PostingPage.closed");
  if (wait === null) return "";
  return "minutes" in wait
    ? t("minutes", { count: wait.minutes })
    : t("hours", { count: wait.hours });
}
