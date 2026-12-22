import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { OPERATOR_EMAIL } from "@/lib/operator";

/**
 * Says a Blocked Member's Vote was not counted, and whom to write to (ADR 0020): one notice, so
 * the lists and the page of a Problem or a Solution, where the API sends them back with `error=voto-bloqueado`, say
 * it the same way.
 */
export async function VoteBlockedNotice() {
  const t = await getTranslations("Vote");
  return (
    <p className="form-status" role="status">
      {t.rich("blocked", {
        email: OPERATOR_EMAIL,
        contact: (chunks: ReactNode) => (
          <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
        ),
      })}
    </p>
  );
}
