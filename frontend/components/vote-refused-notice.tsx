import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import type { VoteCode } from "@/lib/api/votes";
import { OPERATOR_EMAIL } from "@/lib/operator";
import type { OutcomeCopy } from "@/lib/outcome-code";

/** What a page with a Post's pill shows for each code that refuses a press of it. */
export const VOTE_ERRORS = {
  "voto-bloqueado": "blocked",
} as const satisfies OutcomeCopy<VoteCode>;

/**
 * Says why a Member's Vote was not counted, and whom to write to (ADR 0020): one notice, so the
 * home page, the lists and the page of a Problem or a Solution, where the API sends them back, say
 * it the same way. Only somebody logged in can have pressed a pill, so a page shows it to nobody
 * else.
 */
export async function VoteRefusedNotice({
  copy,
}: {
  copy: (typeof VOTE_ERRORS)[VoteCode];
}) {
  const t = await getTranslations("Vote");
  return (
    <p className="form-status" role="status">
      {t.rich(copy, {
        email: OPERATOR_EMAIL,
        contact: (chunks: ReactNode) => (
          <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
        ),
      })}
    </p>
  );
}
