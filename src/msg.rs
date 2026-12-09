use cosmwasm_schema::{cw_serde, QueryResponses};
use cosmwasm_std::{Addr, Uint128};
use cw20::Cw20ReceiveMsg;

#[cw_serde]
pub struct InstantiateMsg {
    pub staking_token: String,
    pub reward_token: String,
    pub admin: String,
    /// Reward-token base units distributed per second across all stakers.
    pub reward_rate_per_second: Uint128,
}

#[cw_serde]
pub enum ExecuteMsg {
    Receive(Cw20ReceiveMsg),
    Unstake { amount: Uint128 },
    Claim {},
    UpdateRewardRate { reward_rate_per_second: Uint128 },
    UpdateAdmin { admin: String },
}

#[cw_serde]
pub enum ReceiveHookMsg {
    Stake {},
    FundRewards {},
}

#[cw_serde]
#[derive(QueryResponses)]
pub enum QueryMsg {
    #[returns(ConfigResponse)]
    Config {},
    #[returns(StakingStateResponse)]
    StakingState {},
    #[returns(UserInfoResponse)]
    UserInfo { address: String },
}

#[cw_serde]
pub struct ConfigResponse {
    pub staking_token: Addr,
    pub reward_token: Addr,
    pub admin: Addr,
    pub reward_rate_per_second: Uint128,
}

#[cw_serde]
pub struct StakingStateResponse {
    pub total_staked: Uint128,
    pub reward_per_token: Uint128,
    pub last_updated: u64,
}

#[cw_serde]
pub struct UserInfoResponse {
    pub address: Addr,
    pub staked: Uint128,
    pub claimable_rewards: Uint128,
}
