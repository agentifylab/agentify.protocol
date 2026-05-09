use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::errors::AgentifyError;
use crate::events::CollateralDeposited;
use crate::state::CreatorCollateral;

/// Initialises or tops up a creator's collateral account.
///
/// Collateral is held in a PDA-controlled USDC token account. It serves as
/// slashable stake that backs every agent listing the creator has active.
/// The instruction handles both first-time initialisation (`init_if_needed`)
/// and subsequent top-ups with the same entry point.
pub fn handler(ctx: Context<DepositCollateral>, amount: u64) -> Result<()> {
    require!(amount > 0, AgentifyError::InvalidPricePerCall);

    let clock = Clock::get()?;
    let collateral = &mut ctx.accounts.creator_collateral;

    // Initialise fields on first deposit
    if collateral.creator == Pubkey::default() {
        collateral.creator = ctx.accounts.creator.key();
        collateral.total_deposited = 0;
        collateral.amount_locked = 0;
        collateral.total_slashed = 0;
        collateral.active_listings = 0;
        collateral.slash_count = 0;
        collateral.bump = ctx.bumps.creator_collateral;
    }

    // Transfer USDC from creator → collateral vault
    let transfer_ctx = CpiContext::new(
        ctx.accounts.token_program.to_account_info(),
        Transfer {
            from: ctx.accounts.creator_token_account.to_account_info(),
            to: ctx.accounts.collateral_vault.to_account_info(),
            authority: ctx.accounts.creator.to_account_info(),
        },
    );
    token::transfer(transfer_ctx, amount)?;

    collateral.total_deposited = collateral
        .total_deposited
        .checked_add(amount)
        .ok_or(AgentifyError::ArithmeticOverflow)?;
    collateral.last_deposit_at = clock.unix_timestamp;

    emit!(CollateralDeposited {
        creator: ctx.accounts.creator.key(),
        amount,
        total_deposited: collateral.total_deposited,
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct DepositCollateral<'info> {
    #[account(
        init_if_needed,
        payer = creator,
        space = CreatorCollateral::SPACE,
        seeds = [b"creator_collateral", creator.key().as_ref()],
        bump
    )]
    pub creator_collateral: Account<'info, CreatorCollateral>,

    /// PDA-controlled token account holding the creator's collateral USDC.
    #[account(
        mut,
        token::mint = usdc_mint,
        token::authority = creator_collateral,
    )]
    pub collateral_vault: Account<'info, TokenAccount>,

    /// Creator's USDC token account (source of the deposit).
    #[account(
        mut,
        token::mint = usdc_mint,
        token::authority = creator,
    )]
    pub creator_token_account: Account<'info, TokenAccount>,

    /// CHECK: USDC mint — validated via token constraints above.
    pub usdc_mint: AccountInfo<'info>,

    #[account(mut)]
    pub creator: Signer<'info>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}
