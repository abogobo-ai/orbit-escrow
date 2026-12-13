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
The web demo (`npm run serve`) reads this state straight from Soroban RPC.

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

# 3. web demo
npm run serve   # http://localhost:4321
```

Testnet keys created by the demo are saved to `.keys.json` (mode 600, gitignored).

## Why Stellar

Sub-cent fees and ~5s finality make per-milestone releases practical even for
small gigs; native USDC + anchors make the payout leg real for freelancers in
Indonesia and other remittance corridors, where platform escrow fees and
withdrawal delays eat 5–20% of a gig.

## Roadmap

- Freighter wallet connect + create-escrow form in the web app
- USDC mainnet preset, milestone templates, email/Telegram notifications
- Reputation receipts (released milestones as verifiable work history)

MIT License.
