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
 * Every page that renders for a logged-in Member asks through this, except those a Member on
 * an older consent must still reach: the re-consent page itself, the Privacy notice they are
 * asked to accept, and the leave confirmation, which is how they decline; the confirmation of
 * removing a Problem, a Solution or a Comment, since erasing what they posted never depends on
 * consenting to more; the list of their own Comments, which is the way from the leave confirmation to
 * removing those; and their own Public page, both its lists, and the page of a Problem or a Solution they
 * posted, which ask through `requireCurrentConsentUnlessTheirs` as they are the way from the leave confirmation to that
 * removal; and the home page with `aviso=problema-eliminado` or `aviso=solucion-eliminada`, where
 * the API lands them once the removal is done, so they are told that it worked rather than sent on
 * to accept the new notice; without that outcome the page still sends them to the re-consent page. A
 * check in the root layout would not do: it cannot tell those pages apart, and a layout does
 * not render again when the Member follows a link from one of them.
 */
export async function currentMemberWithCurrentConsent(): Promise<CurrentMember | null> {
  const member = await currentMember();
  requireCurrentConsentUnlessTheirs(member, false);
  return member;
}

/**
 * Sends a Member whose consent is to an older Privacy notice to the re-consent page, unless
 * what the page shows is `theirs`: their own Public page, a Problem or a Solution they posted,
 * or the home page's notice that they removed one.
 *
 * Declining the new notice must still let a Member remove what they posted before leaving
 * (spec #249): the leave confirmation links to both lists of their Public page, whose cards lead
 * to the page of each Problem and each Solution and its "Eliminar". Only reading those pages is let
 * through; a Vote or an edit pressed from them still lands on the re-consent page, sent there by the API or the edit page.
 */
export function requireCurrentConsentUnlessTheirs(
  member: CurrentMember | null,
  theirs: boolean,
): void {
  if (member && !member.consentIsCurrent && !theirs) redirect(RECONSENT_PAGE);
}
