use cosmwasm_std::{
    entry_point, to_json_binary, Addr, Binary, Deps, DepsMut, Env, MessageInfo, Response,
    StdResult, Uint128, WasmMsg,
};
use cw20::{Cw20ExecuteMsg, Cw20ReceiveMsg};

use crate::{
    error::ContractError,
    msg::{
        ConfigResponse, ExecuteMsg, InstantiateMsg, QueryMsg, ReceiveHookMsg, StakingStateResponse,
        UserInfoResponse,
    },
    state::{Config, StakingState, UserInfo, CONFIG, PRECISION, STAKING_STATE, USERS},
};

#[entry_point]
pub fn instantiate(
    deps: DepsMut,
    env: Env,
    _info: MessageInfo,
    msg: InstantiateMsg,
) -> Result<Response, ContractError> {
    let staking_token = deps.api.addr_validate(&msg.staking_token)?;
    let reward_token = deps.api.addr_validate(&msg.reward_token)?;
    let admin = deps.api.addr_validate(&msg.admin)?;

    CONFIG.save(
        deps.storage,
        &Config {
            staking_token,
            reward_token,
            admin,
            reward_rate_per_second: msg.reward_rate_per_second,
        },
    )?;
    STAKING_STATE.save(
        deps.storage,
        &StakingState {
            total_staked: Uint128::zero(),
            reward_per_token: Uint128::zero(),
            last_updated: env.block.time.seconds(),
        },
    )?;

    Ok(Response::new().add_attribute("action", "instantiate"))
}

#[entry_point]
pub fn execute(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: ExecuteMsg,
) -> Result<Response, ContractError> {
    match msg {
        ExecuteMsg::Receive(msg) => receive_cw20(deps, env, info, msg),
        ExecuteMsg::Unstake { amount } => unstake(deps, env, info, amount),
        ExecuteMsg::Claim {} => claim(deps, env, info),
        ExecuteMsg::UpdateRewardRate {
            reward_rate_per_second,
        } => update_reward_rate(deps, env, info, reward_rate_per_second),
        ExecuteMsg::UpdateAdmin { admin } => update_admin(deps, info, admin),
    }
}

fn receive_cw20(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    msg: Cw20ReceiveMsg,
) -> Result<Response, ContractError> {
    let hook: ReceiveHookMsg = cosmwasm_std::from_json(&msg.msg)?;
    let config = CONFIG.load(deps.storage)?;

    match hook {
        ReceiveHookMsg::Stake {} => {
            if info.sender != config.staking_token {
                return Err(ContractError::InvalidToken {
                    expected: config.staking_token.to_string(),
                    received: info.sender.to_string(),
                });
            }
            stake(deps, env, msg.sender, msg.amount)
        }
        ReceiveHookMsg::FundRewards {} => {
            if info.sender != config.reward_token {
                return Err(ContractError::InvalidToken {
                    expected: config.reward_token.to_string(),
                    received: info.sender.to_string(),
                });
            }
            update_global_rewards(deps.storage, &env)?;
            Ok(Response::new()
                .add_attribute("action", "fund_rewards")
                .add_attribute("amount", msg.amount))
        }
    }
}

fn stake(
    deps: DepsMut,
    env: Env,
    sender: String,
    amount: Uint128,
) -> Result<Response, ContractError> {
    if amount.is_zero() {
        return Err(ContractError::ZeroAmount);
    }
    let sender = deps.api.addr_validate(&sender)?;
    update_global_rewards(deps.storage, &env)?;
    let state = STAKING_STATE.load(deps.storage)?;
    let mut user = USERS.may_load(deps.storage, &sender)?.unwrap_or(UserInfo {
        staked: Uint128::zero(),
        reward_per_token_paid: state.reward_per_token,
        rewards: Uint128::zero(),
    });
    accrue_user(&mut user, state.reward_per_token)?;
    user.staked = user
        .staked
        .checked_add(amount)
        .map_err(|_| ContractError::ArithmeticOverflow)?;
    user.reward_per_token_paid = state.reward_per_token;
    USERS.save(deps.storage, &sender, &user)?;

    STAKING_STATE.update(deps.storage, |mut state| -> Result<_, ContractError> {
        state.total_staked = state
            .total_staked
            .checked_add(amount)
            .map_err(|_| ContractError::ArithmeticOverflow)?;
        Ok(state)
    })?;

    Ok(Response::new()
        .add_attribute("action", "stake")
        .add_attribute("staker", sender)
        .add_attribute("amount", amount))
}

fn unstake(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    amount: Uint128,
) -> Result<Response, ContractError> {
    if amount.is_zero() {
        return Err(ContractError::ZeroAmount);
    }
    update_global_rewards(deps.storage, &env)?;
    let state = STAKING_STATE.load(deps.storage)?;
    let mut user = USERS.load(deps.storage, &info.sender)?;
    if user.staked < amount {
        return Err(ContractError::InsufficientStake);
    }
    accrue_user(&mut user, state.reward_per_token)?;
    user.staked = user.staked.checked_sub(amount).unwrap();
    user.reward_per_token_paid = state.reward_per_token;
    USERS.save(deps.storage, &info.sender, &user)?;
    STAKING_STATE.update(deps.storage, |mut state| -> Result<_, ContractError> {
        state.total_staked = state.total_staked.checked_sub(amount).unwrap();
        Ok(state)
    })?;

    let config = CONFIG.load(deps.storage)?;
    let transfer = Cw20ExecuteMsg::Transfer {
        recipient: info.sender.to_string(),
        amount,
    };
    Ok(Response::new()
        .add_message(WasmMsg::Execute {
            contract_addr: config.staking_token.to_string(),
            msg: to_json_binary(&transfer)?,
            funds: vec![],
        })
        .add_attribute("action", "unstake")
        .add_attribute("staker", info.sender)
        .add_attribute("amount", amount))
}

fn claim(deps: DepsMut, env: Env, info: MessageInfo) -> Result<Response, ContractError> {
    update_global_rewards(deps.storage, &env)?;
    let state = STAKING_STATE.load(deps.storage)?;
    let mut user = USERS.load(deps.storage, &info.sender)?;
    accrue_user(&mut user, state.reward_per_token)?;
    if user.rewards.is_zero() {
        return Err(ContractError::NoClaimableRewards);
    }
    let amount = user.rewards;
    let config = CONFIG.load(deps.storage)?;
    user.rewards = Uint128::zero();
    user.reward_per_token_paid = state.reward_per_token;
    USERS.save(deps.storage, &info.sender, &user)?;

    let transfer = Cw20ExecuteMsg::Transfer {
        recipient: info.sender.to_string(),
        amount,
    };
    Ok(Response::new()
        .add_message(WasmMsg::Execute {
            contract_addr: config.reward_token.to_string(),
            msg: to_json_binary(&transfer)?,
            funds: vec![],
        })
        .add_attribute("action", "claim")
        .add_attribute("recipient", info.sender)
        .add_attribute("amount", amount))
}

fn update_reward_rate(
    deps: DepsMut,
    env: Env,
    info: MessageInfo,
    reward_rate_per_second: Uint128,
) -> Result<Response, ContractError> {
    assert_admin(deps.as_ref(), &info.sender)?;
    update_global_rewards(deps.storage, &env)?;
    CONFIG.update(deps.storage, |mut config| -> Result<_, ContractError> {
        config.reward_rate_per_second = reward_rate_per_second;
        Ok(config)
    })?;
    Ok(Response::new()
        .add_attribute("action", "update_reward_rate")
        .add_attribute("reward_rate_per_second", reward_rate_per_second))
}

fn update_admin(
    deps: DepsMut,
    info: MessageInfo,
    admin: String,
) -> Result<Response, ContractError> {
    assert_admin(deps.as_ref(), &info.sender)?;
    let admin = deps.api.addr_validate(&admin)?;
    CONFIG.update(deps.storage, |mut config| -> Result<_, ContractError> {
        config.admin = admin.clone();
        Ok(config)
    })?;
    Ok(Response::new()
        .add_attribute("action", "update_admin")
        .add_attribute("admin", admin))
}

fn assert_admin(deps: Deps, sender: &Addr) -> Result<(), ContractError> {
    if CONFIG.load(deps.storage)?.admin != *sender {
        return Err(ContractError::Unauthorized);
    }
    Ok(())
}

fn update_global_rewards(
    storage: &mut dyn cosmwasm_std::Storage,
    env: &Env,
) -> Result<(), ContractError> {
    let config = CONFIG.load(storage)?;
    STAKING_STATE.update(storage, |mut state| -> Result<_, ContractError> {
        let elapsed = env.block.time.seconds().saturating_sub(state.last_updated) as u128;
        if elapsed > 0 && !state.total_staked.is_zero() {
            let reward = config
                .reward_rate_per_second
                .u128()
                .checked_mul(elapsed)
                .ok_or(ContractError::ArithmeticOverflow)?;
            let increment = reward
                .checked_mul(PRECISION)
                .ok_or(ContractError::ArithmeticOverflow)?
                .checked_div(state.total_staked.u128())
                .ok_or(ContractError::ArithmeticOverflow)?;
            state.reward_per_token = state
                .reward_per_token
                .checked_add(Uint128::new(increment))
                .map_err(|_| ContractError::ArithmeticOverflow)?;
        }
        state.last_updated = env.block.time.seconds();
        Ok(state)
    })?;
    Ok(())
}

fn accrue_user(user: &mut UserInfo, reward_per_token: Uint128) -> Result<(), ContractError> {
    let delta = reward_per_token
        .checked_sub(user.reward_per_token_paid)
        .map_err(|_| ContractError::ArithmeticOverflow)?;
    let earned = user
        .staked
        .u128()
        .checked_mul(delta.u128())
        .ok_or(ContractError::ArithmeticOverflow)?
        .checked_div(PRECISION)
        .ok_or(ContractError::ArithmeticOverflow)?;
    user.rewards = user
        .rewards
        .checked_add(Uint128::new(earned))
        .map_err(|_| ContractError::ArithmeticOverflow)?;
    Ok(())
}

#[entry_point]
pub fn query(deps: Deps, env: Env, msg: QueryMsg) -> StdResult<Binary> {
    match msg {
        QueryMsg::Config {} => to_json_binary(&query_config(deps)?),
        QueryMsg::StakingState {} => to_json_binary(&query_staking_state(deps, env)?),
        QueryMsg::UserInfo { address } => to_json_binary(&query_user_info(deps, env, address)?),
    }
}

fn query_config(deps: Deps) -> StdResult<ConfigResponse> {
    let config = CONFIG.load(deps.storage)?;
    Ok(ConfigResponse {
        staking_token: config.staking_token,
        reward_token: config.reward_token,
        admin: config.admin,
        reward_rate_per_second: config.reward_rate_per_second,
    })
}

fn query_staking_state(deps: Deps, env: Env) -> StdResult<StakingStateResponse> {
    let mut state = STAKING_STATE.load(deps.storage)?;
    let config = CONFIG.load(deps.storage)?;
    let elapsed = env.block.time.seconds().saturating_sub(state.last_updated) as u128;
    if elapsed > 0 && !state.total_staked.is_zero() {
        let reward = config.reward_rate_per_second.u128() * elapsed;
        let increment = reward * PRECISION / state.total_staked.u128();
        state.reward_per_token = state
            .reward_per_token
            .checked_add(Uint128::new(increment))?;
    }
    Ok(StakingStateResponse {
        total_staked: state.total_staked,
        reward_per_token: state.reward_per_token,
        last_updated: env.block.time.seconds(),
    })
}

fn query_user_info(deps: Deps, env: Env, address: String) -> StdResult<UserInfoResponse> {
    let address = deps.api.addr_validate(&address)?;
    let mut user = USERS.may_load(deps.storage, &address)?.unwrap_or(UserInfo {
        staked: Uint128::zero(),
        reward_per_token_paid: Uint128::zero(),
        rewards: Uint128::zero(),
    });
    let state = query_staking_state(deps, env)?;
    accrue_user(&mut user, state.reward_per_token)
        .map_err(|e| cosmwasm_std::StdError::generic_err(e.to_string()))?;
    Ok(UserInfoResponse {
        address,
        staked: user.staked,
        claimable_rewards: user.rewards,
    })
}
