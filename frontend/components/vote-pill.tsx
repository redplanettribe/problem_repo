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
 * mi voto (12 votos)", and keeps the visible count in it.
 */
export async function VotePill({
  problem,
  loggedIn,
  from,
  loginPath,
}: {
  problem: { number: number; votes: number; votedByMe: boolean };
  loggedIn: boolean;
  from?: VotedFrom;
  loginPath: string;
}) {
  const t = await getTranslations("Vote");
  const voted = loggedIn && problem.votedByMe;
  const action = voted ? "withdraw" : "cast";
  const label = t(`${action}Label`, { count: problem.votes });
  const face = (
    <>
      <span aria-hidden="true">▲</span> {problem.votes}
    </>
  );

  if (!loggedIn) {
    return (
      <Link
        className="vote-pill"
        href={loginPath}
        aria-label={label}
        title={t("cast")}
      >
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
        className={voted ? "vote-pill vote-pill-voted" : "vote-pill"}
        aria-label={label}
        title={t(action)}
      >
        {face}
      </button>
    </form>
  );
}
