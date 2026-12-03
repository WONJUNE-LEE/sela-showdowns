use anchor_lang::prelude::*;
use anchor_spl::token::{transfer_checked, Mint, Token, TokenAccount, TransferChecked};

use crate::{
    constants::*,
    error::ShowdownError,
    events::Entered,
    state::{Entry, Showdown, Side, Status},
};

#[derive(Accounts)]
pub struct Enter<'info> {
    pub user: Signer<'info>,
    /// Pays the entry's rent (a sponsor, or the user).
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut)]
    pub showdown: Account<'info, Showdown>,
    #[account(
        init_if_needed,
        payer = payer,
        space = 8 + Entry::INIT_SPACE,
        seeds = [ENTRY_SEED, showdown.key().as_ref(), user.key().as_ref()],
        bump
    )]
    pub entry: Account<'info, Entry>,
    #[account(mut, token::mint = usdc_mint)]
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
    pub system_program: Program<'info, System>,
}

pub fn handle_enter(ctx: Context<Enter>, side: Side, amount: u64) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let showdown = &mut ctx.accounts.showdown;
    let entry = &mut ctx.accounts.entry;

    require!(showdown.status == Status::Open, ShowdownError::WrongStatus);
    require!(now < showdown.lock_ts, ShowdownError::EntriesClosed);
    require!(amount >= MIN_STAKE, ShowdownError::StakeTooSmall);
    let entry_amount = entry
        .amount
        .checked_add(amount)
        .ok_or(ShowdownError::MathOverflow)?;
    require!(
        entry_amount <= MAX_USER_STAKE,
        ShowdownError::UserCapExceeded
    );
    let total = showdown
        .total_a
        .checked_add(showdown.total_b)
        .and_then(|t| t.checked_add(amount))
        .ok_or(ShowdownError::MathOverflow)?;
    require!(total <= MAX_TOTAL_STAKE, ShowdownError::TotalCapExceeded);

    if entry.amount == 0 {
        // First entry: the account was just created.
        entry.user = ctx.accounts.user.key();
        entry.side = side;
        entry.rent_payer = ctx.accounts.payer.key();
        entry.bump = ctx.bumps.entry;
    } else {
        require!(entry.side == side, ShowdownError::SideMismatch);
    }
    entry.amount = entry_amount;
    match side {
        Side::A => showdown.total_a += amount,
        Side::B => showdown.total_b += amount,
    }

    transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.key(),
            TransferChecked {
                from: ctx.accounts.user_usdc.to_account_info(),
                mint: ctx.accounts.usdc_mint.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.usdc_mint.decimals,
    )?;

    emit!(Entered {
        showdown: showdown.key(),
        user: entry.user,
        side,
        amount,
        entry_amount,
    });
    Ok(())
}
