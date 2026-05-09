use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};

use crate::errors::AgentifyError;
use crate::events::AgentListed;
use crate::state::{AgentListing, CreatorCollateral, ListingStatus, PricingModel};

/// Registers a new agent listing on the Agentify marketplace.
///
/// The creator must hold sufficient collateral (≥ `MINIMUM_COLLATERAL`) before
/// listing. No agent internals are stored — only the publicly visible metadata,
/// pricing configuration, and the execution endpoint required for routing.
pub fn handler(ctx: Context<ListAgent>, params: ListAgentParams) -> Result<()> {
    // ── Validate string lengths ──────────────────────────────────────────────
    require!(params.agent_id.len() <= 64, AgentifyError::AgentIdTooLong);
    require!(params.name.len() <= 80, AgentifyError::AgentNameTooLong);
    require!(params.description.len() <= 512, AgentifyError::AgentDescriptionTooLong);
    require!(params.tags.len() <= 256, AgentifyError::AgentTagsTooLong);
    require!(params.execution_endpoint.len() <= 256, AgentifyError::EndpointTooLong);
    require!(params.price_per_call > 0, AgentifyError::InvalidPricePerCall);

    // ── Collateral check ────────────────────────────────────────────────────
    let collateral = &mut ctx.accounts.creator_collateral;
    require!(
        collateral.available_balance() >= CreatorCollateral::MINIMUM_COLLATERAL,
        AgentifyError::InsufficientCollateral
    );

    // ── Initialise listing ──────────────────────────────────────────────────
    let clock = Clock::get()?;
    let listing = &mut ctx.accounts.agent_listing;

    listing.creator = ctx.accounts.creator.key();
    listing.agent_id = params.agent_id.clone();
    listing.name = params.name;
    listing.description = params.description;
    listing.tags = params.tags;
    listing.pricing_model = params.pricing_model;
    listing.price_per_call = params.price_per_call;
    listing.subscription_price = 0; // reserved for post-beta
    listing.execution_endpoint = params.execution_endpoint;
    listing.signing_pubkey = params.signing_pubkey;
    listing.status = ListingStatus::Active;
    listing.total_executions = 0;
    listing.successful_executions = 0;
    listing.disputed_executions = 0;
    listing.cumulative_rating = 0;
    listing.rating_count = 0;
    listing.is_verified = false;
    listing.created_at = clock.unix_timestamp;
    listing.updated_at = clock.unix_timestamp;
    listing.bump = ctx.bumps.agent_listing;

    // ── Update collateral active listing count ───────────────────────────────
    collateral.active_listings = collateral
        .active_listings
        .checked_add(1)
        .ok_or(AgentifyError::ArithmeticOverflow)?;

    emit!(AgentListed {
        agent_listing: listing.key(),
        agent_id: params.agent_id,
        creator: ctx.accounts.creator.key(),
        price_per_call: listing.price_per_call,
        pricing_model: 0, // PayPerUse
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct ListAgentParams {
    pub agent_id: String,
    pub name: String,
    pub description: String,
    pub tags: String,
    pub pricing_model: PricingModel,
    pub price_per_call: u64,
    pub execution_endpoint: String,
    /// Ed25519 public key that the creator's service uses to sign results.
    pub signing_pubkey: Pubkey,
}

#[derive(Accounts)]
#[instruction(params: ListAgentParams)]
pub struct ListAgent<'info> {
    #[account(
        init,
        payer = creator,
        space = AgentListing::SPACE,
        seeds = [b"agent_listing", creator.key().as_ref(), params.agent_id.as_bytes()],
        bump
    )]
    pub agent_listing: Account<'info, AgentListing>,

    #[account(
        mut,
        seeds = [b"creator_collateral", creator.key().as_ref()],
        bump = creator_collateral.bump,
        has_one = creator,
    )]
    pub creator_collateral: Account<'info, CreatorCollateral>,

    /// The creator's USDC token account — used only for balance verification here.
    #[account(
        token::mint = usdc_mint,
        token::authority = creator,
    )]
    pub creator_token_account: Account<'info, TokenAccount>,

    /// CHECK: USDC mint — validated by SPL token constraints above.
    pub usdc_mint: AccountInfo<'info>,

    #[account(mut)]
    pub creator: Signer<'info>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}
