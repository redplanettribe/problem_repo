import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import type { PostingState, Wait } from "@/lib/api/problems";
import type { ProposingRefusal } from "@/lib/api/solutions";
import { OPERATOR_EMAIL } from "@/lib/operator";

/**
 * That a Blocked Member may not post, and whom to write to (ADR 0020): one sentence, so the form
 * at /publicar and every place a Solution is posted from say it the same way.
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

/** The sentence of a cap on posting Problems, with its wait: the same wherever it is reached. */
export async function problemLimitInWords(
  limit: Exclude<NonNullable<PostingState["refusal"]>, "blocked">,
  wait: Wait | null,
): Promise<string> {
  const t = await getTranslations("PostingPage.closed");
  return t(limit, { wait: await waitInWords(wait) });
}

/**
 * The sentence of a limit on checking a Repository, on posting a Solution or on saying that one
 * addresses a Problem, with its wait: the same wherever it is reached.
 */
export async function solutionLimitInWords(
  limit: Exclude<ProposingRefusal, "blocked">,
  wait: Wait | null,
): Promise<string> {
  const t = await getTranslations("SolutionLimits");
  return t(limit, { wait: await waitInWords(wait) });
}
