use anchor_lang::prelude::*;

pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use instructions::*;
use state::{DisputeResolution, ListingStatus, PricingModel};

declare_id!("BC1ZLZZiL2WrE2owNg5DP9qonGohKeXqDa1bU9vR4bKA");

/// # Agentify Protocol
///
/// On-chain AI agent marketplace built on base with Anchor.
///
/// ## Instructions
///
/// ### Creator lifecycle
/// - [`deposit_collateral`] — Initialise or top up slashable USDC collateral.
/// - [`list_agent`]         — Register a new agent on the marketplace.
/// - [`update_listing`]     — Mutate listing metadata, pricing, or status.
///
/// ### Execution lifecycle
/// - [`initiate_execution`]    — Lock USDC in escrow; dispatch task to creator.
/// - [`complete_execution`]    — Submit signed result; release escrow 99/1 split.
/// - [`claim_timeout_refund`]  — Refund user if creator fails to respond in time.
///
/// ### Post-execution
/// - [`raise_dispute`]   — Open a dispute within the 72-hour window.
/// - [`resolve_dispute`] — Authorised resolver settles the dispute outcome.
/// - [`rate_execution`]  — User submits a 1–5 rating for a completed execution.
///
/// ## Trust model
///
/// - Payments are held in PDA escrow — neither party can unilaterally withdraw.
/// - Creator results are verified by Ed25519 signature on-chain before release.
/// - Creator collateral is slashed on successful dispute resolution.
/// - All execution records are immutable after finalisation.
/// - Agent internals (model, prompts, tooling) are never stored on-chain or
///   transmitted to Agentify — the creator's infrastructure remains fully proprietary.
#[program]
pub mod agentify {
    use super::*;

    // ── Creator lifecycle ────────────────────────────────────────────────────

    /// Initialises or tops up a creator's slashable USDC collateral account.
    /// Creators must hold ≥ $50 USDC in collateral before listing any agent.
    pub fn deposit_collateral(ctx: Context<DepositCollateral>, amount: u64) -> Result<()> {
        instructions::deposit_collateral::handler(ctx, amount)
    }

    /// Registers a new agent on the Agentify marketplace.
    /// Only exposes public metadata and pricing — no agent internals are stored.
    pub fn list_agent(ctx: Context<ListAgent>, params: ListAgentParams) -> Result<()> {
        instructions::list_agent::handler(ctx, params)
    }

    /// Updates mutable fields on an existing agent listing.
    /// The `agent_id` is immutable; all other fields may be changed at any time.
    pub fn update_listing(ctx: Context<UpdateListing>, params: UpdateListingParams) -> Result<()> {
        instructions::update_listing::handler(ctx, params)
    }

    // ── Execution lifecycle ──────────────────────────────────────────────────

    /// Initiates an agent execution.
    /// Locks `price_per_call` USDC in a PDA-controlled escrow and emits
    /// `ExecutionInitiated` for the Agentify router to dispatch the task.
    pub fn initiate_execution(ctx: Context<InitiateExecution>) -> Result<()> {
        instructions::initiate_execution::handler(ctx)
    }

    /// Finalises an execution after the creator submits a cryptographically
    /// signed result. Verifies the Ed25519 signature on-chain, commits the
    /// result hash and IPFS CID, and releases escrow 99/1 to creator/treasury.
    pub fn complete_execution(
        ctx: Context<CompleteExecution>,
        result_hash: [u8; 32],
        creator_signature: [u8; 64],
        result_ipfs_cid: String,
    ) -> Result<()> {
        instructions::complete_execution::handler(ctx, result_hash, creator_signature, result_ipfs_cid)
    }

    /// Refunds the user's full escrowed USDC when a creator's service fails
    /// to respond within the execution timeout window. Permissionless — any
    /// account may call this after `timeout_at` has elapsed.
    pub fn claim_timeout_refund(ctx: Context<ClaimTimeoutRefund>) -> Result<()> {
        instructions::claim_timeout_refund::handler(ctx)
    }

    // ── Post-execution ───────────────────────────────────────────────────────

    /// Opens a dispute against a completed execution within the 72-hour window.
    /// Escrow remains locked until the dispute is resolved.
    pub fn raise_dispute(
        ctx: Context<RaiseDispute>,
        reason_ipfs_cid: String,
        reason_hash: [u8; 32],
    ) -> Result<()> {
        instructions::raise_dispute::handler(ctx, reason_ipfs_cid, reason_hash)
    }

    /// Resolves an open dispute with a determined outcome.
    /// Callable only by the authorised Agentify resolver (multisig in beta).
    /// Executes the financial settlement and updates all affected accounts.
    pub fn resolve_dispute(
        ctx: Context<ResolveDispute>,
        resolution: DisputeResolution,
        partial_refund_bps: u64,
    ) -> Result<()> {
        instructions::resolve_dispute::handler(ctx, resolution, partial_refund_bps)
    }

    /// Submits a 1–5 user rating for a completed execution.
    /// Aggregated into the listing's on-chain reputation counters.
    pub fn rate_execution(ctx: Context<RateExecution>, rating: u8) -> Result<()> {
        instructions::rate_execution::handler(ctx, rating)
    }
}

// Re-export types required by the generated IDL and client SDKs
pub use state::{
    AgentListing, CreatorCollateral, DisputeRecord, EscrowAccount, ExecutionRecord,
    ExecutionStatus, ListingStatus as AgentListingStatus, PricingModel as AgentPricingModel,
};
