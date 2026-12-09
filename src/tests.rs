use cosmwasm_std::testing::{message_info, mock_dependencies, mock_env};
use cosmwasm_std::{from_json, Uint128};

use crate::contract::{instantiate, query};
use crate::msg::{ConfigResponse, InstantiateMsg, QueryMsg};

#[test]
fn instantiate_stores_configuration() {
    let mut deps = mock_dependencies();
    let env = mock_env();
    let info = message_info(&deps.api.addr_make("deployer"), &[]);
    let staking_token = deps.api.addr_make("staking-token");
    let reward_token = deps.api.addr_make("reward-token");
    let admin = deps.api.addr_make("admin");

    instantiate(
        deps.as_mut(),
        env,
        info,
        InstantiateMsg {
            staking_token: staking_token.to_string(),
            reward_token: reward_token.to_string(),
            admin: admin.to_string(),
            reward_rate_per_second: Uint128::new(42),
        },
    )
    .unwrap();

    let response = query(deps.as_ref(), mock_env(), QueryMsg::Config {}).unwrap();
    let config: ConfigResponse = from_json(response).unwrap();
    assert_eq!(config.staking_token, staking_token);
    assert_eq!(config.reward_token, reward_token);
    assert_eq!(config.admin, admin);
    assert_eq!(config.reward_rate_per_second, Uint128::new(42));
}
