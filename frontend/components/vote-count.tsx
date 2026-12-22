import { getTranslations } from "next-intl/server";

/**
 * A post's count of Votes where it is read and not cast, "▲ 12", said as "12 votos" to a screen
 * reader: beside a post listed on the page of the other kind.
 */
export async function VoteCount({ votes }: { votes: number }) {
  const t = await getTranslations("Vote");
  return (
    <span className="vote-count">
      <span aria-hidden="true">{`▲ ${votes}`}</span>
      <span className="visually-hidden">{t("count", { count: votes })}</span>
    </span>
  );
}
