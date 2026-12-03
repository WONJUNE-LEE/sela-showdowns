//! Reading PumpSwap pools (program `pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`).
//!
//! Layout of the `Pool` account (Anchor, see the PumpSwap IDL in
//! github.com/pump-fun/pump-public-docs, `idl/pump_amm.json`), byte offsets:
//!   0   discriminator [u8; 8]
//!   43  base_mint                 Pubkey
//!   75  quote_mint                Pubkey
//!   139 pool_base_token_account   Pubkey
//!   171 pool_quote_token_account  Pubkey
//!   245 virtual_quote_reserves    i128 (appended field; read as 0 on shorter, older pools)

use anchor_lang::prelude::*;

use crate::{error::ShowdownError, state::PoolReserves};

pub const PUMPSWAP_PROGRAM_ID: Pubkey = pubkey!("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA");
pub const WSOL_MINT: Pubkey = pubkey!("So11111111111111111111111111111111111111112");

const POOL_DISCRIMINATOR: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];
const BASE_MINT: usize = 43;
const QUOTE_MINT: usize = 75;
const BASE_VAULT: usize = 139;
const QUOTE_VAULT: usize = 171;
const VIRTUAL_QUOTE_RESERVES: usize = 245;
/// Shortest pool that holds every field up to the quote vault.
const POOL_MIN_LEN: usize = QUOTE_VAULT + 32;

/// `amount` (u64 LE) sits at offset 64 in SPL Token and Token-2022 accounts.
const TOKEN_AMOUNT: usize = 64;

pub struct PumpPool {
    pub base_mint: Pubkey,
    pub quote_mint: Pubkey,
    pub base_vault: Pubkey,
    pub quote_vault: Pubkey,
    pub virtual_quote_reserves: i128,
}

impl PumpPool {
    pub fn read(pool: &AccountInfo) -> Result<Self> {
        require_keys_eq!(
            *pool.owner,
            PUMPSWAP_PROGRAM_ID,
            ShowdownError::NotPumpSwapPool
        );
        let data = pool.try_borrow_data()?;
        require!(
            data.len() >= POOL_MIN_LEN && data[..8] == POOL_DISCRIMINATOR,
            ShowdownError::NotPumpSwapPool
        );
        let key = |at: usize| Pubkey::new_from_array(data[at..at + 32].try_into().unwrap());
        let virtual_quote_reserves = data
            .get(VIRTUAL_QUOTE_RESERVES..VIRTUAL_QUOTE_RESERVES + 16)
            .map_or(0, |raw| i128::from_le_bytes(raw.try_into().unwrap()));
        Ok(Self {
            base_mint: key(BASE_MINT),
            quote_mint: key(QUOTE_MINT),
            base_vault: key(BASE_VAULT),
            quote_vault: key(QUOTE_VAULT),
            virtual_quote_reserves,
        })
    }
}

/// The quote reserves the AMM actually prices trades against.
///
/// Source: pump-fun/pump-public-docs, `docs/PUMP_SWAP_README.md` ("Quoting:
/// effective quote reserves") and `docs/VIRTUAL_QUOTE_RESERVES_FEE_ADJUSTMENT.md`:
///
/// ```text
/// effective_quote_reserves = pool_quote_token_account.amount + Pool::virtual_quote_reserves
/// ```
///
/// `virtual_quote_reserves` is signed. It already subtracts the protocol and
/// creator fees waiting in the quote vault, and adds the extra quote of
/// "boosted" pools, so the sum equals real liquidity plus boost. The base side
/// is the raw base vault amount. PumpSwap guarantees the sum fits in a u64 and
/// is never negative; anything else returns `None`.
pub fn effective_quote_reserves(
    quote_vault_amount: u64,
    virtual_quote_reserves: i128,
) -> Option<u64> {
    let sum = i128::from(quote_vault_amount).checked_add(virtual_quote_reserves)?;
    u64::try_from(sum).ok()
}

fn token_amount(account: &AccountInfo) -> Result<u64> {
    let data = account.try_borrow_data()?;
    let raw = data
        .get(TOKEN_AMOUNT..TOKEN_AMOUNT + 8)
        .ok_or(ShowdownError::BadPoolReserves)?;
    Ok(u64::from_le_bytes(raw.try_into().unwrap()))
}

/// Reads a pool's current trading reserves. The caller must have checked that
/// the vaults are the pool's own.
pub fn read_reserves(
    pool: &AccountInfo,
    base_vault: &AccountInfo,
    quote_vault: &AccountInfo,
) -> Result<PoolReserves> {
    let pool = PumpPool::read(pool)?;
    let base = token_amount(base_vault)?;
    let quote = effective_quote_reserves(token_amount(quote_vault)?, pool.virtual_quote_reserves)
        .ok_or(ShowdownError::BadPoolReserves)?;
    // A zero reserve has no price.
    require!(base > 0 && quote > 0, ShowdownError::BadPoolReserves);
    Ok(PoolReserves { base, quote })
}
