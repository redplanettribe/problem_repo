output "dns_records" {
  description = <<-EOT
    The records to add by hand on the redplanettribe.org zone at Namecheap (decision #26), one
    object per record: `type`, `name` (the full name, as `dig <type> <name>` queries it), `host`
    (the name Namecheap's form takes, relative to the zone) and `value`. Sevalla may list the
    pointing `A` record only once the TXT records verify the domain; apply again then.
  EOT
  value = [
    for record in(
      sevalla_application_domain.site.dns_records == null ? [] : jsondecode(sevalla_application_domain.site.dns_records)
      ) : {
      type  = record.type
      name  = trimsuffix(record.name, ".")
      host  = trimsuffix(trimsuffix(record.name, "."), ".${local.zone}")
      value = record.value
    }
  ]
}

output "application_id" {
  description = "The Sevalla application CI deploys to."
  value       = sevalla_application.app.id
}

output "database_id" {
  description = "The Sevalla database."
  value       = sevalla_database.main.id
}

output "site_url" {
  description = "The canonical origin, which the deploy smoke-checks."
  value       = local.site_url
}
