use anchor_lang::prelude::*;

use crate::errors::AgentifyError;
use crate::events::ExecutionRated;
use crate::state::{AgentListing, ExecutionRecord, ExecutionStatus};

/// Allows the user to submit a 1–5 rating for a completed execution.
///
/// Ratings are stored in both the `ExecutionRecord` (per-execution audit trail)
/// and aggregated into the `AgentListing` counters (for marketplace display).
/// Aggregated counters are derived entirely from on-chain records — they are
/// not editable by the creator and cannot be manipulated.
///
/// Ratings may only be submitted once per execution. Disputed or refunded
/// executions are not eligible for rating.
pub fn handler(ctx: Context<RateExecution>, rating: u8) -> Result<()> {
    require!(rating >= 1 && rating <= 5, AgentifyError::InvalidRating);

    let record = &mut ctx.accounts.execution_record;
    require!(
        record.status == ExecutionStatus::Completed,
        AgentifyError::ExecutionNotCompleted
    );
    require!(record.rating == 0, AgentifyError::ExecutionAlreadyRated);

    record.rating = rating;

    let listing = &mut ctx.accounts.agent_listing;
    listing.cumulative_rating = listing
        .cumulative_rating
        .checked_add(rating as u64)
        .ok_or(AgentifyError::ArithmeticOverflow)?;
    listing.rating_count = listing
        .rating_count
        .checked_add(1)
        .ok_or(AgentifyError::ArithmeticOverflow)?;

    let clock = Clock::get()?;
    listing.updated_at = clock.unix_timestamp;

    emit!(ExecutionRated {
        execution_record: record.key(),
        agent_listing: listing.key(),
        user: ctx.accounts.user.key(),
        rating,
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct RateExecution<'info> {
    #[account(
        mut,
        seeds = [b"agent_listing", agent_listing.creator.as_ref(), agent_listing.agent_id.as_bytes()],
        bump = agent_listing.bump,
    )]
    pub agent_listing: Account<'info, AgentListing>,

    #[account(
        mut,
        has_one = agent_listing @ AgentifyError::PubkeyMismatch,
        constraint = execution_record.user == user.key() @ AgentifyError::UnauthorizedCreator,
    )]
    pub execution_record: Account<'info, ExecutionRecord>,

    pub user: Signer<'info>,
}
