import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { FormRefused } from "./problem-form/form-refused";

/**
 * What a Blocked Member reads in place of the edit form of a Problem or a Solution: whom to write
 * to, and `back`, the link to its page. `refused` says that the API had just refused an edit, so
 * a text may have been lost; a page merely requested had none.
 */
export async function EditingBlocked({
  refused,
  back,
}: {
  refused: boolean;
  back: { href: string; label: string };
}) {
  const t = await getTranslations("EditPage");
  return (
    <>
      {refused && <FormRefused purpose="edit" />}
      <div className="posting-summary" role="status">
        <p>
          {t.rich("blocked", {
            email: OPERATOR_EMAIL,
            contact: (chunks: ReactNode) => (
              <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
            ),
          })}
        </p>
        <p>
          <Link href={back.href}>{back.label}</Link>
        </p>
      </div>
    </>
  );
}
