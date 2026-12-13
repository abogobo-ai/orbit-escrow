# OrbitEscrow 🛰️

**Milestone escrow for freelance work, enforced by a Soroban smart contract on Stellar.**

Freelancers get ghosted after delivering; clients fear paying before work lands.
OrbitEscrow removes the trust problem without a platform holding the money:
the full budget is locked in a Soroban contract, split into milestones.

- **Client** funds the escrow and releases each finished milestone.
- **Freelancer** is guaranteed the money exists on-chain, and can **claim after
  the deadline** if the client goes silent (auto-release protection).
- **Arbiter** (a neutral third party both sides pick) resolves disputed
  milestones to either side.
- Works with any Stellar token (the demo uses native XLM on testnet; USDC on
  mainnet is the obvious production asset for cross-border freelance pay).

## Live on Stellar testnet

Demo escrow contract:
[`CBI2PODP5RS5HHIFDFB3RN4ZAMLSQ7H5RPOV3B4XVPUGV565ERBNNQNS`](https://stellar.expert/explorer/testnet/contract/CBI2PODP5RS5HHIFDFB3RN4ZAMLSQ7H5RPOV3B4XVPUGV565ERBNNQNS)

A 2 + 3 + 5 XLM escrow already ran end-to-end on testnet: milestone 1 released
to the freelancer, milestone 2 disputed and refunded by the arbiter, milestone 3
still pending (states `[1, 4, 0]`, readable live via `milestone_states()`).
The web app (`npm run serve`) reads this state straight from Soroban RPC,
connects a **Freighter** wallet (testnet), and lets a client **create + fund a
brand-new escrow** from the browser — deploy, initialize, and fund in three
signatures — then release / dispute / claim / resolve milestones from the same
page. The contract enforces who may call what.

## Contract

`contracts/orbit-escrow/src/lib.rs` — Soroban (Rust):

| Function | Who | What |
|---|---|---|
| `initialize(client, freelancer, arbiter, token, milestones, deadline_ledger)` | deployer | set up one agreement |
| `fund()` | client | lock sum of milestones into the contract |
| `release(index)` | client | pay a milestone to the freelancer |
| `claim_after_deadline(index)` | freelancer | claim a pending milestone past the deadline |
| `dispute(index, caller)` | client/freelancer | freeze a milestone |
| `resolve(index, to_freelancer)` | arbiter | settle a disputed milestone |
| `milestone_states()` / `milestone_amounts()` / `is_funded()` | anyone | views |

Milestone states: `0 pending · 1 released · 2 claimed · 3 disputed · 4 refunded`.

## Run it (Stellar testnet, no real money)

Prereqs: Node 20+, Rust stable with the `wasm32v1-none` target.

```bash
# 1. build the contract
rustup target add wasm32v1-none
cargo build -p orbit-escrow --target wasm32v1-none --release
cargo test -p orbit-escrow

# 2. end-to-end demo: creates + friendbot-funds 3 testnet accounts,
#    uploads & deploys the contract, funds a 2+3+5 XLM escrow,
#    releases milestone 1, disputes milestone 2, arbiter refunds it.
npm install
npm run demo

# 3. web app: connect Freighter (Test Net), create + fund your own escrow,
#    release/dispute/claim/resolve milestones, read live state from RPC.
#    SDK bundles are served locally from node_modules (CDN fallback).
npm run serve   # http://localhost:4321
```

Contract unit tests (4 tests: full flow, claim-after-deadline, arbiter
resolve both ways, and guard rails — double-fund, bad index, stranger
dispute, re-initialize, empty/non-positive milestones) run with
`cargo test -p orbit-escrow`.

Testnet keys created by the demo are saved to `.keys.json` (mode 600, gitignored).

## Why Stellar

Sub-cent fees and ~5s finality make per-milestone releases practical even for
small gigs; native USDC + anchors make the payout leg real for freelancers in
Indonesia and other remittance corridors, where platform escrow fees and
withdrawal delays eat 5–20% of a gig.

## Roadmap

- USDC mainnet preset, milestone templates, email/Telegram notifications
- Reputation receipts (released milestones as verifiable work history)

MIT License.
