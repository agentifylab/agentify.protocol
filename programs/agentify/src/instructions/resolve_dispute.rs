use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};

use crate::errors::AgentifyError;
use crate::events::DisputeResolved;
use crate::state::{
    AgentListing, CreatorCollateral, DisputeRecord, DisputeResolution, DisputeStatus,
    EscrowAccount, ExecutionRecord, ExecutionStatus,
};

/// Resolves an open dispute and executes the determined financial outcome.
///
/// Called by the authorised Agentify resolver (multisig in beta, DAO post-beta).
///
/// Outcome logic:
///
/// | Resolution       | User receives             | Creator collateral |
/// |------------------|---------------------------|--------------------|
/// | UserFavoured     | Full escrow refund        | Slashed (5 % of deposit) |
/// | CreatorFavoured  | Nothing                   | Released; creator paid |
/// | PartialRefund    | `partial_refund_bps` of escrow | Slashed proportionally |
///
/// After resolution the `DisputeRecord`, `ExecutionRecord`, and `EscrowAccount`
/// are all updated to their terminal states. The on-chain record is immutable
/// from this point — forming the permanent audit trail for the dispute outcome.
pub fn handler(
    ctx: Context<ResolveDispute>,
    resolution: DisputeResolution,
    partial_refund_bps: u64, // only used for PartialRefund; ignored otherwise
) -> Result<()> {
    let clock = Clock::get()?;
    let dispute = &mut ctx.accounts.dispute_record;
    let record = &mut ctx.accounts.execution_record;
    // Clone account_infos before taking mutable borrows to avoid E0502.
    let escrow_account_info = ctx.accounts.escrow_account.to_account_info();
    let collateral_account_info = ctx.accounts.creator_collateral.to_account_info();
    let escrow = &mut ctx.accounts.escrow_account;
    let collateral = &mut ctx.accounts.creator_collateral;

    require!(
        dispute.status == DisputeStatus::Open || dispute.status == DisputeStatus::UnderReview,
        AgentifyError::DisputeNotOpen
    );
    require!(!escrow.is_released, AgentifyError::EscrowAlreadyReleased);

    let total_escrowed = escrow.amount_locked;
    let slash_amount = collateral.slash_amount();

    let escrow_seeds: &[&[u8]] = &[
        b"escrow",
        record.to_account_info().key.as_ref(),
        &[escrow.bump],
    ];
    let signer_seeds = &[escrow_seeds];

    let (refund_to_user, pay_to_creator) = match resolution {
        DisputeResolution::UserFavoured => {
            // Full refund to user; creator collateral slashed
            let transfer_ctx = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.escrow_token_account.to_account_info(),
                    to: ctx.accounts.user_token_account.to_account_info(),
                    authority: escrow_account_info.clone(),
                },
                signer_seeds,
            );
            token::transfer(transfer_ctx, total_escrowed)?;

            // Slash from collateral vault → user as compensation
            if slash_amount > 0 {
                let collateral_seeds: &[&[u8]] = &[
                    b"creator_collateral",
                    collateral.creator.as_ref(),
                    &[collateral.bump],
                ];
                let collateral_signer = &[collateral_seeds];

                let slash_ctx = CpiContext::new_with_signer(
                    ctx.accounts.token_program.to_account_info(),
                    Transfer {
                        from: ctx.accounts.collateral_vault.to_account_info(),
                        to: ctx.accounts.user_token_account.to_account_info(),
                        authority: collateral_account_info.clone(),
                    },
                    collateral_signer,
                );
                token::transfer(slash_ctx, slash_amount)?;

                collateral.total_slashed = collateral
                    .total_slashed
                    .checked_add(slash_amount)
                    .ok_or(AgentifyError::ArithmeticOverflow)?;
                collateral.slash_count = collateral.slash_count.saturating_add(1);
            }

            dispute.refund_amount = total_escrowed;
            dispute.slash_amount = slash_amount;
            (total_escrowed, 0u64)
        }

        DisputeResolution::CreatorFavoured => {
            // Release escrow to creator at full split; no slash
            let creator_amount = record.creator_amount;
            let platform_fee = record.platform_fee;

            let creator_ctx = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.escrow_token_account.to_account_info(),
                    to: ctx.accounts.creator_token_account.to_account_info(),
                    authority: escrow_account_info.clone(),
                },
                signer_seeds,
            );
            token::transfer(creator_ctx, creator_amount)?;

            let treasury_ctx = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.escrow_token_account.to_account_info(),
                    to: ctx.accounts.treasury_token_account.to_account_info(),
                    authority: escrow_account_info.clone(),
                },
                signer_seeds,
            );
            token::transfer(treasury_ctx, platform_fee)?;

            dispute.refund_amount = 0;
            dispute.slash_amount = 0;
            (0u64, creator_amount)
        }

        DisputeResolution::PartialRefund => {
            require!(
                partial_refund_bps <= 10_000,
                AgentifyError::ArithmeticOverflow
            );
            let user_refund = total_escrowed
                .saturating_mul(partial_refund_bps)
                .checked_div(10_000)
                .ok_or(AgentifyError::ArithmeticOverflow)?;
            let creator_gets = total_escrowed.saturating_sub(user_refund);

            if user_refund > 0 {
                let refund_ctx = CpiContext::new_with_signer(
                    ctx.accounts.token_program.to_account_info(),
                    Transfer {
                        from: ctx.accounts.escrow_token_account.to_account_info(),
                        to: ctx.accounts.user_token_account.to_account_info(),
                        authority: escrow_account_info.clone(),
                    },
                    signer_seeds,
                );
                token::transfer(refund_ctx, user_refund)?;
            }

            if creator_gets > 0 {
                let creator_ctx = CpiContext::new_with_signer(
                    ctx.accounts.token_program.to_account_info(),
                    Transfer {
                        from: ctx.accounts.escrow_token_account.to_account_info(),
                        to: ctx.accounts.creator_token_account.to_account_info(),
                        authority: escrow_account_info.clone(),
                    },
                    signer_seeds,
                );
                token::transfer(creator_ctx, creator_gets)?;
            }

            // Proportional slash: (refund_bps / 10_000) × slash_amount
            let partial_slash = slash_amount
                .saturating_mul(partial_refund_bps)
                .checked_div(10_000)
                .unwrap_or(0);

            if partial_slash > 0 {
                let collateral_seeds: &[&[u8]] = &[
                    b"creator_collateral",
                    collateral.creator.as_ref(),
                    &[collateral.bump],
                ];
                let collateral_signer = &[collateral_seeds];

                let slash_ctx = CpiContext::new_with_signer(
                    ctx.accounts.token_program.to_account_info(),
                    Transfer {
                        from: ctx.accounts.collateral_vault.to_account_info(),
                        to: ctx.accounts.treasury_token_account.to_account_info(),
                        authority: collateral_account_info.clone(),
                    },
                    collateral_signer,
                );
                token::transfer(slash_ctx, partial_slash)?;

                collateral.total_slashed = collateral
                    .total_slashed
                    .checked_add(partial_slash)
                    .ok_or(AgentifyError::ArithmeticOverflow)?;
            }

            dispute.refund_amount = user_refund;
            dispute.slash_amount = partial_slash;
            (user_refund, creator_gets)
        }
    };

    // ── Finalise state ───────────────────────────────────────────────────────
    let _ = pay_to_creator; // consumed above

    escrow.is_released = true;
    record.status = ExecutionStatus::Refunded;
    record.finalized_at = clock.unix_timestamp;

    dispute.status = DisputeStatus::Resolved;
    dispute.resolution = Some(resolution.clone());
    dispute.resolved_by = Some(ctx.accounts.resolver.key());
    dispute.resolved_at = clock.unix_timestamp;

    let resolution_code: u8 = match &resolution {
        DisputeResolution::UserFavoured => 0,
        DisputeResolution::CreatorFavoured => 1,
        DisputeResolution::PartialRefund => 2,
    };

    let listing = &mut ctx.accounts.agent_listing;
    listing.updated_at = clock.unix_timestamp;

    emit!(DisputeResolved {
        dispute_record: dispute.key(),
        execution_record: record.key(),
        resolution: resolution_code,
        refund_amount: refund_to_user,
        slash_amount: dispute.slash_amount,
        resolved_by: ctx.accounts.resolver.key(),
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(Accounts)]
pub struct ResolveDispute<'info> {
    #[account(
        mut,
        seeds = [b"dispute_record", execution_record.key().as_ref()],
        bump = dispute_record.bump,
    )]
    pub dispute_record: Box<Account<'info, DisputeRecord>>,

    #[account(mut)]
    pub execution_record: Box<Account<'info, ExecutionRecord>>,

    #[account(
        mut,
        seeds = [b"agent_listing", agent_listing.creator.as_ref(), agent_listing.agent_id.as_bytes()],
        bump = agent_listing.bump,
    )]
    pub agent_listing: Box<Account<'info, AgentListing>>,

    #[account(
        mut,
        seeds = [b"escrow", execution_record.key().as_ref()],
        bump = escrow_account.bump,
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

    #[account(
        mut,
        seeds = [b"creator_collateral", creator_collateral.creator.as_ref()],
        bump = creator_collateral.bump,
    )]
    pub creator_collateral: Account<'info, CreatorCollateral>,

    /// PDA-controlled collateral vault for slashing.
    #[account(
        mut,
        token::mint = usdc_mint,
        token::authority = creator_collateral,
    )]
    pub collateral_vault: Account<'info, TokenAccount>,

    #[account(mut, token::mint = usdc_mint)]
    pub user_token_account: Account<'info, TokenAccount>,

    #[account(mut, token::mint = usdc_mint)]
    pub creator_token_account: Account<'info, TokenAccount>,

    #[account(mut, token::mint = usdc_mint)]
    pub treasury_token_account: Account<'info, TokenAccount>,

    /// CHECK: USDC mint.
    pub usdc_mint: AccountInfo<'info>,

    /// Authorised dispute resolver (Agentify multisig in beta).
    pub resolver: Signer<'info>,

    pub token_program: Program<'info, Token>,
}
