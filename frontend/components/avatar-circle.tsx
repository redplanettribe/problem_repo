/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Avatar already as a 256 px square, so a plain <img> points at its route. */
import { AVATAR_SIDE_PX } from "@/components/avatar";
import { avatarPath } from "@/lib/api/members";

/**
 * A Member's Avatar as a circle of 32 px, or, without one, a circle with the first letter of
 * their Username: the control of the Member menu, and beside each Comment (ADR 0021). Whoever
 * renders it writes the Username beside it, so the picture has an empty alt and the letter is
 * hidden from screen readers. `lazy` is for the many of a thread, most of them out of view.
 */
export function AvatarCircle({
  avatarKey,
  username,
  lazy = false,
}: {
  avatarKey: string | null;
  username: string;
  lazy?: boolean;
}) {
  return avatarKey !== null ? (
    <img
      className="avatar-circle"
      // Before `src`, or a browser may start to load it first.
      loading={lazy ? "lazy" : undefined}
      src={avatarPath(avatarKey)}
      alt=""
      width={AVATAR_SIDE_PX}
      height={AVATAR_SIDE_PX}
    />
  ) : (
    <span className="avatar-circle avatar-circle-letter" aria-hidden="true">
      {firstLetter(username)}
    </span>
  );
}

// The first character of the Username as typed, in capitals with its accent kept: "Á" for
// "Álvaro". A Username starts with a letter (ADR 0013); normalising to NFC first keeps an accent
// typed as a separate combining mark with the letter it sits on.
function firstLetter(username: string): string {
  const [first = ""] = username.normalize("NFC");
  return first.toLocaleUpperCase("es");
}
