use anchor_lang::prelude::*;

use crate::errors::AgentifyError;
use crate::events::AgentListingUpdated;
use crate::state::{AgentListing, ListingStatus};

/// Updates mutable fields of an existing agent listing.
///
/// The `agent_id` is immutable — it forms part of the PDA seeds and is the
/// stable reference used by on-chain `ExecutionRecord` accounts. All other
/// fields may be updated by the creator at any time without redeployment.
///
/// Callers may pass `None` for any field they do not wish to change.
pub fn handler(ctx: Context<UpdateListing>, params: UpdateListingParams) -> Result<()> {
    let listing = &mut ctx.accounts.agent_listing;
    let clock = Clock::get()?;

    if let Some(name) = params.name {
        require!(name.len() <= 80, AgentifyError::AgentNameTooLong);
        listing.name = name;
    }

    if let Some(description) = params.description {
        require!(description.len() <= 512, AgentifyError::AgentDescriptionTooLong);
        listing.description = description;
    }

    if let Some(tags) = params.tags {
        require!(tags.len() <= 256, AgentifyError::AgentTagsTooLong);
        listing.tags = tags;
    }

    if let Some(price_per_call) = params.price_per_call {
        require!(price_per_call > 0, AgentifyError::InvalidPricePerCall);
        listing.price_per_call = price_per_call;
    }

    if let Some(execution_endpoint) = params.execution_endpoint {
        require!(execution_endpoint.len() <= 256, AgentifyError::EndpointTooLong);
        listing.execution_endpoint = execution_endpoint;
    }

    if let Some(signing_pubkey) = params.signing_pubkey {
        listing.signing_pubkey = signing_pubkey;
    }

    if let Some(status) = params.status {
        listing.status = status;
    }

    listing.updated_at = clock.unix_timestamp;

    emit!(AgentListingUpdated {
        agent_listing: listing.key(),
        agent_id: listing.agent_id.clone(),
        creator: ctx.accounts.creator.key(),
        timestamp: clock.unix_timestamp,
    });

    Ok(())
}

#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct UpdateListingParams {
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<String>,
    pub price_per_call: Option<u64>,
    pub execution_endpoint: Option<String>,
    pub signing_pubkey: Option<Pubkey>,
    pub status: Option<ListingStatus>,
}

#[derive(Accounts)]
pub struct UpdateListing<'info> {
    #[account(
        mut,
        has_one = creator @ AgentifyError::UnauthorizedCreator,
    )]
    pub agent_listing: Account<'info, AgentListing>,

    pub creator: Signer<'info>,
}
