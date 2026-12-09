use anchor_lang::prelude::*;

#[error_code]
pub enum ShowdownError {
    #[msg("Signer is not the keeper")]
    NotKeeper,
    #[msg("Need now < lock_ts < end_ts")]
    InvalidSchedule,
    #[msg("Account is not a PumpSwap pool")]
    NotPumpSwapPool,
    #[msg("Pool base mint does not match the token")]
    BaseMintMismatch,
    #[msg("Pool is not quoted in WSOL")]
    QuoteNotWsol,
    #[msg("Both sides use the same token")]
    SameToken,
    #[msg("Pool reserves are empty or out of range")]
    BadPoolReserves,
    #[msg("Account is not the stored pool or vault")]
    WrongPoolAccount,
    #[msg("Showdown is not in the required status")]
    WrongStatus,
    #[msg("Entries are closed")]
    EntriesClosed,
    #[msg("Stake is below the minimum")]
    StakeTooSmall,
    #[msg("Stake exceeds the per-user cap")]
    UserCapExceeded,
    #[msg("Stake exceeds the showdown cap")]
    TotalCapExceeded,
    #[msg("An entry cannot switch sides")]
    SideMismatch,
    #[msg("Outside the lock window")]
    OutsideLockWindow,
    #[msg("Outside the settle window")]
    OutsideSettleWindow,
    #[msg("Price must be positive")]
    ZeroPrice,
    #[msg("Price timestamp is too far from the clock")]
    StalePrice,
    #[msg("Showdown is not final yet")]
    NotFinal,
    #[msg("Token account is not owned by the entry's user")]
    WrongTokenOwner,
    #[msg("Account is not the entry's rent payer")]
    WrongRentPayer,
    #[msg("Arithmetic overflow")]
    MathOverflow,
    /// Appended last so the earlier error codes keep their numbers.
    #[msg("Showdown already exists with other tokens, pools or schedule")]
    OfferMismatch,
    #[msg("Vault still holds 1,000 USDC atoms or more")]
    VaultNotEmpty,
}
