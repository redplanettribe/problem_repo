import Link from "next/link";
import { getTranslations } from "next-intl/server";
import {
  type VotedFrom,
  castVotePath,
  withdrawVotePath,
} from "@/lib/api/votes";

/**
 * A Problem's count of Votes, "▲ 12", which a Member presses to cast a Vote or, once they hold
 * one, to withdraw it: one component, so the list and a Problem's page never disagree on what
 * it posts.
 *
 * For a Member it is a plain form the browser itself posts to the Rust API, which answers 303
 * back where it was pressed (ADR 0001), so it works without JavaScript; `from` names that place
 * to the API as `desde`. For a person who is not logged in it is a link to `loginPath`.
 *
 * Outlined until the Member votes, filled once they have. The fill is not the only sign: the
 * accessible name says what pressing it does and what it counts, "Votar (12 votos)" or "Quitar
 * mi voto (12 votos)", and keeps the visible count in it. With `spelled`, as on a Problem's
 * page, the pill also shows those words beside the count, "▲ 12 | Votar".
 */
export async function VotePill({
  problem,
  loggedIn,
  from,
  loginPath,
  spelled = false,
}: {
  problem: { number: number; votes: number; votedByMe: boolean };
  loggedIn: boolean;
  from?: VotedFrom;
  loginPath: string;
  spelled?: boolean;
}) {
  const t = await getTranslations("Vote");
  const voted = loggedIn && problem.votedByMe;
  const action = voted ? "withdraw" : "cast";
  const label = t(`${action}Label`, { count: problem.votes });
  const face = (
    <>
      <span aria-hidden="true">▲</span> {problem.votes}
      {spelled && <span className="vote-pill-words">{t(action)}</span>}
    </>
  );
  const shape = spelled ? "vote-pill vote-pill-spelled" : "vote-pill";
  // The spelled pill shows its words, so a tooltip would only repeat them.
  const title = spelled ? undefined : t(action);

  if (!loggedIn) {
    return (
      <Link className={shape} href={loginPath} aria-label={label} title={title}>
        {face}
      </Link>
    );
  }
  return (
    <form
      className="vote-pill-form"
      method="post"
      action={
        voted ? withdrawVotePath(problem.number) : castVotePath(problem.number)
      }
    >
      {from && <input type="hidden" name="desde" value={from} />}
      <button
        type="submit"
        className={voted ? `${shape} vote-pill-voted` : shape}
        aria-label={label}
        title={title}
      >
        {face}
      </button>
    </form>
  );
}
