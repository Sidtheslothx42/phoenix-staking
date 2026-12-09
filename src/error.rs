use cosmwasm_std::StdError;
use thiserror::Error;

#[derive(Error, Debug, PartialEq)]
pub enum ContractError {
    #[error("unauthorized")]
    Unauthorized,
    #[error("invalid token: expected {expected}, received {received}")]
    InvalidToken { expected: String, received: String },
    #[error("amount must be greater than zero")]
    ZeroAmount,
    #[error("insufficient staked balance")]
    InsufficientStake,
    #[error("no claimable rewards")]
    NoClaimableRewards,
    #[error("insufficient funded rewards")]
    InsufficientFundedRewards,
    #[error("arithmetic overflow")]
    ArithmeticOverflow,
    #[error(transparent)]
    Std(#[from] StdError),
}
