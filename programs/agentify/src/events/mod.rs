use anchor_lang::prelude::*;

/// Emitted when a new agent is listed on the Agentify marketplace.
#[event]
pub struct AgentListed {
    pub agent_listing: Pubkey,
    pub agent_id: String,
    pub creator: Pubkey,
    pub price_per_call: u64,
    pub pricing_model: u8, // 0=PayPerUse, 1=Subscription, 2=Hybrid
    pub timestamp: i64,
}

/// Emitted when an agent listing is updated (price, status, endpoint, etc.).
#[event]
pub struct AgentListingUpdated {
    pub agent_listing: Pubkey,
    pub agent_id: String,
    pub creator: Pubkey,
    pub timestamp: i64,
}

/// Emitted when a creator deposits USDC collateral.
#[event]
pub struct CollateralDeposited {
    pub creator: Pubkey,
    pub amount: u64,
    pub total_deposited: u64,
    pub timestamp: i64,
}

/// Emitted when an execution is initiated and escrow is locked.
#[event]
pub struct ExecutionInitiated {
    pub execution_record: Pubkey,
    pub agent_listing: Pubkey,
    pub execution_nonce: u64,
    pub user: Pubkey,
    pub creator: Pubkey,
    pub cost_locked: u64,
    pub timeout_at: i64,
    pub timestamp: i64,
}

/// Emitted when the creator submits a signed result and the execution completes.
#[event]
pub struct ExecutionCompleted {
    pub execution_record: Pubkey,
    pub agent_listing: Pubkey,
    pub execution_nonce: u64,
    pub result_hash: [u8; 32],
    pub result_ipfs_cid: String,
    pub timestamp: i64,
}

/// Emitted when escrow is released following a successful execution.
#[event]
pub struct EscrowReleased {
    pub execution_record: Pubkey,
    pub escrow_account: Pubkey,
    pub creator: Pubkey,
    pub creator_amount: u64,
    pub platform_fee: u64,
    pub timestamp: i64,
}

/// Emitted when an execution times out and escrow is refunded to the user.
#[event]
pub struct ExecutionTimedOut {
    pub execution_record: Pubkey,
    pub user: Pubkey,
    pub refund_amount: u64,
    pub timestamp: i64,
}

/// Emitted when a user raises a dispute against a completed execution.
#[event]
pub struct DisputeRaised {
    pub dispute_record: Pubkey,
    pub execution_record: Pubkey,
    pub raised_by: Pubkey,
    pub creator: Pubkey,
    pub reason_ipfs_cid: String,
    pub timestamp: i64,
}

/// Emitted when a dispute is resolved.
#[event]
pub struct DisputeResolved {
    pub dispute_record: Pubkey,
    pub execution_record: Pubkey,
    pub resolution: u8, // 0=UserFavoured, 1=CreatorFavoured, 2=PartialRefund
    pub refund_amount: u64,
    pub slash_amount: u64,
    pub resolved_by: Pubkey,
    pub timestamp: i64,
}

/// Emitted when a user submits a rating for a completed execution.
#[event]
pub struct ExecutionRated {
    pub execution_record: Pubkey,
    pub agent_listing: Pubkey,
    pub user: Pubkey,
    pub rating: u8,
    pub timestamp: i64,
}
