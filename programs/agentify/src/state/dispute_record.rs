use anchor_lang::prelude::*;

/// Resolution outcome for a finalised dispute.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum DisputeResolution {
    /// Dispute upheld — user receives a refund; creator collateral slashed.
    UserFavoured,
    /// Dispute rejected — creator retains payment; no slash applied.
    CreatorFavoured,
    /// Partial resolution — partial refund issued; slash applied proportionally.
    PartialRefund,
}

/// Lifecycle status of a dispute.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum DisputeStatus {
    /// Dispute raised; awaiting review.
    Open,
    /// Under active review by the Agentify protocol team (beta: manual).
    UnderReview,
    /// Resolved with an outcome recorded on-chain.
    Resolved,
}

/// On-chain record of a user dispute against a completed execution.
///
/// PDA seeds: [`b"dispute_record"`, execution_record.key().as_ref()]
///
/// Users have a 72-hour window post-execution to raise a dispute. In beta,
/// resolution is handled manually by the Agentify team and the outcome is
/// committed on-chain via the `resolve_dispute` instruction.
/// Post-beta, resolution transitions to a decentralised arbitration model.
///
/// While a dispute is `Open` or `UnderReview`, the associated escrow remains
/// locked, protecting the user from premature creator withdrawal.
#[account]
pub struct DisputeRecord {
    /// The `ExecutionRecord` being disputed.
    pub execution_record: Pubkey,

    /// The user who raised the dispute.
    pub raised_by: Pubkey,

    /// The creator being disputed.
    pub creator: Pubkey,

    /// IPFS CID of the dispute brief (user's written justification + evidence).
    /// Stored off-chain for cost efficiency; hash committed here for integrity.
    pub reason_ipfs_cid: String,

    /// SHA-256 hash of the dispute brief at the IPFS CID above.
    pub reason_hash: [u8; 32],

    /// Current dispute status.
    pub status: DisputeStatus,

    /// Resolution outcome (None until status == Resolved).
    pub resolution: Option<DisputeResolution>,

    /// USDC refunded to the user as part of resolution (micro-units).
    /// 0 until resolved.
    pub refund_amount: u64,

    /// USDC slashed from creator collateral (micro-units).
    /// 0 until resolved.
    pub slash_amount: u64,

    /// Agentify-controlled pubkey that signed the resolution transaction.
    /// In beta: Agentify team multisig. Post-beta: DAO governance.
    pub resolved_by: Option<Pubkey>,

    /// Unix timestamp when the dispute was raised.
    pub raised_at: i64,

    /// Unix timestamp when the dispute was resolved (0 if unresolved).
    pub resolved_at: i64,

    /// Absolute deadline for raising a dispute against the linked execution.
    /// Equals execution `finalized_at` + 72 hours.
    pub dispute_deadline: i64,

    /// PDA bump seed.
    pub bump: u8,
}

impl DisputeRecord {
    pub const SPACE: usize = 8     // discriminator
        + 32                       // execution_record
        + 32                       // raised_by
        + 32                       // creator
        + (4 + 64)                 // reason_ipfs_cid
        + 32                       // reason_hash
        + 1                        // status (enum)
        + (1 + 1)                  // resolution: Option<enum>
        + 8                        // refund_amount
        + 8                        // slash_amount
        + (1 + 32)                 // resolved_by: Option<Pubkey>
        + 8                        // raised_at
        + 8                        // resolved_at
        + 8                        // dispute_deadline
        + 1;                       // bump

    /// Dispute window in seconds (72 hours).
    pub const DISPUTE_WINDOW_SECONDS: i64 = 72 * 60 * 60;

    /// Maximum execution timeout in seconds before a user may claim a refund (2 hours).
    pub const EXECUTION_TIMEOUT_SECONDS: i64 = 2 * 60 * 60;
}
