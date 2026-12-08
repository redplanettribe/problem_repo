# Where production runs and on what sizes, picked from Sevalla's catalogs by name. A pure module:
# the root passes the catalogs in from its data sources. It exists as a seam for `terraform test`,
# whose mocks cannot fill the catalogs' list-nested attributes (Terraform 1.17.3 mocks them as
# empty lists), so the tests feed this module fake catalogs instead.

variable "clusters" {
  description = "data.sevalla_clusters' clusters."
  type        = list(object({ id = string, location = string }))
}

variable "process_sizes" {
  description = "data.sevalla_process_resource_types' process_resource_types."
  type        = list(object({ id = string, name = string, cpu_limit = number, memory_limit = number }))
}

variable "database_sizes" {
  description = "data.sevalla_database_resource_types' database_resource_types."
  type        = list(object({ id = string, name = string }))
}

locals {
  # The closest Sevalla location to Ecuador (ADR 0004). The database cannot move location.
  location = "us-ashburn-1"
  # H1 web processes cannot have custom domains; S1 can (decision #26).
  web_size = "s1"
  # Resizing a DB1 database on OCI deletes its backups (ADR 0004).
  database_size = "db1"

  cluster_ids       = [for cluster in var.clusters : cluster.id if cluster.location == local.location]
  web_size_ids      = [for size in var.process_sizes : size.id if size.name == local.web_size]
  database_size_ids = [for size in var.database_sizes : size.id if size.name == local.database_size]

  # The migration job runs on the smallest process size (ADR 0007): least memory, then least CPU.
  least_memory = min([for size in var.process_sizes : size.memory_limit]...)
  least_cpu = min([
    for size in var.process_sizes : size.cpu_limit if size.memory_limit == local.least_memory
  ]...)
  smallest_size_ids = [
    for size in var.process_sizes : size.id
    if size.memory_limit == local.least_memory && size.cpu_limit == local.least_cpu
  ]
}

output "location" {
  description = "The Sevalla location everything runs in."
  value       = local.location
}

output "cluster_id" {
  description = "The cluster in that location."
  value       = local.cluster_ids[0]
  precondition {
    condition     = length(local.cluster_ids) == 1
    error_message = "Sevalla lists ${length(local.cluster_ids)} clusters in ${local.location}, not exactly one."
  }
}

output "web_size_id" {
  description = "The web process's size."
  value       = local.web_size_ids[0]
  precondition {
    condition     = length(local.web_size_ids) == 1
    error_message = "Sevalla lists ${length(local.web_size_ids)} process sizes named ${local.web_size}, not exactly one."
  }
}

output "job_size_id" {
  description = "The smallest process size, for the migration job."
  value       = local.smallest_size_ids[0]
  precondition {
    condition     = length(var.process_sizes) > 0
    error_message = "Sevalla lists no process sizes."
  }
}

output "database_size_id" {
  description = "The database's size."
  value       = local.database_size_ids[0]
  precondition {
    condition     = length(local.database_size_ids) == 1
    error_message = "Sevalla lists ${length(local.database_size_ids)} database sizes named ${local.database_size}, not exactly one."
  }
}
