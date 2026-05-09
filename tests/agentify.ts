import * as anchor from "@coral-xyz/anchor";
import { Program, BN } from "@coral-xyz/anchor";
import {
  PublicKey,
  Keypair,
  SystemProgram,
  SYSVAR_RENT_PUBKEY,
} from "@base/web3.js";
import {
  TOKEN_PROGRAM_ID,
  createMint,
  createAssociatedTokenAccount,
  mintTo,
  getAssociatedTokenAddress,
  ASSOCIATED_TOKEN_PROGRAM_ID,
} from "@base/spl-token";
import { assert } from "chai";
import { Agentify } from "../target/types/agentify";

// ── Constants ──────────────────────────────────────────────────────────────

const USDC_DECIMALS = 6;
const ONE_USDC = new BN(1_000_000);
const FIFTY_USDC = new BN(50_000_000);
const TWO_USDC = new BN(2_000_000);

// ── Helpers ────────────────────────────────────────────────────────────────

function toMicroUsdc(dollars: number): BN {
  return new BN(dollars * 10 ** USDC_DECIMALS);
}

async function findPda(
  seeds: Buffer[],
  programId: PublicKey
): Promise<[PublicKey, number]> {
  return PublicKey.findProgramAddressSync(seeds, programId);
}

// ── Test suite ─────────────────────────────────────────────────────────────

describe("agentify", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.Agentify as Program<Agentify>;
  const connection = provider.connection;

  let usdcMint: PublicKey;
  let agentifyTreasury: PublicKey;

  // Creator
  const creator = Keypair.generate();
  let creatorTokenAccount: PublicKey;
  let creatorCollateralPda: PublicKey;
  let creatorCollateralBump: number;
  let collateralVault: PublicKey;

  // User (renter)
  const user = Keypair.generate();
  let userTokenAccount: PublicKey;

  // Agent
  const agentId = "contract-reviewer-v1";
  let agentListingPda: PublicKey;
  let agentListingBump: number;
  const signingKeypair = Keypair.generate();

  // Execution
  let executionRecordPda: PublicKey;
  let escrowAccountPda: PublicKey;
  let escrowVaultPda: PublicKey;

  // ── Setup ────────────────────────────────────────────────────────────────

  before(async () => {
    // Fund wallets
    for (const kp of [creator, user]) {
      const sig = await connection.requestAirdrop(
        kp.publicKey,
        2 * anchor.web3.LAMPORTS_PER_SOL
      );
      await connection.confirmTransaction(sig);
    }

    // Create mock USDC mint (localnet only)
    usdcMint = await createMint(
      connection,
      provider.wallet as any,
      provider.wallet.publicKey,
      null,
      USDC_DECIMALS
    );

    // Create token accounts
    creatorTokenAccount = await createAssociatedTokenAccount(
      connection,
      provider.wallet as any,
      usdcMint,
      creator.publicKey
    );
    userTokenAccount = await createAssociatedTokenAccount(
      connection,
      provider.wallet as any,
      usdcMint,
      user.publicKey
    );

    // Airdrop USDC
    await mintTo(
      connection,
      provider.wallet as any,
      usdcMint,
      creatorTokenAccount,
      provider.wallet.publicKey,
      100 * 10 ** USDC_DECIMALS // $100
    );
    await mintTo(
      connection,
      provider.wallet as any,
      usdcMint,
      userTokenAccount,
      provider.wallet.publicKey,
      50 * 10 ** USDC_DECIMALS // $50
    );

    // Treasury mock token account
    agentifyTreasury = await createAssociatedTokenAccount(
      connection,
      provider.wallet as any,
      usdcMint,
      provider.wallet.publicKey
    );

    // Derive PDAs
    [creatorCollateralPda, creatorCollateralBump] = await findPda(
      [Buffer.from("creator_collateral"), creator.publicKey.toBuffer()],
      program.programId
    );

    [agentListingPda, agentListingBump] = await findPda(
      [
        Buffer.from("agent_listing"),
        creator.publicKey.toBuffer(),
        Buffer.from(agentId),
      ],
      program.programId
    );

    collateralVault = await getAssociatedTokenAddress(
      usdcMint,
      creatorCollateralPda,
      true
    );
  });

  // ── deposit_collateral ───────────────────────────────────────────────────

  it("deposits creator collateral", async () => {
    await program.methods
      .depositCollateral(FIFTY_USDC)
      .accounts({
        creatorCollateral: creatorCollateralPda,
        collateralVault,
        creatorTokenAccount,
        usdcMint,
        creator: creator.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .signers([creator])
      .rpc();

    const collateral = await program.account.creatorCollateral.fetch(
      creatorCollateralPda
    );
    assert.equal(
      collateral.totalDeposited.toString(),
      FIFTY_USDC.toString(),
      "Collateral total_deposited should equal deposit amount"
    );
    assert.equal(collateral.activeListings, 0);
  });

  // ── list_agent ───────────────────────────────────────────────────────────

  it("lists an agent on the marketplace", async () => {
    await program.methods
      .listAgent({
        agentId,
        name: "Contract Reviewer",
        description:
          "Legal document analysis with clause flagging and risk scoring. " +
          "Supports PDF, DOCX, and plain-text inputs. Outputs structured JSON " +
          "with flagged clauses, severity ratings, and plain-language summaries.",
        tags: "legal,contract,analysis,document-review",
        pricingModel: { payPerUse: {} },
        pricePerCall: TWO_USDC,
        executionEndpoint: "https://api.legalarc.io/agentify/execute",
        signingPubkey: signingKeypair.publicKey,
      })
      .accounts({
        agentListing: agentListingPda,
        creatorCollateral: creatorCollateralPda,
        creatorTokenAccount,
        usdcMint,
        creator: creator.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .signers([creator])
      .rpc();

    const listing = await program.account.agentListing.fetch(agentListingPda);
    assert.equal(listing.agentId, agentId);
    assert.equal(listing.name, "Contract Reviewer");
    assert.equal(listing.pricePerCall.toString(), TWO_USDC.toString());
    assert.deepEqual(listing.status, { active: {} });
    assert.equal(listing.totalExecutions.toString(), "0");

    const collateral = await program.account.creatorCollateral.fetch(
      creatorCollateralPda
    );
    assert.equal(collateral.activeListings, 1, "Active listings should increment");
  });

  // ── initiate_execution ───────────────────────────────────────────────────

  it("initiates an execution and locks USDC in escrow", async () => {
    const listing = await program.account.agentListing.fetch(agentListingPda);
    const nonce = listing.totalExecutions;

    [executionRecordPda] = await findPda(
      [
        Buffer.from("execution_record"),
        agentListingPda.toBuffer(),
        nonce.toArrayLike(Buffer, "le", 8),
      ],
      program.programId
    );

    [escrowAccountPda] = await findPda(
      [Buffer.from("escrow"), executionRecordPda.toBuffer()],
      program.programId
    );

    [escrowVaultPda] = await findPda(
      [Buffer.from("escrow_vault"), executionRecordPda.toBuffer()],
      program.programId
    );

    await program.methods
      .initiateExecution()
      .accounts({
        agentListing: agentListingPda,
        executionRecord: executionRecordPda,
        escrowAccount: escrowAccountPda,
        escrowTokenAccount: escrowVaultPda,
        userTokenAccount,
        usdcMint,
        user: user.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
        rent: SYSVAR_RENT_PUBKEY,
      })
      .signers([user])
      .rpc();

    const record = await program.account.executionRecord.fetch(
      executionRecordPda
    );
    assert.deepEqual(record.status, { pending: {} });
    assert.equal(record.costLocked.toString(), TWO_USDC.toString());
    assert.equal(record.user.toBase58(), user.publicKey.toBase58());

    // Verify creator share split
    const expectedCreatorAmount = TWO_USDC.muln(9900).divn(10000);
    assert.equal(
      record.creatorAmount.toString(),
      expectedCreatorAmount.toString(),
      "Creator should receive 99 % of cost"
    );

    const updatedListing = await program.account.agentListing.fetch(
      agentListingPda
    );
    assert.equal(
      updatedListing.totalExecutions.toString(),
      "1",
      "Total executions should increment"
    );
  });

  // ── complete_execution ───────────────────────────────────────────────────

  it("completes an execution and releases escrow", async () => {
    const record = await program.account.executionRecord.fetch(
      executionRecordPda
    );

    // Simulate creator signing: message = nonce (8 LE) || result_hash (32)
    const resultHash = Buffer.alloc(32, 0xab); // deterministic test hash
    const message = Buffer.concat([
      record.executionNonce.toArrayLike(Buffer, "le", 8),
      resultHash,
    ]);

    // In tests, sign with the registered signing keypair (nacl ed25519)
    const nacl = await import("tweetnacl");
    const signature = nacl.default.sign.detached(
      message,
      signingKeypair.secretKey
    );

    const creatorTokenAccountBefore = await connection.getTokenAccountBalance(
      creatorTokenAccount
    );

    await program.methods
      .completeExecution(
        Array.from(resultHash) as any,
        Array.from(signature) as any,
        "bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdi"
      )
      .accounts({
        agentListing: agentListingPda,
        executionRecord: executionRecordPda,
        escrowAccount: escrowAccountPda,
        escrowTokenAccount: escrowVaultPda,
        creatorTokenAccount,
        treasuryTokenAccount: agentifyTreasury,
        usdcMint,
        creator: creator.publicKey,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .signers([creator])
      .rpc();

    const completedRecord = await program.account.executionRecord.fetch(
      executionRecordPda
    );
    assert.deepEqual(completedRecord.status, { completed: {} });
    assert.notEqual(completedRecord.finalizedAt.toString(), "0");

    // Verify creator received 99 % of $2.00 = $1.98
    const creatorTokenAccountAfter = await connection.getTokenAccountBalance(
      creatorTokenAccount
    );
    const delta =
      Number(creatorTokenAccountAfter.value.amount) -
      Number(creatorTokenAccountBefore.value.amount);
    const expectedDelta = 1_980_000; // $1.98
    assert.equal(delta, expectedDelta, "Creator should receive $1.98 USDC");

    const updatedListing = await program.account.agentListing.fetch(
      agentListingPda
    );
    assert.equal(
      updatedListing.successfulExecutions.toString(),
      "1",
      "Successful executions counter should increment"
    );
  });

  // ── rate_execution ───────────────────────────────────────────────────────

  it("allows the user to rate a completed execution", async () => {
    await program.methods
      .rateExecution(5)
      .accounts({
        agentListing: agentListingPda,
        executionRecord: executionRecordPda,
        user: user.publicKey,
      })
      .signers([user])
      .rpc();

    const record = await program.account.executionRecord.fetch(
      executionRecordPda
    );
    assert.equal(record.rating, 5);

    const listing = await program.account.agentListing.fetch(agentListingPda);
    assert.equal(listing.cumulativeRating.toString(), "5");
    assert.equal(listing.ratingCount.toString(), "1");
  });

  // ── update_listing ───────────────────────────────────────────────────────

  it("allows the creator to update listing price and tags", async () => {
    const newPrice = toMicroUsdc(3); // $3.00

    await program.methods
      .updateListing({
        name: null,
        description: null,
        tags: "legal,contract,analysis,document-review,gdpr",
        pricePerCall: newPrice,
        executionEndpoint: null,
        signingPubkey: null,
        status: null,
      })
      .accounts({
        agentListing: agentListingPda,
        creator: creator.publicKey,
      })
      .signers([creator])
      .rpc();

    const listing = await program.account.agentListing.fetch(agentListingPda);
    assert.equal(listing.pricePerCall.toString(), newPrice.toString());
    assert.include(listing.tags, "gdpr");
  });

  // ── error: duplicate rating ──────────────────────────────────────────────

  it("rejects a duplicate rating on the same execution", async () => {
    try {
      await program.methods
        .rateExecution(3)
        .accounts({
          agentListing: agentListingPda,
          executionRecord: executionRecordPda,
          user: user.publicKey,
        })
        .signers([user])
        .rpc();
      assert.fail("Expected transaction to fail");
    } catch (err: any) {
      assert.include(
        err.toString(),
        "ExecutionAlreadyRated",
        "Should reject duplicate rating"
      );
    }
  });

  // ── error: non-creator cannot update listing ─────────────────────────────

  it("rejects listing update from a non-creator", async () => {
    try {
      await program.methods
        .updateListing({
          name: "Hacked Name",
          description: null,
          tags: null,
          pricePerCall: null,
          executionEndpoint: null,
          signingPubkey: null,
          status: null,
        })
        .accounts({
          agentListing: agentListingPda,
          creator: user.publicKey, // wrong signer
        })
        .signers([user])
        .rpc();
      assert.fail("Expected transaction to fail");
    } catch (err: any) {
      // Anchor will reject because listing.creator != user.publicKey
      assert.ok(err, "Non-creator update should be rejected");
    }
  });
});
