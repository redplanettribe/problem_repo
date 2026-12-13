import { redirect } from "next/navigation";

import { currentMember, type CurrentMember } from "./api/members";

// The page that asks a Member to accept the Privacy notice in force, after a material change to
// it made their consent an older one (ADR 0014).
export const RECONSENT_PAGE = "/privacidad/aceptar";

/**
 * The Member who is logged in, or null when nobody is, for a page a Member may only see once
 * their consent is to the Privacy notice in force: a Member whose consent is to an older version
 * is sent to the re-consent page and this never answers.
 *
 * Every page that renders for a logged-in Member asks through this, except the three a Member
 * must reach before accepting: the re-consent page itself, the Privacy notice they are asked to
 * accept, and the leave confirmation, which is how they decline; and the confirmation of
 * removing a Problem, since erasing what they posted never depends on consenting to more. The
 * Member's own Public page and the page of a Problem they posted ask through
 * `requireCurrentConsentUnlessTheirs` instead, as they are the way from the leave confirmation
 * to that confirmation. A
 * check in the root layout would not do: it cannot tell those pages apart, and a layout does
 * not render again when the Member follows a link from one of them.
 */
export async function currentMemberWithCurrentConsent(): Promise<CurrentMember | null> {
  const member = await currentMember();
  if (member && !member.consentIsCurrent) redirect(RECONSENT_PAGE);
  return member;
}

/**
 * Sends a Member whose consent is to an older Privacy notice to the re-consent page, unless
 * what the page shows is `theirs`: their own Public page, or a Problem they posted.
 *
 * Declining the new notice must still let a Member remove what they posted before leaving
 * (spec #249): the leave confirmation links to their Public page, whose cards lead to each
 * Problem's page and its "Eliminar". Only reading those pages is let through; every write from
 * them but a removal, a Vote or an edit, is still sent to the re-consent page by the API or the
 * edit page.
 */
export function requireCurrentConsentUnlessTheirs(
  member: CurrentMember | null,
  theirs: boolean,
): void {
  if (member && !member.consentIsCurrent && !theirs) redirect(RECONSENT_PAGE);
}
