use anchor_lang::prelude::*;
use anchor_spl::token::{transfer_checked, Mint, Token, TokenAccount, TransferChecked};

use crate::{
    constants::*,
    error::ShowdownError,
    events::PaidOut,
    state::{Entry, Showdown, Side, Status},
};

/// Pays one entry out and closes it. Anyone may send it (they only pay the fee).
#[derive(Accounts)]
pub struct Payout<'info> {
    pub showdown: Account<'info, Showdown>,
    #[account(
        mut,
        seeds = [ENTRY_SEED, showdown.key().as_ref(), entry.user.as_ref()],
        bump = entry.bump,
        close = rent_payer
    )]
    pub entry: Account<'info, Entry>,
    /// CHECK: gets the entry's rent back; must be the account that paid it.
    #[account(mut, address = entry.rent_payer @ ShowdownError::WrongRentPayer)]
    pub rent_payer: UncheckedAccount<'info>,
    #[account(
        mut,
        token::mint = usdc_mint,
        constraint = user_usdc.owner == entry.user @ ShowdownError::WrongTokenOwner
    )]
    pub user_usdc: Account<'info, TokenAccount>,
    #[account(
        mut,
        associated_token::mint = usdc_mint,
        associated_token::authority = showdown,
        associated_token::token_program = token_program
    )]
    pub vault: Account<'info, TokenAccount>,
    #[account(address = USDC_MINT)]
    pub usdc_mint: Account<'info, Mint>,
    pub token_program: Program<'info, Token>,
}

/// A winner gets the stake back plus a pro-rata share of the losing side,
/// rounded down. Summed over all winners this never exceeds the vault; the
/// rounding dust stays in the vault.
pub fn winner_payout(stake: u64, winning_total: u64, losing_total: u64) -> Result<u64> {
    let share = u128::from(stake) * u128::from(losing_total) / u128::from(winning_total);
    u64::try_from(u128::from(stake) + share).map_err(|_| ShowdownError::MathOverflow.into())
}

pub fn handle_payout(ctx: Context<Payout>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let showdown = &ctx.accounts.showdown;
    let entry = &ctx.accounts.entry;

    let amount = match showdown.effective_status(now) {
        Status::Open | Status::Live => return err!(ShowdownError::NotFinal),
        Status::Void => entry.amount,
        Status::SettledA => match entry.side {
            Side::A => winner_payout(entry.amount, showdown.total_a, showdown.total_b)?,
            Side::B => 0,
        },
        Status::SettledB => match entry.side {
            Side::B => winner_payout(entry.amount, showdown.total_b, showdown.total_a)?,
            Side::A => 0,
        },
    };

    if amount > 0 {
        let id = showdown.id.to_le_bytes();
        let seeds: &[&[u8]] = &[SHOWDOWN_SEED, &id, &[showdown.bump]];
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.key(),
                TransferChecked {
                    from: ctx.accounts.vault.to_account_info(),
                    mint: ctx.accounts.usdc_mint.to_account_info(),
                    to: ctx.accounts.user_usdc.to_account_info(),
                    authority: showdown.to_account_info(),
                },
                &[seeds],
            ),
            amount,
            ctx.accounts.usdc_mint.decimals,
        )?;
    }

    emit!(PaidOut {
        showdown: showdown.key(),
        user: entry.user,
        side: entry.side,
        amount,
    });
    Ok(())
}
