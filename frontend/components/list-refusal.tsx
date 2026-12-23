import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  VOTE_ERRORS,
  VoteRefusedNotice,
} from "@/components/vote-refused-notice";
import type { PostListPageError } from "@/lib/api/problems";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";

const ERRORS = {
  ...VOTE_ERRORS,
} as const satisfies OutcomeCopy<PostListPageError>;

/**
 * Why what was sent from the list of Problems or of Solutions was refused, from the `error` of its
 * address, which is one set for both. A Vote cast or withdrawn has no notice: the pill's new state
 * and count say it.
 */
export function ListRefusal({
  error,
  loggedIn,
}: {
  error: string | string[] | undefined;
  loggedIn: boolean;
}) {
  const refusal = readOutcome(ERRORS, error);
  if (refusal.unknown) return <UnknownRefusal />;
  return refusal.copy && loggedIn && <VoteRefusedNotice copy={refusal.copy} />;
}
