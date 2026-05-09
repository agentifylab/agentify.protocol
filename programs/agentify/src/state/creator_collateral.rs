use anchor_lang::prelude::*;

/// Slashable USDC collateral deposited by a creator when listing an agent.
///
/// PDA seeds: [`b"creator_collateral"`, creator.key().as_ref()]
///
/// Acts as a security bond: if a user wins a dispute against this creator,
/// a portion of collateral is slashed and redistributed to the user. Creators
/// who maintain zero disputes and high ratings can withdraw collateral when
/// they delist all agents.
///
/// One account per creator wallet — shared across all agents they list.
#[account]
pub struct CreatorCollateral {
    /// The creator's base wallet pubkey.
    pub creator: Pubkey,

    /// Total USDC collateral deposited (micro-units, 6 decimals).
    pub total_deposited: u64,

    /// USDC currently locked and unavailable for withdrawal.
    /// Increases when a dispute is raised; decreases on resolution.
    pub amount_locked: u64,

    /// Cumulative USDC slashed across all resolved disputes.
    pub total_slashed: u64,

    /// Number of active listings backed by this collateral.
    /// Collateral cannot be fully withdrawn while active_listings > 0.
    pub active_listings: u8,

    /// Number of disputes resolved in the user's favour (slash events).
    pub slash_count: u8,

    /// Unix timestamp of the most recent deposit.
    pub last_deposit_at: i64,

    /// PDA bump seed.
    pub bump: u8,
}

impl CreatorCollateral {
    pub const SPACE: usize = 8  // discriminator
        + 32                    // creator
        + 8                     // total_deposited
        + 8                     // amount_locked
        + 8                     // total_slashed
        + 1                     // active_listings
        + 1                     // slash_count
        + 8                     // last_deposit_at
        + 1;                    // bump

    /// Minimum collateral required to list an agent (USDC micro-units).
    /// Enforced at list time; creators are blocked if balance falls below this.
    /// Set to $50 USDC for beta.
    pub const MINIMUM_COLLATERAL: u64 = 50_000_000; // $50.00

    /// Fraction of collateral slashed per successful user dispute (basis points).
    /// 500 bps = 5 % of total_deposited per slash event.
    pub const SLASH_BPS: u64 = 500;
    pub const BPS_DENOMINATOR: u64 = 10_000;

    /// Available (unlocked) collateral balance.
    pub fn available_balance(&self) -> u64 {
        self.total_deposited
            .saturating_sub(self.total_slashed)
            .saturating_sub(self.amount_locked)
    }

    /// Amount to slash on a successful dispute against this creator.
    pub fn slash_amount(&self) -> u64 {
        self.total_deposited
            .saturating_mul(Self::SLASH_BPS)
            .checked_div(Self::BPS_DENOMINATOR)
            .unwrap_or(0)
    }
}
