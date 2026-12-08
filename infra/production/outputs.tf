output "dns_records" {
  description = <<-EOT
    The records to add by hand on the redplanettribe.org zone at Namecheap (decision #26), one
    object per record: `type`, `name` (the full name, as `dig <type> <name>` queries it), `host`
    (the name Namecheap's form takes, relative to the zone) and `value`. Sevalla may list the
    pointing `A` record only once the TXT records verify the domain; apply again then.
  EOT
  value = [
    for record in local.dns_records : {
      type  = record.type
      name  = record.name
      host  = record.name == local.zone ? "@" : trimsuffix(record.name, ".${local.zone}")
      value = record.value
    }
  ]

  # A group left out would drop its records from Namecheap's checklist and from the drift check.
  precondition {
    condition = alltrue([
      for group in keys(local.dns_record_groups_json) : contains(concat(local.dns_record_groups, ["status"]), group)
    ])
    error_message = "Sevalla's dns_records has a group main.tf's dns_record_groups does not name: ${join(", ", keys(local.dns_record_groups_json))}."
  }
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
