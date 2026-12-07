variable "state_bucket" {
  description = "The state bucket infra/bootstrap/ created (its state_bucket output), where infra/production/ keeps the IDs the keys are scoped to."
  type        = string
}
