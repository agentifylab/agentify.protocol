use anchor_lang::prelude::*;

#[error_code]
pub enum AgentifyError {
    // ── Agent Listing ────────────────────────────────────────────────────────

    #[msg("Agent ID exceeds the maximum length of 64 characters.")]
    AgentIdTooLong,

    #[msg("Agent name exceeds the maximum length of 80 characters.")]
    AgentNameTooLong,

    #[msg("Agent description exceeds the maximum length of 512 characters.")]
    AgentDescriptionTooLong,

    #[msg("Tags string exceeds the maximum length of 256 characters.")]
    AgentTagsTooLong,

    #[msg("Execution endpoint URL exceeds the maximum length of 256 characters.")]
    EndpointTooLong,

    #[msg("Price per call must be greater than zero.")]
    InvalidPricePerCall,

    #[msg("Agent listing is not active. It may be paused or delisted.")]
    ListingNotActive,

    #[msg("Only the creator of this listing may perform this action.")]
    UnauthorizedCreator,

    // ── Collateral ───────────────────────────────────────────────────────────

    #[msg("Insufficient collateral. Deposit the required minimum before listing.")]
    InsufficientCollateral,

    #[msg("Collateral cannot be withdrawn while active listings exist.")]
    CollateralLockedByActiveListings,

    #[msg("Collateral cannot be withdrawn while disputes are under review.")]
    CollateralLockedByDispute,

    #[msg("Withdrawal amount exceeds available collateral balance.")]
    InsufficientAvailableCollateral,

    // ── Execution ────────────────────────────────────────────────────────────

    #[msg("User has insufficient USDC balance to cover the execution cost.")]
    InsufficientUserBalance,

    #[msg("Execution is not in the expected Pending state.")]
    ExecutionNotPending,

    #[msg("Execution is not in a Completed state.")]
    ExecutionNotCompleted,

    #[msg("Execution has already been finalised and cannot be modified.")]
    ExecutionAlreadyFinalised,

    #[msg("Execution has not yet timed out. Cannot claim a timeout refund.")]
    ExecutionNotTimedOut,

    #[msg("The provided creator signature is invalid for this execution result.")]
    InvalidCreatorSignature,

    #[msg("Result IPFS CID exceeds the maximum length of 64 characters.")]
    IpfsCidTooLong,

    // ── Escrow ───────────────────────────────────────────────────────────────

    #[msg("Escrow has already been released. Cannot release again.")]
    EscrowAlreadyReleased,

    #[msg("Escrow account does not match the expected execution record.")]
    EscrowMismatch,

    // ── Dispute ──────────────────────────────────────────────────────────────

    #[msg("The 72-hour dispute window for this execution has expired.")]
    DisputeWindowExpired,

    #[msg("A dispute has already been raised for this execution.")]
    DisputeAlreadyRaised,

    #[msg("Dispute is not in the Open or UnderReview state.")]
    DisputeNotOpen,

    #[msg("Only the authorised resolver may resolve disputes.")]
    UnauthorizedResolver,

    #[msg("Dispute reason IPFS CID exceeds the maximum length of 64 characters.")]
    DisputeReasonTooLong,

    // ── Rating ───────────────────────────────────────────────────────────────

    #[msg("Rating must be between 1 and 5 inclusive.")]
    InvalidRating,

    #[msg("This execution has already been rated.")]
    ExecutionAlreadyRated,

    // ── General ──────────────────────────────────────────────────────────────

    #[msg("Arithmetic overflow encountered.")]
    ArithmeticOverflow,

    #[msg("The provided pubkey does not match the expected account.")]
    PubkeyMismatch,
}
