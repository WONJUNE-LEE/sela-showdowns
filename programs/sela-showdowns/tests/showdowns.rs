mod common;

use anchor_lang::{error::ErrorCode as AnchorError, Discriminator};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use common::*;
use sela_showdowns::{
    error::ShowdownError, events::ShowdownCreated, pump::PUMPSWAP_PROGRAM_ID, Side, Status,
    VoidReason, LOCK_GRACE, SETTLE_GRACE, USDC_MINT,
};
use solana_keypair::Keypair;
use solana_signer::Signer;

const ID: u64 = 7;

/// Creates showdown `ID` between pools 0 (A) and 2 (B).
fn env() -> Env {
    let mut env = Env::new();
    env.create(ID, 0, 2).unwrap();
    env
}

fn assert_refunds(env: &mut Env, users: &[(&User, u64)]) {
    for (user, stake) in users {
        let before = env.usdc(&user.usdc);
        env.payout(ID, user).unwrap();
        assert_eq!(env.usdc(&user.usdc), before + stake);
    }
    assert_eq!(env.usdc(&vault(&showdown_pda(ID))), 0);
}

#[test]
fn a_wins_with_three_entrants() {
    let mut env = env();
    let sponsor = Keypair::new();
    env.svm.airdrop(&sponsor.pubkey(), 1_000_000_000).unwrap();
    let (u1, u2, u3) = (
        env.new_user(10_000_000),
        env.new_user(10_000_000),
        env.new_user(10_000_000),
    );
    // u1's entry rent is paid by a sponsor.
    let ix = env.enter_ix(ID, &u1, &sponsor.pubkey(), Side::A, 3_333_333);
    env.send(ix, &[&sponsor, &u1.kp]).unwrap();
    env.enter(ID, &u2, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u3, Side::B, 7_000_000).unwrap();

    env.warp(LOCK);
    env.lock(ID, USD, 2 * USD).unwrap();
    assert_eq!(env.showdown(ID).status, Status::Live);
    env.warp(END);
    env.scale_quote(0, 110, 100); // A +10% on the pool
    env.settle(ID, USD * 11 / 10, 2 * USD).unwrap(); // A +10% on CoinGecko
    assert_eq!(env.showdown(ID).status, Status::SettledA);

    let vault = vault(&showdown_pda(ID));
    let sponsor_lamports = env.svm.get_balance(&sponsor.pubkey()).unwrap();
    let ix = env.payout_ix(ID, &u1.kp.pubkey(), &u1.usdc, &sponsor.pubkey());
    let cranker = env.cranker.insecure_clone();
    env.send(ix, &[&cranker]).unwrap();
    assert!(
        env.svm.get_balance(&sponsor.pubkey()).unwrap() > sponsor_lamports,
        "rent goes back to the sponsor"
    );
    assert_eq!(env.usdc(&u1.usdc), 10_000_000 - 3_333_333 + 7_708_332);
    assert_eq!(env.usdc(&vault), 12_333_333 - 7_708_332);

    env.payout(ID, &u2).unwrap();
    assert_eq!(env.usdc(&u2.usdc), 10_000_000 - 2_000_000 + 4_625_000);
    env.payout(ID, &u3).unwrap(); // loser: entry closed, nothing paid
    assert_eq!(env.usdc(&u3.usdc), 3_000_000);
    assert!(env
        .svm
        .get_account(&entry_pda(&showdown_pda(ID), &u3.kp.pubkey()))
        .is_none_or(|a| a.lamports == 0));
    assert_eq!(env.usdc(&vault), 1, "rounding dust stays in the vault");
}

#[test]
fn b_wins() {
    let mut env = env();
    let (u1, u2, u3) = (
        env.new_user(10_000_000),
        env.new_user(10_000_000),
        env.new_user(10_000_000),
    );
    env.enter(ID, &u1, Side::A, 3_000_000).unwrap();
    env.enter(ID, &u1, Side::A, 3_000_000).unwrap(); // top-up on the same side
    env.enter(ID, &u2, Side::B, 1_500_000).unwrap();
    env.enter(ID, &u3, Side::B, 2_500_000).unwrap();
    env.warp(LOCK);
    env.lock(ID, USD, USD).unwrap();
    env.warp(END);
    env.scale_quote(2, 105, 100);
    env.settle(ID, USD, USD * 105 / 100).unwrap();
    assert_eq!(env.showdown(ID).status, Status::SettledB);
    env.payout(ID, &u1).unwrap();
    env.payout(ID, &u2).unwrap();
    env.payout(ID, &u3).unwrap();
    assert_eq!(env.usdc(&u1.usdc), 4_000_000);
    assert_eq!(env.usdc(&u2.usdc), 8_500_000 + 3_750_000);
    assert_eq!(env.usdc(&u3.usdc), 7_500_000 + 6_250_000);
    assert_eq!(env.usdc(&vault(&showdown_pda(ID))), 0);
}

#[test]
fn one_sided_refunds() {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 4_000_000).unwrap();
    env.enter(ID, &u2, Side::A, 5_000_000).unwrap();
    env.warp(LOCK);
    env.lock(ID, USD, USD).unwrap();
    let s = env.showdown(ID);
    assert_eq!(
        (s.status, s.void_reason),
        (Status::Void, Some(VoidReason::OneSided))
    );
    assert_refunds(&mut env, &[(&u1, 4_000_000), (&u2, 5_000_000)]);
}

/// Enters one user per side, locks, warps to the end and settles with A's
/// CoinGecko price moved by `cg_a` percent and pool A's quote by `pool_a` percent.
fn settle_case(cg_a: u64, cg_b: u64, pool_a: u64) -> (Env, User, User) {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::B, 3_000_000).unwrap();
    env.warp(LOCK);
    env.lock(ID, USD, 3 * USD).unwrap();
    env.warp(END);
    env.scale_quote(0, pool_a, 100);
    env.settle(ID, USD * cg_a / 100, 3 * USD * cg_b / 100)
        .unwrap();
    (env, u1, u2)
}

#[test]
fn coingecko_and_pools_disagree_refunds() {
    // CoinGecko: A +10%, B flat. Pools: A -10%, B flat.
    let (mut env, u1, u2) = settle_case(110, 100, 90);
    let s = env.showdown(ID);
    assert_eq!(
        (s.status, s.void_reason),
        (Status::Void, Some(VoidReason::Disagree))
    );
    assert_refunds(&mut env, &[(&u1, 2_000_000), (&u2, 3_000_000)]);
}

#[test]
fn coingecko_tie_refunds() {
    let (mut env, u1, u2) = settle_case(110, 110, 110);
    let s = env.showdown(ID);
    assert_eq!(
        (s.status, s.void_reason),
        (Status::Void, Some(VoidReason::Tie))
    );
    assert_refunds(&mut env, &[(&u1, 2_000_000), (&u2, 3_000_000)]);
}

#[test]
fn never_locked_refunds_after_lock_grace() {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::B, 3_000_000).unwrap();
    env.warp(LOCK + LOCK_GRACE);
    assert_err(env.payout(ID, &u1), ShowdownError::NotFinal);
    env.warp(LOCK + LOCK_GRACE + 1);
    assert_err(env.lock(ID, USD, USD), ShowdownError::OutsideLockWindow);
    assert_refunds(&mut env, &[(&u1, 2_000_000), (&u2, 3_000_000)]);
}

#[test]
fn never_settled_refunds_after_settle_grace() {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::B, 3_000_000).unwrap();
    env.warp(LOCK);
    env.lock(ID, USD, USD).unwrap();
    env.warp(END + SETTLE_GRACE);
    assert_err(env.payout(ID, &u1), ShowdownError::NotFinal);
    env.warp(END + SETTLE_GRACE + 1);
    assert_err(env.settle(ID, USD, USD), ShowdownError::OutsideSettleWindow);
    assert_refunds(&mut env, &[(&u1, 2_000_000), (&u2, 3_000_000)]);
}

#[test]
fn caps_and_late_entry_refused() {
    let mut env = env();
    let u = env.new_user(100_000_000);
    assert_err(
        env.enter(ID, &u, Side::A, 999_999),
        ShowdownError::StakeTooSmall,
    );
    env.enter(ID, &u, Side::A, 6_000_000).unwrap();
    assert_err(
        env.enter(ID, &u, Side::A, 4_000_001),
        ShowdownError::UserCapExceeded,
    );
    env.enter(ID, &u, Side::A, 4_000_000).unwrap();
    for _ in 0..49 {
        let other = env.new_user(10_000_000);
        env.enter(ID, &other, Side::B, 10_000_000).unwrap();
    }
    let late = env.new_user(10_000_000);
    assert_err(
        env.enter(ID, &late, Side::B, 1_000_000),
        ShowdownError::TotalCapExceeded,
    );
    assert_eq!(env.usdc(&vault(&showdown_pda(ID))), 500_000_000);

    let mut env = self::env();
    let u = env.new_user(10_000_000);
    env.warp(LOCK);
    assert_err(
        env.enter(ID, &u, Side::A, 1_000_000),
        ShowdownError::EntriesClosed,
    );
}

#[test]
fn side_switch_refused() {
    let mut env = env();
    let u = env.new_user(10_000_000);
    env.enter(ID, &u, Side::A, 1_000_000).unwrap();
    assert_err(
        env.enter(ID, &u, Side::B, 1_000_000),
        ShowdownError::SideMismatch,
    );
}

#[test]
fn second_payout_of_an_entry_fails() {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::A, 2_000_000).unwrap();
    env.warp(LOCK);
    env.lock(ID, USD, USD).unwrap(); // one-sided: refunds
    env.payout(ID, &u1).unwrap();
    assert_err(env.payout(ID, &u1), AnchorError::AccountNotInitialized);
    assert_eq!(env.usdc(&u1.usdc), 10_000_000);
    assert_eq!(env.usdc(&vault(&showdown_pda(ID))), 2_000_000);
}

#[test]
fn non_keeper_lock_and_settle_refused() {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::B, 2_000_000).unwrap();
    let mallory = Keypair::new();
    env.svm.airdrop(&mallory.pubkey(), 1_000_000_000).unwrap();
    env.warp(LOCK);
    let ix = env.post_ix(false, ID, &mallory.pubkey(), USD, USD);
    assert_err(env.send(ix, &[&mallory]), ShowdownError::NotKeeper);
    env.lock(ID, USD, USD).unwrap();
    env.warp(END);
    let ix = env.post_ix(true, ID, &mallory.pubkey(), USD, USD);
    assert_err(env.send(ix, &[&mallory]), ShowdownError::NotKeeper);
}

#[test]
fn payout_to_a_token_account_not_owned_by_the_user_refused() {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::A, 2_000_000).unwrap();
    env.warp(LOCK);
    env.lock(ID, USD, USD).unwrap();
    let thief = env.new_user(0);
    let ix = env.payout_ix(ID, &u1.kp.pubkey(), &thief.usdc, &u1.kp.pubkey());
    let cranker = env.cranker.insecure_clone();
    assert_err(env.send(ix, &[&cranker]), ShowdownError::WrongTokenOwner);
    assert_eq!(env.usdc(&thief.usdc), 0);
}

#[test]
fn create_refuses_bad_pools() {
    let mut env = Env::new();
    let (pool_a, pool_b) = (&env.pools[0], &env.pools[1]);
    let (token_a, token_b, pool_a_key, pool_b_key) =
        (pool_a.base_mint, pool_b.base_mint, pool_a.pool, pool_b.pool);
    let pool_data = env.svm.get_account(&pool_a_key).unwrap().data;
    let keeper = env.keeper.insecure_clone();

    // Same bytes, but not owned by PumpSwap.
    let fake = Keypair::new().pubkey();
    env.set(fake, anchor_lang::system_program::ID, pool_data.clone());
    let ix = env.create_ix(1, token_a, fake, token_b, pool_b_key);
    assert_err(env.send(ix, &[&keeper]), ShowdownError::NotPumpSwapPool);

    // A PumpSwap pool quoted in USDC instead of WSOL.
    let usdc_quoted = Keypair::new().pubkey();
    let mut data = pool_data;
    data[75..107].copy_from_slice(USDC_MINT.as_ref());
    env.set(usdc_quoted, PUMPSWAP_PROGRAM_ID, data);
    let ix = env.create_ix(2, token_a, usdc_quoted, token_b, pool_b_key);
    assert_err(env.send(ix, &[&keeper]), ShowdownError::QuoteNotWsol);

    // token_a is not pool A's base mint.
    let ix = env.create_ix(3, token_b, pool_a_key, token_a, pool_b_key);
    assert_err(env.send(ix, &[&keeper]), ShowdownError::BaseMintMismatch);

    let ix = env.create_ix(4, token_a, pool_a_key, token_b, pool_b_key);
    env.send(ix, &[&keeper]).unwrap();
}

#[test]
fn lock_and_settle_refuse_other_vaults() {
    let mut env = env();
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::B, 2_000_000).unwrap();
    let other_vault = env.pools[1].quote_vault;
    let keeper = env.keeper.insecure_clone();

    env.warp(LOCK);
    let mut ix = env.post_ix(false, ID, &keeper.pubkey(), USD, USD);
    ix.accounts[4].pubkey = other_vault; // quote_vault_a
    assert_err(env.send(ix, &[&keeper]), ShowdownError::WrongPoolAccount);
    env.lock(ID, USD, USD).unwrap();

    env.warp(END);
    let mut ix = env.post_ix(true, ID, &keeper.pubkey(), USD, USD);
    ix.accounts[7].pubkey = other_vault; // quote_vault_b
    assert_err(env.send(ix, &[&keeper]), ShowdownError::WrongPoolAccount);
    env.settle(ID, USD, USD).unwrap();
}

/// Anyone can create the next showdown's vault ATA ahead of the keeper (the
/// showdown address is predictable); creation must still work.
#[test]
fn vault_preexisting() {
    let mut env = Env::new();
    let s = showdown_pda(ID);
    env.set(vault(&s), anchor_spl::token::ID, token_account_data(&USDC_MINT, &s, 500));
    env.create(ID, 0, 2).unwrap();

    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    env.enter(ID, &u2, Side::B, 3_000_000).unwrap();
    env.warp(LOCK);
    env.lock(ID, USD, USD).unwrap();
    env.warp(END);
    env.scale_quote(0, 110, 100);
    env.settle(ID, USD * 11 / 10, USD).unwrap();
    assert_eq!(env.showdown(ID).status, Status::SettledA);
    env.payout(ID, &u1).unwrap();
    env.payout(ID, &u2).unwrap();
    assert_eq!(env.usdc(&u1.usdc), 8_000_000 + 5_000_000);
    assert_eq!(env.usdc(&u2.usdc), 7_000_000);
    assert_eq!(env.usdc(&vault(&s)), 500, "the pre-existing USDC stays as dust");
}

/// Showdown `id`'s raw bytes and lamports.
fn showdown_raw(env: &Env, id: u64) -> (Vec<u8>, u64) {
    let account = env.svm.get_account(&showdown_pda(id)).unwrap();
    (account.data, account.lamports)
}

/// How many `ShowdownCreated` events a transaction emitted.
fn created_events(logs: &[String]) -> usize {
    logs.iter()
        .filter_map(|line| line.strip_prefix("Program data: "))
        .filter(|data| {
            BASE64
                .decode(data)
                .unwrap()
                .starts_with(ShowdownCreated::DISCRIMINATOR)
        })
        .count()
}

/// Two first entries race, each as [create, enter]: both land. A create of an
/// existing showdown with the same values changes nothing and emits nothing.
#[test]
fn create_twice_same_params_is_noop() {
    let mut env = Env::new();
    let keeper = env.keeper.insecure_clone();
    let (a, b) = (&env.pools[0], &env.pools[2]);
    let create = env.create_ix(ID, a.base_mint, a.pool, b.base_mint, b.pool);
    let (u1, u2) = (env.new_user(10_000_000), env.new_user(10_000_000));

    let enter1 = env.enter_ix(ID, &u1, &u1.kp.pubkey(), Side::A, 2_000_000);
    let first = env
        .send_all(&[create.clone(), enter1], &[&keeper, &u1.kp])
        .unwrap();
    assert_eq!(created_events(&first.logs), 1);

    let before = showdown_raw(&env, ID);
    let again = env.send(create.clone(), &[&keeper]).unwrap();
    assert_eq!(created_events(&again.logs), 0);
    assert_eq!(showdown_raw(&env, ID), before, "the stake on A is kept");

    let enter2 = env.enter_ix(ID, &u2, &u2.kp.pubkey(), Side::B, 3_000_000);
    let second = env.send_all(&[create, enter2], &[&keeper, &u2.kp]).unwrap();
    assert_eq!(created_events(&second.logs), 0);
    let s = env.showdown(ID);
    assert_eq!(
        (s.total_a, s.total_b, s.lock_ts, s.end_ts, s.status),
        (2_000_000, 3_000_000, LOCK, END, Status::Open)
    );
    assert_eq!(env.usdc(&vault(&showdown_pda(ID))), 5_000_000);
}

/// A create of an existing showdown with any other token, pool, pool vault or
/// time fails and leaves the showdown as it was.
#[test]
fn create_twice_other_params_fails() {
    let mut env = env();
    let u1 = env.new_user(10_000_000);
    env.enter(ID, &u1, Side::A, 2_000_000).unwrap();
    let keeper = env.keeper.insecure_clone();
    let before = showdown_raw(&env, ID);
    let (t0, p0) = (env.pools[0].base_mint, env.pools[0].pool);
    let (t1, p1) = (env.pools[1].base_mint, env.pools[1].pool);
    let (t2, p2) = (env.pools[2].base_mint, env.pools[2].pool);

    // Pool 0's bytes at another address: same token and vaults, another pool.
    let pool0 = env.svm.get_account(&p0).unwrap().data;
    let pool0_copy = Keypair::new().pubkey();
    env.set(pool0_copy, PUMPSWAP_PROGRAM_ID, pool0.clone());

    let cases = [
        (
            "another token B",
            env.create_ix_at(ID, t0, p0, t1, p1, LOCK, END),
        ),
        (
            "sides swapped",
            env.create_ix_at(ID, t2, p2, t0, p0, LOCK, END),
        ),
        (
            "another pool A",
            env.create_ix_at(ID, t0, pool0_copy, t2, p2, LOCK, END),
        ),
        (
            "another lock_ts",
            env.create_ix_at(ID, t0, p0, t2, p2, LOCK + 1, END),
        ),
        (
            "another end_ts",
            env.create_ix_at(ID, t0, p0, t2, p2, LOCK, END + 1),
        ),
    ];
    for (case, ix) in cases {
        assert_err(env.send(ix, &[&keeper]), ShowdownError::OfferMismatch);
        assert_eq!(showdown_raw(&env, ID), before, "{case}");
    }

    // Pool 0 now names another base vault, then another quote vault.
    for (case, at) in [("base vault", 139), ("quote vault", 171)] {
        let mut moved = pool0.clone();
        moved[at..at + 32].copy_from_slice(Keypair::new().pubkey().as_ref());
        env.set(p0, PUMPSWAP_PROGRAM_ID, moved);
        assert_err(env.create(ID, 0, 2), ShowdownError::OfferMismatch);
        assert_eq!(showdown_raw(&env, ID), before, "{case}");
    }

    env.set(p0, PUMPSWAP_PROGRAM_ID, pool0);
    env.create(ID, 0, 2).unwrap();
    assert_eq!(showdown_raw(&env, ID), before);
}

/// One expiry rule whether the showdown exists or not: no create from lock_ts on.
#[test]
fn create_after_lock_refused() {
    let mut env = env();
    let before = showdown_raw(&env, ID);
    env.warp(LOCK);
    assert_err(env.create(ID, 0, 2), ShowdownError::InvalidSchedule);
    assert_err(env.create(ID + 1, 0, 2), ShowdownError::InvalidSchedule);
    assert_eq!(showdown_raw(&env, ID), before);
    assert!(env
        .svm
        .get_account(&showdown_pda(ID + 1))
        .is_none_or(|account| account.lamports == 0));
}
