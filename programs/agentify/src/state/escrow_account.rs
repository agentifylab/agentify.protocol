use anchor_lang::prelude::*;

/// PDA-controlled USDC escrow account for a single execution.
///
/// PDA seeds: [`b"escrow"`, execution_record.key().as_ref()]
///
/// Holds the renter's USDC from the moment of execution initiation until
/// the creator submits a valid signed result, the execution times out, or a
/// dispute is resolved. The program is the sole authority over these funds —
/// neither the user nor the creator can unilaterally withdraw.
///
/// The corresponding SPL token account (holding the actual USDC) is a
/// separate ATA owned by this PDA. This account stores the accounting metadata.
#[account]
pub struct EscrowAccount {
    /// The `ExecutionRecord` this escrow corresponds to.
    pub execution_record: Pubkey,

    /// The renter's wallet pubkey (refund destination on failure).
    pub user: Pubkey,

    /// The creator's wallet pubkey (payout destination on success).
    pub creator: Pubkey,

    /// USDC amount locked in escrow (micro-units, 6 decimals).
    pub amount_locked: u64,

    /// Whether the escrow has been released (prevents double-spend).
    pub is_released: bool,

    /// Unix timestamp after which the user may claim a timeout refund.
    pub timeout_at: i64,

    /// PDA bump seed for this escrow account.
    pub bump: u8,

    /// PDA bump seed for the associated USDC token account owned by this PDA.
    pub token_account_bump: u8,
}

impl EscrowAccount {
    pub const SPACE: usize = 8   // discriminator
        + 32                     // execution_record
        + 32                     // user
        + 32                     // creator
        + 8                      // amount_locked
        + 1                      // is_released
        + 8                      // timeout_at
        + 1                      // bump
        + 1;                     // token_account_bump
}
