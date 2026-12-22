import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { RepositoryLink } from "@/components/repository-link";
import type { Repository } from "@/lib/api/solutions";

/**
 * The rows of a fact sheet about the Repository a Member checked in the first step, as its host
 * described it, with "Cambiar" back to that step at `changeHref`.
 */
export async function CheckedRepository({
  repository,
  changeHref,
}: {
  repository: Repository;
  changeHref: string;
}) {
  const t = await getTranslations("CheckedRepository");
  return (
    <>
      <dt>{t("repository")}</dt>
      <dd>
        <RepositoryLink repository={repository} /> (
        <Link href={changeHref}>{t("change")}</Link>)
      </dd>
      <dt>{t("licence")}</dt>
      <dd>{repository.licence ?? t("noLicence")}</dd>
    </>
  );
}
