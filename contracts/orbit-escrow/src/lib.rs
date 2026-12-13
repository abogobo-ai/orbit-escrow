#![no_std]
//! OrbitEscrow — milestone escrow for freelance work on Stellar (Soroban).
//!
//! A client locks the full project budget in the contract, split into
//! milestones. Each milestone can be:
//!   * released by the client (freelancer gets paid),
//!   * claimed by the freelancer after the deadline if the client goes silent
//!     (auto-release protection), or
//!   * disputed by either party and resolved by a neutral arbiter.
//! Funds never sit in a platform wallet: the contract is the escrow.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token, Address, Env, Vec,
};

#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Client,
    Freelancer,
    Arbiter,
    Token,
    Deadline, // ledger sequence after which the freelancer may claim
    Funded,
    Milestones, // Vec<i128> amounts
    States,     // Vec<u32> 0=pending 1=released 2=claimed 3=disputed 4=refunded
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    AlreadyFunded = 3,
    NotFunded = 4,
    BadMilestone = 5,
    BadState = 6,
    DeadlineNotReached = 7,
    EmptyMilestones = 8,
    NonPositiveAmount = 9,
}

const PENDING: u32 = 0;
const RELEASED: u32 = 1;
const CLAIMED: u32 = 2;
const DISPUTED: u32 = 3;
const REFUNDED: u32 = 4;

#[contract]
pub struct OrbitEscrow;

#[contractimpl]
impl OrbitEscrow {
    /// Set up one escrow agreement. `milestones` are token amounts (stroops
    /// for XLM) that must sum to the amount the client will fund.
    /// `deadline_ledger` is the ledger sequence after which unreleased,
    /// undisputed milestones become claimable by the freelancer.
    pub fn initialize(
        env: Env,
        client: Address,
        freelancer: Address,
        arbiter: Address,
        token: Address,
        milestones: Vec<i128>,
        deadline_ledger: u32,
    ) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Client) {
            return Err(Error::AlreadyInitialized);
        }
        if milestones.is_empty() {
            return Err(Error::EmptyMilestones);
        }
        let mut states = Vec::new(&env);
        for amount in milestones.iter() {
            if amount <= 0 {
                return Err(Error::NonPositiveAmount);
            }
            states.push_back(PENDING);
        }
        let s = env.storage().instance();
        s.set(&DataKey::Client, &client);
        s.set(&DataKey::Freelancer, &freelancer);
        s.set(&DataKey::Arbiter, &arbiter);
        s.set(&DataKey::Token, &token);
        s.set(&DataKey::Deadline, &deadline_ledger);
        s.set(&DataKey::Funded, &false);
        s.set(&DataKey::Milestones, &milestones);
        s.set(&DataKey::States, &states);
        Ok(())
    }

    /// Client locks the full budget (sum of milestones) into the contract.
    pub fn fund(env: Env) -> Result<i128, Error> {
        let client = Self::client(&env)?;
        client.require_auth();
        if Self::funded(&env) {
            return Err(Error::AlreadyFunded);
        }
        let total = Self::total(env.clone());
        let token_client = token::Client::new(&env, &Self::token(&env)?);
        token_client.transfer(&client, &env.current_contract_address(), &total);
        env.storage().instance().set(&DataKey::Funded, &true);
        Ok(total)
    }

    /// Client approves a milestone: pay the freelancer.
    pub fn release(env: Env, index: u32) -> Result<(), Error> {
        Self::client(&env)?.require_auth();
        Self::pay(&env, index, RELEASED, true)
    }

    /// Freelancer claims a pending milestone after the deadline
    /// (client went silent). Disputed milestones are excluded.
    pub fn claim_after_deadline(env: Env, index: u32) -> Result<(), Error> {
        Self::freelancer(&env)?.require_auth();
        if env.ledger().sequence() < Self::deadline(&env)? {
            return Err(Error::DeadlineNotReached);
        }
        Self::pay(&env, index, CLAIMED, true)
    }

    /// Either party freezes a pending milestone for the arbiter.
    pub fn dispute(env: Env, index: u32, caller: Address) -> Result<(), Error> {
        caller.require_auth();
        let client = Self::client(&env)?;
        let freelancer = Self::freelancer(&env)?;
        if caller != client && caller != freelancer {
            return Err(Error::BadState);
        }
        Self::set_state(&env, index, PENDING, DISPUTED)
    }

    /// Arbiter resolves a disputed milestone to freelancer or back to client.
    pub fn resolve(env: Env, index: u32, to_freelancer: bool) -> Result<(), Error> {
        Self::arbiter(&env)?.require_auth();
        let mut states = Self::states(&env)?;
        if Self::state_at(&states, index)? != DISPUTED {
            return Err(Error::BadState);
        }
        // temporarily back to pending so pay() accepts it, then pay() sets final
        states.set(index, PENDING);
        env.storage().instance().set(&DataKey::States, &states);
        if to_freelancer {
            Self::pay(&env, index, RELEASED, true)
        } else {
            Self::pay(&env, index, REFUNDED, false)
        }
    }

    // ---- views ----
    pub fn total(env: Env) -> i128 {
        Self::milestones(&env)
            .map(|m| m.iter().sum())
            .unwrap_or(0)
    }

    pub fn is_funded(env: Env) -> bool {
        Self::funded(&env)
    }

    pub fn milestone_states(env: Env) -> Vec<u32> {
        Self::states(&env).unwrap_or(Vec::new(&env))
    }

    pub fn milestone_amounts(env: Env) -> Vec<i128> {
        Self::milestones(&env).unwrap_or(Vec::new(&env))
    }

    pub fn parties(env: Env) -> (Address, Address, Address) {
        (
            Self::client(&env).unwrap(),
            Self::freelancer(&env).unwrap(),
            Self::arbiter(&env).unwrap(),
        )
    }

    // ---- internals ----
    fn pay(env: &Env, index: u32, final_state: u32, to_freelancer: bool) -> Result<(), Error> {
        if !Self::funded(env) {
            return Err(Error::NotFunded);
        }
        let amounts = Self::milestones(env)?;
        let amount = amounts.get(index).ok_or(Error::BadMilestone)?;
        Self::set_state(env, index, PENDING, final_state)?;
        let dest = if to_freelancer {
            Self::freelancer(env)?
        } else {
            Self::client(env)?
        };
        let token_client = token::Client::new(env, &Self::token(env)?);
        token_client.transfer(&env.current_contract_address(), &dest, &amount);
        Ok(())
    }

    fn set_state(env: &Env, index: u32, expect: u32, next: u32) -> Result<(), Error> {
        let mut states = Self::states(env)?;
        if Self::state_at(&states, index)? != expect {
            return Err(Error::BadState);
        }
        states.set(index, next);
        env.storage().instance().set(&DataKey::States, &states);
        Ok(())
    }

    fn state_at(states: &Vec<u32>, index: u32) -> Result<u32, Error> {
        states.get(index).ok_or(Error::BadMilestone)
    }

    fn funded(env: &Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::Funded)
            .unwrap_or(false)
    }

    fn milestones(env: &Env) -> Result<Vec<i128>, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Milestones)
            .ok_or(Error::NotInitialized)
    }

    fn states(env: &Env) -> Result<Vec<u32>, Error> {
        env.storage()
            .instance()
            .get(&DataKey::States)
            .ok_or(Error::NotInitialized)
    }

    fn client(env: &Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Client)
            .ok_or(Error::NotInitialized)
    }

    fn freelancer(env: &Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Freelancer)
            .ok_or(Error::NotInitialized)
    }

    fn arbiter(env: &Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Arbiter)
            .ok_or(Error::NotInitialized)
    }

    fn token(env: &Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Token)
            .ok_or(Error::NotInitialized)
    }

    fn deadline(env: &Env) -> Result<u32, Error> {
        env.storage()
            .instance()
            .get(&DataKey::Deadline)
            .ok_or(Error::NotInitialized)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::{testutils::Address as _, token::StellarAssetClient, Address, Env};

    #[test]
    fn escrow_flow() {
        let env = Env::default();
        env.mock_all_auths();
        let client = Address::generate(&env);
        let freelancer = Address::generate(&env);
        let arbiter = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(client.clone());
        let token = token_id.address();
        StellarAssetClient::new(&env, &token).mint(&client, &1_000);

        let id = env.register(OrbitEscrow, ());
        let c = OrbitEscrowClient::new(&env, &id);
        c.initialize(
            &client,
            &freelancer,
            &arbiter,
            &token,
            &Vec::from_array(&env, [400i128, 600]),
            &100u32,
        );
        assert_eq!(c.fund(), 1_000);
        c.release(&0);
        assert_eq!(token::Client::new(&env, &token).balance(&freelancer), 400);
        c.dispute(&1, &client);
        c.resolve(&1, &false);
        assert_eq!(token::Client::new(&env, &token).balance(&client), 600);
        assert_eq!(c.milestone_states(), Vec::from_array(&env, [1u32, 4]));
    }
}
