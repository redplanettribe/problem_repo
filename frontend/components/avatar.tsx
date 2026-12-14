/* eslint-disable @next/next/no-img-element -- Next.js's image optimiser is off (ADR 0001): the
   API serves each Avatar already as a 256 px square, so a plain <img> points at its route. */
import { avatarPath } from "@/lib/api/members";

// The side of the square the API keeps, its `domain::images::AVATAR_SIDE`, given to the <img> so
// it holds its box before it loads; the stylesheet draws it as a small circle.
const AVATAR_SIDE_PX = 256;

/**
 * A Member's Avatar as a small circle, its alt their Username (spec #281). Only their Public page
 * and their /perfil show it, never a Problem, a card or a search row (ADR 0021); a Member without
 * one shows nothing, so the caller renders this only when there is a key.
 */
export function Avatar({
  avatarKey,
  username,
}: {
  avatarKey: string;
  username: string;
}) {
  return (
    <img
      className="avatar"
      src={avatarPath(avatarKey)}
      alt={username}
      width={AVATAR_SIDE_PX}
      height={AVATAR_SIDE_PX}
    />
  );
}
