use cosmwasm_schema::cw_serde;
use cosmwasm_std::{Addr, Uint128};
use cw_storage_plus::{Item, Map};

pub const PRECISION: u128 = 1_000_000_000_000_000_000;

#[cw_serde]
pub struct Config {
    pub staking_token: Addr,
    pub reward_token: Addr,
    pub admin: Addr,
    pub reward_rate_per_second: Uint128,
}

#[cw_serde]
pub struct StakingState {
    pub total_staked: Uint128,
    pub reward_per_token: Uint128,
    pub last_updated: u64,
}

#[cw_serde]
pub struct UserInfo {
    pub staked: Uint128,
    pub reward_per_token_paid: Uint128,
    pub rewards: Uint128,
}

pub const CONFIG: Item<Config> = Item::new("config");
pub const STAKING_STATE: Item<StakingState> = Item::new("staking_state");
pub const USERS: Map<&Addr, UserInfo> = Map::new("users");
