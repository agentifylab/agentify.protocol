use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::errors::AgentifyError;
use crate::events::ExecutionTimedOut;
use crate::state::{AgentListing, EscrowAccount, ExecutionRecord, ExecutionStatus};

/// Refunds the user's USDC when a creator's execution service fails to respond
/// within the `timeout_at` deadline.
///
/// Any account may call this instruction after `timeout_at` has elapsed —
/// the user is not required to be the signer, enabling Agentify's backend to
/// trigger refunds automatically on the user's behalf.
///
/// The `ExecutionRecord` is marked `TimedOut`, which is a terminal state.
/// The associated `EscrowAccount` is released and the full escrowed USDC
/// is returned to the user's token account.
pub fn handler(ctx: Context<ClaimTimeoutRefund>) -> Result<()> {
    let clock = Clock::get()?;
    let record = &mut ctx.accounts.execution_record;

    require!(
        record.status == ExecutionStatus::Pending,
        AgentifyError::ExecutionNotPending
    );
    require!(
        clock.unix_timestamp >= record.timeout_at,
        AgentifyError::ExecutionNotTimedOut
    );

    // Clone account_info before taking the mutable borrow to avoid E0502.
    let escrow_account_info = ctx.accounts.escrow_account.to_account_info();
    let escrow = &mut ctx.accounts.escrow_account;
    require!(!escrow.is_released, AgentifyError::EscrowAlreadyReleased);

    let refund_amount = escrow.amount_locked;

    // Refund full amount to user — no platform fee on failed executions
    let escrow_seeds: &[&[u8]] = &[
        b"escrow",
        record.to_account_info().key.as_ref(),
        &[escrow.bump],
    ];
    let signer_seeds = &[escrow_seeds];

    let transfer_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        Transfer {
            from: ctx.accounts.escrow_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: escrow_account_info,
        },
        signer_seeds,
    );
    token::transfer(transfer_ctx, refund_amount)?;

    record.status = ExecutionStatus::TimedOut;
    record.finalized_at = clock.unix_timestamp;
    escrow.is_released = true;

    emit!(ExecutionTimedOut {
        execution_record: record.key(),
        user: record.user,
        refund_amount,
        timestamp: clock.unix_timestamp,
    });

    // Update listing counters — timed-out executions do not count as successful
    let listing = &mut ctx.accounts.agent_listing;
    listing.updated_at = clock.unix_timestamp;

    Ok(())
}

#[derive(Accounts)]
pub struct ClaimTimeoutRefund<'info> {
    #[account(
        mut,
        seeds = [b"agent_listing", agent_listing.creator.as_ref(), agent_listing.agent_id.as_bytes()],
        bump = agent_listing.bump,
    )]
    pub agent_listing: Account<'info, AgentListing>,

    #[account(
        mut,
        has_one = agent_listing @ AgentifyError::PubkeyMismatch,
    )]
    pub execution_record: Account<'info, ExecutionRecord>,

    #[account(
        mut,
        seeds = [b"escrow", execution_record.key().as_ref()],
        bump = escrow_account.bump,
        constraint = escrow_account.execution_record == execution_record.key() @ AgentifyError::EscrowMismatch,
    )]
    pub escrow_account: Account<'info, EscrowAccount>,

    #[account(
        mut,
        token::mint = usdc_mint,
        token::authority = escrow_account,
        seeds = [b"escrow_vault", execution_record.key().as_ref()],
        bump = escrow_account.token_account_bump,
    )]
    pub escrow_token_account: Account<'info, TokenAccount>,

    /// User's USDC token account (refund destination).
    #[account(
        mut,
        token::mint = usdc_mint,
    )]
    pub user_token_account: Account<'info, TokenAccount>,

    /// CHECK: USDC mint.
    pub usdc_mint: AccountInfo<'info>,

    /// Any account may be the signer — permissionless refund trigger.
    #[account(mut)]
    pub payer: Signer<'info>,

    pub token_program: Program<'info, Token>,
}
