use anchor_lang::prelude::*;
use anchor_spl::token::{
    close_account, transfer_checked, CloseAccount, Mint, Token, TokenAccount, TransferChecked,
};

use crate::{
    constants::*,
    error::ShowdownError,
    events::Closed,
    state::{Showdown, Status},
};

/// Closes a final showdown and its vault; the rent and any dust go to the keeper.
///
/// The program cannot see unpaid entries (an entry does not store its
/// showdown): an unpaid winning or refunded entry keeps at least `MIN_STAKE`
/// in the vault and blocks the close, but an unpaid losing entry does not, so
/// the keeper pays every entry out first.
#[derive(Accounts)]
pub struct CloseShowdown<'info> {
    #[account(mut, address = KEEPER @ ShowdownError::NotKeeper)]
    pub keeper: Signer<'info>,
    #[account(mut, close = keeper)]
    pub showdown: Account<'info, Showdown>,
    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = showdown,
        associated_token::token_program = token_program
    )]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, token::mint = usdc_mint, token::authority = keeper)]
    pub keeper_usdc: Account<'info, TokenAccount>,
    #[account(address = USDC_MINT)]
    pub usdc_mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
}

pub fn handle_close_showdown(ctx: Context<CloseShowdown>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let showdown = &ctx.accounts.showdown;

    let status = showdown.effective_status(now);
    require!(
        matches!(status, Status::SettledA | Status::SettledB | Status::Void),
        ShowdownError::NotFinal
    );
    let dust = ctx.accounts.vault.amount;
    require!(dust < CLOSE_DUST_MAX, ShowdownError::VaultNotEmpty);

    let id = showdown.id.to_le_bytes();
    let seeds: &[&[u8]] = &[SHOWDOWN_SEED, &id, &[showdown.bump]];
    if dust > 0 {
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.key(),
                TransferChecked {
                    from: ctx.accounts.vault.to_account_info(),
                    mint: ctx.accounts.usdc_mint.to_account_info(),
                    to: ctx.accounts.keeper_usdc.to_account_info(),
                    authority: showdown.to_account_info(),
                },
                &[seeds],
            ),
            dust,
            ctx.accounts.usdc_mint.decimals,
        )?;
    }
    close_account(CpiContext::new_with_signer(
        ctx.accounts.token_program.key(),
        CloseAccount {
            account: ctx.accounts.vault.to_account_info(),
            destination: ctx.accounts.keeper.to_account_info(),
            authority: showdown.to_account_info(),
        },
        &[seeds],
    ))?;

    emit!(Closed {
        showdown: showdown.key(),
        id: showdown.id,
        status,
        void_reason: showdown.void_reason,
        total_a: showdown.total_a,
        total_b: showdown.total_b,
        start_price_a: showdown.start_price_a,
        start_price_b: showdown.start_price_b,
        end_price_a: showdown.end_price_a,
        end_price_b: showdown.end_price_b,
        dust,
    });
    // `close = keeper` closes the showdown account when the instruction exits.
    Ok(())
}
