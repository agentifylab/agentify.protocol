use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::errors::AgentifyError;
use crate::events::ExecutionInitiated;
use crate::state::{AgentListing, EscrowAccount, ExecutionRecord, ExecutionStatus, ListingStatus};
use crate::state::dispute_record::DisputeRecord;

/// Initiates an agent execution and locks the user's USDC in escrow.
///
/// This is the entry point for every marketplace transaction. The program:
///   1. Validates the listing is active and the user has sufficient balance.
///   2. Creates an `ExecutionRecord` PDA seeded by the listing + nonce.
///   3. Creates an `EscrowAccount` PDA controlling the USDC token account.
///   4. Transfers `price_per_call` USDC from the user into escrow.
///   5. Emits `ExecutionInitiated` for off-chain indexers (Helius).
///
/// The off-chain Agentify router observes the event and dispatches the task to
/// the creator's registered execution endpoint. The creator's proprietary
/// agent logic is invoked entirely off-chain and is never visible to Agentify.
pub fn handler(ctx: Context<InitiateExecution>) -> Result<()> {
    let listing = &mut ctx.accounts.agent_listing;

    require!(
        listing.status == ListingStatus::Active,
        AgentifyError::ListingNotActive
    );

    let cost = listing.price_per_call;
    let clock = Clock::get()?;
    let nonce = listing.total_executions; // monotonically increasing per listing
    let timeout_at = clock.unix_timestamp
        .checked_add(DisputeRecord::EXECUTION_TIMEOUT_SECONDS)
        .ok_or(AgentifyError::ArithmeticOverflow)?;

    // ── Initialise ExecutionRecord ───────────────────────────────────────────
    let record = &mut ctx.accounts.execution_record;
    record.agent_listing = listing.key();
    record.execution_nonce = nonce;
    record.user = ctx.accounts.user.key();
    record.creator = listing.creator;
    record.cost_locked = cost;
    record.creator_amount = ExecutionRecord::creator_share(cost);
    record.platform_fee = ExecutionRecord::platform_fee(cost);
    record.result_hash = [0u8; 32];
    record.creator_signature = [0u8; 64];
    record.result_ipfs_cid = String::new();
    record.status = ExecutionStatus::Pending;
    record.rating = 0;
    record.initiated_at = clock.unix_timestamp;
    record.finalized_at = 0;
    record.timeout_at = timeout_at;
    record.bump = ctx.bumps.execution_record;

    // ── Initialise EscrowAccount ─────────────────────────────────────────────
    let escrow = &mut ctx.accounts.escrow_account;
    escrow.execution_record = record.key();
    escrow.user = ctx.accounts.user.key();
    escrow.creator = listing.creator;
    escrow.amount_locked = cost;
    escrow.is_released = false;
    escrow.timeout_at = timeout_at;
    escrow.bump = ctx.bumps.escrow_account;
    escrow.token_account_bump = ctx.bumps.escrow_token_account;

    // ── Transfer USDC user → escrow vault ───────────────────────────────────
    let transfer_ctx = CpiContext::new(
        ctx.accounts.token_program.to_account_info(),
        Transfer {
            from: ctx.accounts.user_token_account.to_account_info(),
            to: ctx.accounts.escrow_token_account.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        },
    );
    token::transfer(transfer_ctx, cost)?;

    // ── Update listing counters ──────────────────────────────────────────────
    listing.total_executions = listing
        .total_executions
        .checked_add(1)
        .ok_or(AgentifyError::ArithmeticOverflow)?;
    listing.updated_at = clock.unix_timestamp;

    emit!(ExecutionInitiated {
        execution_record: record.key(),
        agent_listing: listing.key(),
        execution_nonce: nonce,
        user: ctx.accounts.user.key(),
        creator: listing.creator,
        cost_locked: cost,
        timeout_at,
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct InitiateExecution<'info> {
    #[account(
        mut,
        seeds = [b"agent_listing", agent_listing.creator.as_ref(), agent_listing.agent_id.as_bytes()],
        bump = agent_listing.bump,
    )]
    pub agent_listing: Account<'info, AgentListing>,

    #[account(
        init,
        payer = user,
        space = ExecutionRecord::SPACE,
        seeds = [
            b"execution_record",
            agent_listing.key().as_ref(),
            &agent_listing.total_executions.to_le_bytes(),
        ],
        bump
    )]
    pub execution_record: Account<'info, ExecutionRecord>,

    #[account(
        init,
        payer = user,
        space = EscrowAccount::SPACE,
        seeds = [b"escrow", execution_record.key().as_ref()],
        bump
    )]
    pub escrow_account: Account<'info, EscrowAccount>,

    /// PDA-controlled USDC token account holding escrowed funds.
    #[account(
        init,
        payer = user,
        token::mint = usdc_mint,
        token::authority = escrow_account,
        seeds = [b"escrow_vault", execution_record.key().as_ref()],
        bump
    )]
    pub escrow_token_account: Account<'info, TokenAccount>,

    /// User's USDC source account.
    #[account(
        mut,
        token::mint = usdc_mint,
        token::authority = user,
    )]
    pub user_token_account: Account<'info, TokenAccount>,

    /// CHECK: USDC mint — validated by token constraints.
    pub usdc_mint: AccountInfo<'info>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}
