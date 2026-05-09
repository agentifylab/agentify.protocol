use anchor_lang::prelude::*;

use crate::errors::AgentifyError;
use crate::events::DisputeRaised;
use crate::state::{AgentListing, DisputeRecord, DisputeStatus, ExecutionRecord, ExecutionStatus};

/// Opens a dispute against a completed execution within the 72-hour window.
///
/// The user provides:
///   - An IPFS CID pointing to their dispute brief (written justification + evidence).
///   - A SHA-256 hash of that brief (committed on-chain for integrity verification).
///
/// During an active dispute:
///   - The `ExecutionRecord` status is updated to `Disputed`.
///   - The associated escrow remains locked — funds cannot be withdrawn by either party.
///   - The `AgentListing` disputed counter is incremented.
///
/// Resolution is handled via the `resolve_dispute` instruction by the authorised resolver.
/// In beta this is the Agentify team multisig; post-beta it transitions to DAO governance.
pub fn handler(
    ctx: Context<RaiseDispute>,
    reason_ipfs_cid: String,
    reason_hash: [u8; 32],
) -> Result<()> {
    require!(reason_ipfs_cid.len() <= 64, AgentifyError::DisputeReasonTooLong);

    let record = &mut ctx.accounts.execution_record;
    require!(
        record.status == ExecutionStatus::Completed,
        AgentifyError::ExecutionNotCompleted
    );

    let clock = Clock::get()?;
    let dispute_deadline = record
        .finalized_at
        .checked_add(DisputeRecord::DISPUTE_WINDOW_SECONDS)
        .ok_or(AgentifyError::ArithmeticOverflow)?;

    require!(
        clock.unix_timestamp <= dispute_deadline,
        AgentifyError::DisputeWindowExpired
    );

    // ── Initialise DisputeRecord ──────────────────────────────────────────────
    let dispute = &mut ctx.accounts.dispute_record;
    dispute.execution_record = record.key();
    dispute.raised_by = ctx.accounts.user.key();
    dispute.creator = record.creator;
    dispute.reason_ipfs_cid = reason_ipfs_cid.clone();
    dispute.reason_hash = reason_hash;
    dispute.status = DisputeStatus::Open;
    dispute.resolution = None;
    dispute.refund_amount = 0;
    dispute.slash_amount = 0;
    dispute.resolved_by = None;
    dispute.raised_at = clock.unix_timestamp;
    dispute.resolved_at = 0;
    dispute.dispute_deadline = dispute_deadline;
    dispute.bump = ctx.bumps.dispute_record;

    // Mark execution as disputed
    record.status = ExecutionStatus::Disputed;

    // Update listing counters
    let listing = &mut ctx.accounts.agent_listing;
    listing.disputed_executions = listing
        .disputed_executions
        .checked_add(1)
        .ok_or(AgentifyError::ArithmeticOverflow)?;
    listing.updated_at = clock.unix_timestamp;

    emit!(DisputeRaised {
        dispute_record: dispute.key(),
        execution_record: record.key(),
        raised_by: ctx.accounts.user.key(),
        creator: record.creator,
        reason_ipfs_cid,
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct RaiseDispute<'info> {
    #[account(
        init,
        payer = user,
        space = DisputeRecord::SPACE,
        seeds = [b"dispute_record", execution_record.key().as_ref()],
        bump
    )]
    pub dispute_record: Account<'info, DisputeRecord>,

    #[account(
        mut,
        constraint = execution_record.user == user.key() @ AgentifyError::UnauthorizedCreator,
    )]
    pub execution_record: Account<'info, ExecutionRecord>,

    #[account(
        mut,
        seeds = [b"agent_listing", agent_listing.creator.as_ref(), agent_listing.agent_id.as_bytes()],
        bump = agent_listing.bump,
    )]
    pub agent_listing: Account<'info, AgentListing>,

    #[account(mut)]
    pub user: Signer<'info>,

    pub system_program: Program<'info, System>,
}
