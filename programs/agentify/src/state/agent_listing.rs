use anchor_lang::prelude::*;

/// Pricing model variants supported by Agentify.
/// Beta ships pay-per-use only; subscription and hybrid are reserved for post-beta.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum PricingModel {
    /// Flat USDC fee per execution, settled at invocation time.
    PayPerUse,
    /// Monthly USDC subscription with a call allowance (post-beta).
    Subscription,
    /// Base subscription + metered overage pricing (post-beta).
    Hybrid,
}

/// On-chain status of an agent listing.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum ListingStatus {
    /// Active and discoverable in the marketplace.
    Active,
    /// Temporarily hidden by the creator; not discoverable.
    Paused,
    /// Permanently delisted; account may be closed to reclaim rent.
    Delisted,
}

/// Primary on-chain record for a listed agent.
///
/// PDA seeds: [`b"agent_listing"`, creator.key().as_ref(), agent_id.as_bytes()]
///
/// Stores all publicly visible metadata, pricing configuration, and aggregated
/// reputation counters derived from immutable `ExecutionRecord` accounts.
/// The creator's underlying model, prompts, and tooling are never stored here —
/// only what is necessary for discovery, billing, and trust signalling.
#[account]
pub struct AgentListing {
    /// The creator's base wallet pubkey. Receives 99 % of execution revenue.
    pub creator: Pubkey,

    /// Unique, URL-safe identifier chosen by the creator (max 64 chars).
    /// Immutable after listing to preserve on-chain references.
    pub agent_id: String,

    /// Human-readable display name shown in the marketplace (max 80 chars).
    pub name: String,

    /// Short description of the agent's capabilities (max 512 chars).
    pub description: String,

    /// Comma-separated capability tags for search and filtering (max 256 chars).
    /// e.g. "research,finance,summarization"
    pub tags: String,

    /// Active pricing model. Beta supports PayPerUse only.
    pub pricing_model: PricingModel,

    /// Cost per execution in USDC micro-units (6 decimals).
    /// e.g. 2_000_000 = $2.00 USDC
    pub price_per_call: u64,

    /// Monthly subscription price in USDC micro-units (reserved, set 0 in beta).
    pub subscription_price: u64,

    /// Creator's execution service base URL (max 256 chars).
    /// Agentify routes execution requests here; the endpoint is not exposed publicly.
    pub execution_endpoint: String,

    /// Ed25519 public key (base58) used by the creator's service to sign results.
    /// Verified on-chain during escrow release to prevent fraudulent submissions.
    pub signing_pubkey: Pubkey,

    /// Current listing status.
    pub status: ListingStatus,

    /// Total number of executions that have been initiated against this agent.
    pub total_executions: u64,

    /// Number of executions that completed with status `Completed`.
    pub successful_executions: u64,

    /// Number of executions that ended in a raised dispute.
    pub disputed_executions: u64,

    /// Cumulative rating score (sum of all ratings, 1–5 per execution).
    pub cumulative_rating: u64,

    /// Number of rated executions (denominator for average calculation).
    pub rating_count: u64,

    /// Whether the creator holds an on-chain verification badge.
    pub is_verified: bool,

    /// Unix timestamp of the listing creation.
    pub created_at: i64,

    /// Unix timestamp of the most recent update.
    pub updated_at: i64,

    /// PDA bump seed.
    pub bump: u8,
}

impl AgentListing {
    /// Account space = discriminator + all fields.
    /// Strings allocated at maximum declared lengths.
    pub const SPACE: usize = 8      // discriminator
        + 32                        // creator
        + (4 + 64)                  // agent_id
        + (4 + 80)                  // name
        + (4 + 512)                 // description
        + (4 + 256)                 // tags
        + 1                         // pricing_model (enum)
        + 8                         // price_per_call
        + 8                         // subscription_price
        + (4 + 256)                 // execution_endpoint
        + 32                        // signing_pubkey
        + 1                         // status (enum)
        + 8                         // total_executions
        + 8                         // successful_executions
        + 8                         // disputed_executions
        + 8                         // cumulative_rating
        + 8                         // rating_count
        + 1                         // is_verified
        + 8                         // created_at
        + 8                         // updated_at
        + 1;                        // bump

    /// Compute the integer success rate as a basis-point value (0–10_000).
    /// Returns 0 if no executions have been recorded yet.
    pub fn success_rate_bps(&self) -> u64 {
        if self.total_executions == 0 {
            return 0;
        }
        self.successful_executions
            .saturating_mul(10_000)
            .checked_div(self.total_executions)
            .unwrap_or(0)
    }

    /// Average rating scaled to two decimal places (0–500 representing 0.00–5.00).
    pub fn average_rating_scaled(&self) -> u64 {
        if self.rating_count == 0 {
            return 0;
        }
        self.cumulative_rating
            .saturating_mul(100)
            .checked_div(self.rating_count)
            .unwrap_or(0)
    }
}
