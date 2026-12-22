import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { type VotedFrom, type VotedPost, votePath } from "@/lib/api/votes";

/**
 * The count of Votes of a Problem or a Solution, "▲ 12", which a Member presses to cast a Vote or,
 * once they hold one, to withdraw it: one component, so the lists and the pages of both kinds never
 * disagree on what it posts. `post` is the kind, and `on` the one it is of.
 *
 * For a Member it is a plain form the browser itself posts to the Rust API, which answers 303
 * back where it was pressed (ADR 0001), so it works without JavaScript; `from` holds the fields
 * that name that place to the API. For a person who is not logged in it is a link to `loginPath`.
 *
 * Outlined until the Member votes, filled once they have. The fill is not the only sign: the
 * accessible name says what pressing it does and what it counts, "Votar (12 votos)" or "Quitar
 * mi voto (12 votos)", and keeps the visible count in it. On a Solution the first is "Votar: merece
 * usarse (12 votos)", since a Vote says something else there (ADR 0027). With `spelled`, as on a
 * post's page, the pill also shows those words beside the count, "▲ 12 | Votar".
 */
export async function VotePill({
  post,
  on,
  loggedIn,
  from,
  loginPath,
  spelled = false,
}: {
  post: VotedPost;
  on: { number: number; votes: number; votedByMe: boolean };
  loggedIn: boolean;
  from?: VotedFrom;
  loginPath: string;
  spelled?: boolean;
}) {
  const t = await getTranslations("Vote");
  const voted = loggedIn && on.votedByMe;
  const action = voted ? "withdraw" : "cast";
  const words = t(action, { post });
  const label = t("label", { action: words, count: on.votes });
  const face = (
    <>
      <span aria-hidden="true">▲</span> {on.votes}
      {spelled && <span className="vote-pill-words">{words}</span>}
    </>
  );
  const shape = spelled ? "vote-pill vote-pill-spelled" : "vote-pill";
  // The spelled pill shows its words, so a tooltip would only repeat them.
  const title = spelled ? undefined : words;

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
      action={votePath(post, action, on.number)}
    >
      {Object.entries(from ?? {}).map(([name, value]) => (
        <input key={name} type="hidden" name={name} value={value} />
      ))}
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
