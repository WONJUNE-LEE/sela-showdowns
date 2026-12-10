use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};

use crate::{
    constants::*,
    error::ShowdownError,
    events::ShowdownCreated,
    pump::{PumpPool, WSOL_MINT},
    state::{Showdown, Status},
};

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct CreateShowdown<'info> {
    #[account(mut, address = KEEPER @ ShowdownError::NotKeeper)]
    pub keeper: Signer<'info>,
    /// `init_if_needed` so that two first entries, each sent with this
    /// instruction, both land: a showdown that already exists is only checked
    /// against the call (see the handler).
    #[account(
        init_if_needed,
        payer = keeper,
        space = 8 + Showdown::INIT_SPACE,
        seeds = [SHOWDOWN_SEED, &id.to_le_bytes()],
        bump
    )]
    pub showdown: Account<'info, Showdown>,
    /// CHECK: only its address is used; it must be `pool_a`'s base mint.
    pub token_a: UncheckedAccount<'info>,
    /// CHECK: only its address is used; it must be `pool_b`'s base mint.
    pub token_b: UncheckedAccount<'info>,
    /// CHECK: parsed and checked as a PumpSwap pool in the handler.
    pub pool_a: UncheckedAccount<'info>,
    /// CHECK: parsed and checked as a PumpSwap pool in the handler.
    pub pool_b: UncheckedAccount<'info>,
    #[account(address = USDC_MINT)]
    pub usdc_mint: Account<'info, Mint>,
    /// Holds every stake of this showdown. `init_if_needed` because anyone can
    /// create this associated token account before the keeper does.
    #[account(
        init_if_needed,
        payer = keeper,
        associated_token::mint = usdc_mint,
        associated_token::authority = showdown,
        associated_token::token_program = token_program
    )]
    pub vault: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handle_create_showdown(
    ctx: Context<CreateShowdown>,
    id: u64,
    lock_ts: i64,
    end_ts: i64,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(
        now < lock_ts && lock_ts < end_ts,
        ShowdownError::InvalidSchedule
    );

    let token_a = ctx.accounts.token_a.key();
    let token_b = ctx.accounts.token_b.key();
    require_keys_neq!(token_a, token_b, ShowdownError::SameToken);

    let pool_a = PumpPool::read(&ctx.accounts.pool_a)?;
    let pool_b = PumpPool::read(&ctx.accounts.pool_b)?;
    require_keys_eq!(pool_a.base_mint, token_a, ShowdownError::BaseMintMismatch);
    require_keys_eq!(pool_b.base_mint, token_b, ShowdownError::BaseMintMismatch);
    require_keys_eq!(pool_a.quote_mint, WSOL_MINT, ShowdownError::QuoteNotWsol);
    require_keys_eq!(pool_b.quote_mint, WSOL_MINT, ShowdownError::QuoteNotWsol);

    let showdown = &mut ctx.accounts.showdown;
    // Anchor writes the discriminator only when the instruction exits, so an
    // account created by this call still holds zeros here. Anchor already
    // checked that an existing account deserializes as a Showdown.
    let exists = showdown
        .to_account_info()
        .try_borrow_data()?
        .starts_with(Showdown::DISCRIMINATOR);
    if exists {
        require!(
            showdown.id == id
                && showdown.token_a == token_a
                && showdown.token_b == token_b
                && showdown.pool_a == ctx.accounts.pool_a.key()
                && showdown.pool_b == ctx.accounts.pool_b.key()
                && showdown.base_vault_a == pool_a.base_vault
                && showdown.quote_vault_a == pool_a.quote_vault
                && showdown.base_vault_b == pool_b.base_vault
                && showdown.quote_vault_b == pool_b.quote_vault
                && showdown.lock_ts == lock_ts
                && showdown.end_ts == end_ts,
            ShowdownError::OfferMismatch
        );
        // Same showdown: leave it (and its stakes) as it is, no event.
        return Ok(());
    }

    showdown.set_inner(Showdown {
        id,
        token_a,
        token_b,
        pool_a: ctx.accounts.pool_a.key(),
        pool_b: ctx.accounts.pool_b.key(),
        base_vault_a: pool_a.base_vault,
        quote_vault_a: pool_a.quote_vault,
        base_vault_b: pool_b.base_vault,
        quote_vault_b: pool_b.quote_vault,
        lock_ts,
        end_ts,
        total_a: 0,
        total_b: 0,
        start_price_a: 0,
        start_price_b: 0,
        end_price_a: 0,
        end_price_b: 0,
        start_price_ts: 0,
        end_price_ts: 0,
        start_pool_a: Default::default(),
        start_pool_b: Default::default(),
        end_pool_a: Default::default(),
        end_pool_b: Default::default(),
        status: Status::Open,
        void_reason: None,
        bump: ctx.bumps.showdown,
    });

    emit!(ShowdownCreated {
        showdown: showdown.key(),
        id,
        token_a,
        token_b,
        pool_a: showdown.pool_a,
        pool_b: showdown.pool_b,
        lock_ts,
        end_ts,
    });
    Ok(())
}
