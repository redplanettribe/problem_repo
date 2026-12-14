output "dns_records" {
  description = <<-EOT
    The records to add by hand on the redplanettribe.org zone at Namecheap (decision #26), one
    object per record: `type`, `name` (the full name, as `dig <type> <name>` queries it), `host`
    (the name Namecheap's form takes, relative to the zone) and `value`. The site's records come
    first, then the records login mail needs (ADR 0016), whose `MX` value starts with the
    priority Namecheap takes in its own field. Sevalla may list the pointing `A` record only once
    the TXT records verify the domain; apply again then.
  EOT
  value = [
    for record in concat(local.site_dns_records, local.mail_dns_records) : {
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

output "images_bucket_id" {
  description = "The images bucket, which infra/access/ scopes the CI keys' read to."
  value       = sevalla_object_storage.images.id
}

output "site_url" {
  description = "The canonical origin, which the deploy smoke-checks."
  value       = local.site_url
}

output "ses_sender_key_created_at" {
  description = "When the sending key was created, which the weekly key-age check reads (ADR 0016)."
  value       = aws_iam_access_key.ses_sender.create_date
}
