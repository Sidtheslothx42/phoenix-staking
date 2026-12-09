# Generic CW20 staking contract

This repository contains a generic CosmWasm staking contract for CW20 tokens. Phoenix-1 is the first deployment target, but the contract does not hard-code Phoenix-1, a token ticker, a token address, or a chain endpoint.

The contract supports:

- CW20 staking through `Send` with the `Stake` hook.
- Immediate unstaking with no unbonding period.
- Time-based rewards distributed proportionally to each staker's balance.
- A separately configurable CW20 reward token.
- Admin-controlled reward rate and admin address.
- External reward funding through `Send` with the `FundRewards` hook.

## Reward calculation

The configured `reward_rate_per_second` is distributed across the total amount staked. Each account earns the following share for each elapsed period:

```text
account reward = account stake / total stake * reward rate * elapsed seconds
```

The contract records rewards in the reward token's smallest unit. It uses fixed-point accounting with 18 decimal places. The reward token balance is held by the staking contract, so the admin must fund enough rewards before users claim them.

## Configure before instantiation

The instantiate message must provide these values:

| Field | Required value | Example | Notes |
|---|---|---|---|
| `staking_token` | CW20 contract address | `terra1...` | Token users deposit. It must be deployed on the same chain as this contract. |
| `reward_token` | CW20 contract address | `terra1...` | Token paid to stakers. It can be the same token as `staking_token`. |
| `admin` | Bech32 address | `terra1...` | Address allowed to change the reward rate and transfer admin rights. |
| `reward_rate_per_second` | Integer in reward-token base units | `1000000` | Total rewards emitted per second across all stakers. Use the reward token's decimals when converting from a human amount. |

The deployment process must also choose these chain-specific values outside the contract:

- Chain ID. The Phoenix-1 example uses `phoenix-1`.
- RPC and REST endpoints.
- Code ID returned by storing the compiled contract.
- Gas price, fee denomination, and wallet used to upload, instantiate, fund, and administer the contract.
- The final CW20 addresses for the staking and reward tokens.

Do not put private keys or wallet mnemonics in this repository.

## Phoenix-1 example

Replace the placeholder addresses and amounts before running commands. The exact CLI flags can vary by wallet and Terra tooling version.

```json
{
  "staking_token": "terra1stakingtoken...",
  "reward_token": "terra1rewardtoken...",
  "admin": "terra1admin...",
  "reward_rate_per_second": "1000000"
}
```

A typical deployment sequence is:

```text
1. Build and optimize the wasm artifact.
2. Store the artifact on phoenix-1 and record the returned code ID.
3. Instantiate with the JSON above.
4. Fund the staking contract by calling reward_token.Send(contract, amount, {"fund_rewards": {}}).
5. Users stake by calling staking_token.Send(contract, amount, {"stake": {}}).
6. Users query UserInfo, call Claim, or call Unstake with an amount.
```

The `Receive` sender is the CW20 contract, not the wallet. This is why token addresses are validated for both staking and reward funding.

## Execute messages

### Stake

Call `Send` on the configured staking token:

```json
{
  "send": {
    "contract": "<staking-contract>",
    "amount": "1000000",
    "msg": "eyJzdGFrZSI6e319"
  }
}
```

The base64 payload above decodes to `{"stake":{}}`. Client libraries should encode the JSON instead of hard-coding the base64 value.

### Unstake immediately

Call the staking contract:

```json
{"unstake":{"amount":"1000000"}}
```

The contract sends the CW20 tokens back in the same transaction. There is no unbonding period.

### Fund rewards

Call `Send` on the configured reward token with the hook `{"fund_rewards":{}}`. Funding does not change the emission rate. The admin controls the rate separately.

### Claim rewards

Call:

```json
{"claim":{}}
```

Claims are paid from the reward-token balance held by the contract. The funding wallet must ensure that the balance covers accrued claims.

### Admin operations

Only `admin` can call these messages:

```json
{"update_reward_rate":{"reward_rate_per_second":"1000000"}}
{"update_admin":{"admin":"terra1newadmin..."}}
```

## Query messages

- `{"config":{}}` returns token addresses, admin, and the configured rate.
- `{"staking_state":{}}` returns total staked amount and the current global reward accumulator.
- `{"user_info":{"address":"terra1user..."}}` returns a user's staked amount and claimable rewards.

## Build and test

```bash
cargo test
cargo run --features schema --bin schema
RUSTFLAGS='-C link-arg=--allow-undefined' cargo build --release --target wasm32-unknown-unknown
```

For a production deployment, use a reproducible CosmWasm optimizer image and verify the resulting wasm checksum before storing it on-chain.

## Contract assumptions

This first version assumes standard CW20 behavior. Fee-on-transfer tokens, rebasing tokens, native-coin staking, emergency withdrawals, pause controls, and a scheduled reward period are outside the current interface. Add those behaviors as explicit requirements before changing the contract API.
