use anchor_lang::prelude::*;

/// Lifecycle status of a single agent execution.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum ExecutionStatus {
    /// Escrow locked; task dispatched to creator's execution service.
    Pending,
    /// Creator's service has returned a signed result; escrow released.
    Completed,
    /// Execution timed out without a valid creator response; escrow refunded.
    TimedOut,
    /// User raised a dispute within the 72-hour window; escrow remains locked.
    Disputed,
    /// Dispute resolved in the user's favour; escrow refunded to user.
    Refunded,
}

/// Immutable record written on-chain for every agent execution.
///
/// PDA seeds: [`b"execution_record"`, agent_listing.key().as_ref(), execution_nonce.to_le_bytes().as_ref()]
///
/// Once finalized (status → Completed | TimedOut | Refunded) this account is
/// never mutated again, forming an unforgeable audit trail of marketplace activity.
#[account]
pub struct ExecutionRecord {
    /// The `AgentListing` account this execution was initiated against.
    pub agent_listing: Pubkey,

    /// Unique sequential nonce scoped to the agent listing.
    /// Combined with `agent_listing` to derive this account's PDA.
    pub execution_nonce: u64,

    /// The renter's base wallet pubkey.
    pub user: Pubkey,

    /// The creator's base wallet pubkey (denormalised for fast querying).
    pub creator: Pubkey,

    /// Total cost locked in escrow at initiation (USDC micro-units).
    pub cost_locked: u64,

    /// Amount released to the creator upon successful completion (USDC micro-units).
    /// Equals cost_locked × 99 / 100, rounded down.
    pub creator_amount: u64,

    /// Amount retained by the Agentify treasury (USDC micro-units).
    /// Equals cost_locked − creator_amount.
    pub platform_fee: u64,

    /// SHA-256 hash of the result payload, committed by the creator's service.
    /// Allows independent off-chain verification against the IPFS-pinned result.
    pub result_hash: [u8; 32],

    /// Ed25519 signature (64 bytes) produced by the creator's signing keypair
    /// over the concatenation of execution_nonce || result_hash.
    /// Verified on-chain before escrow release.
    pub creator_signature: [u8; 64],

    /// CID of the result payload pinned on IPFS (max 64 bytes, CIDv1 base32).
    /// Empty until the execution completes and the creator submits the result.
    pub result_ipfs_cid: String,

    /// Current lifecycle status.
    pub status: ExecutionStatus,

    /// Optional user rating for this execution (1–5, 0 = unrated).
    pub rating: u8,

    /// Unix timestamp when the execution was initiated and escrow was locked.
    pub initiated_at: i64,

    /// Unix timestamp when the execution was finalised (any terminal status).
    pub finalized_at: i64,

    /// Absolute deadline (unix timestamp) after which the execution may be
    /// marked as `TimedOut` and the escrow refunded to the user.
    pub timeout_at: i64,

    /// PDA bump seed.
    pub bump: u8,
}

impl ExecutionRecord {
    pub const SPACE: usize = 8     // discriminator
        + 32                       // agent_listing
        + 8                        // execution_nonce
        + 32                       // user
        + 32                       // creator
        + 8                        // cost_locked
        + 8                        // creator_amount
        + 8                        // platform_fee
        + 32                       // result_hash
        + 64                       // creator_signature
        + (4 + 64)                 // result_ipfs_cid
        + 1                        // status (enum)
        + 1                        // rating
        + 8                        // initiated_at
        + 8                        // finalized_at
        + 8                        // timeout_at
        + 1;                       // bump

    /// Protocol fee split: creator receives 99 %, Agentify takes 1 %.
    pub const CREATOR_SHARE_BPS: u64 = 9_900;
    pub const PLATFORM_SHARE_BPS: u64 = 100;
    pub const BPS_DENOMINATOR: u64 = 10_000;

    /// Compute the creator's share of a given cost, rounding down.
    pub fn creator_share(cost: u64) -> u64 {
        cost.saturating_mul(Self::CREATOR_SHARE_BPS) / Self::BPS_DENOMINATOR
    }

    /// Compute the platform fee for a given cost (remainder after creator share).
    pub fn platform_fee(cost: u64) -> u64 {
        cost.saturating_sub(Self::creator_share(cost))
    }
}
