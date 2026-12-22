import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import type { ProposalRefusal, RepositoryCheckCode } from "@/lib/api/solutions";
import {
  type OutcomeCopy,
  readOutcome,
  SHOWN_FROM_STATE,
} from "@/lib/outcome-code";

/**
 * What a page with the form shows for each code about the Repository whose address was sent, or
 * about the Solution it is. `ya-atiende` is left to the page of the Problem it is about. The checks
 * used up refuse every address, so the API's answer of now names them for as long as they are.
 */
export const REPOSITORY_ERRORS = {
  "repositorio-otro-sitio": "errors.otherHost",
  "limite-comprobaciones": SHOWN_FROM_STATE,
  "repositorio-no-encontrado": "errors.notFound",
  "repositorio-sin-respuesta": "errors.noAnswer",
  "repositorio-vencido": "errors.lapsed",
  "solucion-no-disponible": "errors.unavailable",
} as const satisfies OutcomeCopy<
  RepositoryCheckCode | Exclude<ProposalRefusal, "ya-atiende">
>;

const HINT_ID = "repositorio-ayuda";
const ERROR_ID = "repositorio-error";

/** Why the address just sent was refused, or null when `code` names no such reason. */
export async function repositoryRefusalIn(
  code: string | string[] | undefined,
): Promise<string | null> {
  const t = await getTranslations("RepositoryForm");
  const { copy } = readOutcome(REPOSITORY_ERRORS, code);
  return copy && t(copy);
}

/** The line that says why the address just sent was refused, above the field or a limit. */
export function RepositoryRefused({ children }: { children: ReactNode }) {
  return (
    <p id={ERROR_ID} className="form-error" role="alert">
      {children}
    </p>
  );
}

/**
 * The first step of posting a Solution, on a Problem's page and at /publicar/solucion: a plain form
 * with the address of a Repository, which the browser itself posts to the Rust API at `action`.
 * The field, which the element with the id `labelledBy` names, sits under what is wrong with the
 * address just sent, `refused`, or the limit that refused it, `limited`, which says nothing
 * against the address itself.
 */
export async function RepositoryForm({
  action,
  labelledBy,
  refused,
  limited = null,
}: {
  action: string;
  labelledBy: string;
  refused: ReactNode;
  limited?: string | null;
}) {
  const t = await getTranslations("RepositoryForm");
  const error = refused ?? limited;
  return (
    <form method="post" action={action}>
      <p id={HINT_ID} className="form-hint">
        {t("hint")}
      </p>
      {error !== null && <RepositoryRefused>{error}</RepositoryRefused>}
      {/* Not `type="url"`, which would refuse an address with no scheme that the API takes. */}
      <div className="proposing-field">
        <input
          name="repository"
          type="text"
          inputMode="url"
          autoCapitalize="none"
          autoComplete="off"
          spellCheck={false}
          required
          placeholder={t("placeholder")}
          aria-labelledby={labelledBy}
          aria-invalid={refused !== null ? true : undefined}
          aria-describedby={error !== null ? `${HINT_ID} ${ERROR_ID}` : HINT_ID}
        />
        <button type="submit">{t("submit")}</button>
      </div>
    </form>
  );
}
