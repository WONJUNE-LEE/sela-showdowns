//! LiteSVM harness: loads the built program, the committed PumpSwap fixtures
//! and a fake USDC mint, and builds the program's instructions.
#![allow(dead_code, clippy::result_large_err)]

use std::str::FromStr;

use anchor_lang::{
    prelude::{Clock, Pubkey},
    solana_program::instruction::Instruction,
    AccountDeserialize, InstructionData, ToAccountMetas,
};
use anchor_spl::{associated_token, token};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use litesvm::{types::TransactionResult, LiteSVM};
use sela_showdowns::{accounts, instruction, Showdown, Side, ENTRY_SEED, SHOWDOWN_SEED, USDC_MINT};
use solana_account::Account;
use solana_keypair::Keypair;
use solana_message::{Message, VersionedMessage};
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

pub const T0: i64 = 1_800_000_000;
pub const LOCK: i64 = T0 + 1_000;
pub const END: i64 = LOCK + 10_000;
/// CoinGecko prices are USD x 1e12.
pub const USD: u64 = 1_000_000_000_000;

pub struct Pool {
    pub pool: Pubkey,
    pub base_mint: Pubkey,
    pub base_vault: Pubkey,
    pub quote_vault: Pubkey,
}

pub struct User {
    pub kp: Keypair,
    pub usdc: Pubkey,
}

pub struct Env {
    pub svm: LiteSVM,
    pub keeper: Keypair,
    /// Pays fees for permissionless transactions (payout).
    pub cranker: Keypair,
    pub pools: Vec<Pool>,
}

pub fn fixtures() -> serde_json::Value {
    serde_json::from_str(include_str!("../fixtures/pools.json")).unwrap()
}

fn key(text: &serde_json::Value) -> Pubkey {
    Pubkey::from_str(text.as_str().unwrap()).unwrap()
}

pub fn mint_data(decimals: u8) -> Vec<u8> {
    let mut data = vec![0u8; 82];
    data[44] = decimals;
    data[45] = 1; // initialized
    data
}

pub fn token_account_data(mint: &Pubkey, owner: &Pubkey, amount: u64) -> Vec<u8> {
    let mut data = vec![0u8; 165];
    data[..32].copy_from_slice(mint.as_ref());
    data[32..64].copy_from_slice(owner.as_ref());
    data[64..72].copy_from_slice(&amount.to_le_bytes());
    data[108] = 1; // initialized
    data
}

pub fn showdown_pda(id: u64) -> Pubkey {
    Pubkey::find_program_address(&[SHOWDOWN_SEED, &id.to_le_bytes()], &sela_showdowns::ID).0
}

pub fn entry_pda(showdown: &Pubkey, user: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(
        &[ENTRY_SEED, showdown.as_ref(), user.as_ref()],
        &sela_showdowns::ID,
    )
    .0
}

pub fn vault(showdown: &Pubkey) -> Pubkey {
    associated_token::get_associated_token_address(showdown, &USDC_MINT)
}

/// Asserts that a transaction failed with the given Anchor error.
pub fn assert_err(res: TransactionResult, code: impl Into<u32>) {
    let code = code.into();
    let err = res.expect_err("transaction should fail");
    let text = format!("{:?}", err.err);
    assert!(
        text.contains(&format!("Custom({code})")),
        "expected error {code}, got {text}\n{:#?}",
        err.meta.logs
    );
}

impl Env {
    pub fn new() -> Self {
        let mut svm = LiteSVM::new();
        let program = include_bytes!(concat!(
            env!("CARGO_TARGET_TMPDIR"),
            "/../deploy/sela_showdowns.so"
        ));
        svm.add_program(sela_showdowns::ID, program).unwrap();

        let keeper_bytes: Vec<u8> =
            serde_json::from_str(include_str!("../keys/test-only-keeper.json")).unwrap();
        let keeper = Keypair::try_from(&keeper_bytes[..]).unwrap();
        assert_eq!(keeper.pubkey(), sela_showdowns::KEEPER);
        let cranker = Keypair::new();
        svm.airdrop(&keeper.pubkey(), 100_000_000_000).unwrap();
        svm.airdrop(&cranker.pubkey(), 100_000_000_000).unwrap();

        let mut env = Env {
            svm,
            keeper,
            cranker,
            pools: vec![],
        };
        env.set(USDC_MINT, token::ID, mint_data(6));
        for fixture in fixtures()["pools"].as_array().unwrap() {
            for name in ["pool", "base_vault", "quote_vault"] {
                let acc = &fixture[name];
                let data = BASE64.decode(acc["data"].as_str().unwrap()).unwrap();
                env.set(key(&acc["address"]), key(&acc["owner"]), data);
            }
            let pool = key(&fixture["pool"]["address"]);
            let data = env.svm.get_account(&pool).unwrap().data;
            env.pools.push(Pool {
                pool,
                base_mint: Pubkey::try_from(&data[43..75]).unwrap(),
                base_vault: key(&fixture["base_vault"]["address"]),
                quote_vault: key(&fixture["quote_vault"]["address"]),
            });
        }
        env.warp(T0);
        env
    }

    pub fn set(&mut self, address: Pubkey, owner: Pubkey, data: Vec<u8>) {
        let lamports = self.svm.minimum_balance_for_rent_exemption(data.len());
        self.svm
            .set_account(
                address,
                Account {
                    lamports,
                    data,
                    owner,
                    executable: false,
                    rent_epoch: 0,
                },
            )
            .unwrap();
    }

    pub fn now(&self) -> i64 {
        self.svm.get_sysvar::<Clock>().unix_timestamp
    }

    pub fn warp(&mut self, ts: i64) {
        let mut clock = self.svm.get_sysvar::<Clock>();
        clock.unix_timestamp = ts;
        self.svm.set_sysvar(&clock);
    }

    pub fn send(&mut self, ix: Instruction, signers: &[&Keypair]) -> TransactionResult {
        self.send_all(&[ix], signers)
    }

    /// Sends several instructions in one transaction; `signers[0]` pays the fee.
    pub fn send_all(&mut self, ixs: &[Instruction], signers: &[&Keypair]) -> TransactionResult {
        let msg = Message::new_with_blockhash(
            ixs,
            Some(&signers[0].pubkey()),
            &self.svm.latest_blockhash(),
        );
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
        let res = self.svm.send_transaction(tx);
        self.svm.expire_blockhash();
        res
    }

    pub fn new_user(&mut self, usdc: u64) -> User {
        let kp = Keypair::new();
        self.svm.airdrop(&kp.pubkey(), 1_000_000_000).unwrap();
        let account = self.usdc_account(&kp.pubkey(), usdc);
        User { kp, usdc: account }
    }

    /// A new USDC token account owned by `owner`.
    pub fn usdc_account(&mut self, owner: &Pubkey, usdc: u64) -> Pubkey {
        let account = Keypair::new().pubkey();
        self.set(
            account,
            token::ID,
            token_account_data(&USDC_MINT, owner, usdc),
        );
        account
    }

    pub fn usdc(&self, account: &Pubkey) -> u64 {
        let data = self.svm.get_account(account).unwrap().data;
        u64::from_le_bytes(data[64..72].try_into().unwrap())
    }

    pub fn showdown(&self, id: u64) -> Showdown {
        let data = self.svm.get_account(&showdown_pda(id)).unwrap().data;
        Showdown::try_deserialize(&mut &data[..]).unwrap()
    }

    /// Multiplies a pool's quote vault amount by `num / den` (moves its price).
    pub fn scale_quote(&mut self, pool: usize, num: u64, den: u64) {
        let address = self.pools[pool].quote_vault;
        let mut acc = self.svm.get_account(&address).unwrap();
        let amount = u64::from_le_bytes(acc.data[64..72].try_into().unwrap());
        let scaled = (amount as u128 * num as u128 / den as u128) as u64;
        acc.data[64..72].copy_from_slice(&scaled.to_le_bytes());
        self.svm.set_account(address, acc).unwrap();
    }

    pub fn create_ix(
        &self,
        id: u64,
        token_a: Pubkey,
        pool_a: Pubkey,
        token_b: Pubkey,
        pool_b: Pubkey,
    ) -> Instruction {
        self.create_ix_at(id, token_a, pool_a, token_b, pool_b, LOCK, END)
    }

    /// `create_showdown` with a chosen schedule.
    #[allow(clippy::too_many_arguments)]
    pub fn create_ix_at(
        &self,
        id: u64,
        token_a: Pubkey,
        pool_a: Pubkey,
        token_b: Pubkey,
        pool_b: Pubkey,
        lock_ts: i64,
        end_ts: i64,
    ) -> Instruction {
        let showdown = showdown_pda(id);
        Instruction::new_with_bytes(
            sela_showdowns::ID,
            &instruction::CreateShowdown {
                id,
                lock_ts,
                end_ts,
            }
            .data(),
            accounts::CreateShowdown {
                keeper: self.keeper.pubkey(),
                showdown,
                token_a,
                token_b,
                pool_a,
                pool_b,
                usdc_mint: USDC_MINT,
                vault: vault(&showdown),
                token_program: token::ID,
                associated_token_program: associated_token::ID,
                system_program: anchor_lang::system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    /// Creates showdown `id` between fixture pools `a` and `b`.
    pub fn create(&mut self, id: u64, a: usize, b: usize) -> TransactionResult {
        let (pa, pb) = (&self.pools[a], &self.pools[b]);
        let ix = self.create_ix(id, pa.base_mint, pa.pool, pb.base_mint, pb.pool);
        let keeper = self.keeper.insecure_clone();
        self.send(ix, &[&keeper])
    }

    pub fn enter_ix(
        &self,
        id: u64,
        user: &User,
        payer: &Pubkey,
        side: Side,
        amount: u64,
    ) -> Instruction {
        let showdown = showdown_pda(id);
        Instruction::new_with_bytes(
            sela_showdowns::ID,
            &instruction::Enter { side, amount }.data(),
            accounts::Enter {
                user: user.kp.pubkey(),
                payer: *payer,
                showdown,
                entry: entry_pda(&showdown, &user.kp.pubkey()),
                user_usdc: user.usdc,
                vault: vault(&showdown),
                usdc_mint: USDC_MINT,
                token_program: token::ID,
                system_program: anchor_lang::system_program::ID,
            }
            .to_account_metas(None),
        )
    }

    /// The user enters and pays the entry rent.
    pub fn enter(&mut self, id: u64, user: &User, side: Side, amount: u64) -> TransactionResult {
        let ix = self.enter_ix(id, user, &user.kp.pubkey(), side, amount);
        self.send(ix, &[&user.kp])
    }

    /// `lock` (or `settle` if `settle`) with the stored pool accounts, signed by `keeper`.
    pub fn post_ix(
        &self,
        settle: bool,
        id: u64,
        keeper: &Pubkey,
        price_a: u64,
        price_b: u64,
    ) -> Instruction {
        let s = self.showdown(id);
        let ts = self.now();
        let data = if settle {
            instruction::Settle {
                price_a,
                price_b,
                price_ts: ts,
            }
            .data()
        } else {
            instruction::Lock {
                price_a,
                price_b,
                price_ts: ts,
            }
            .data()
        };
        Instruction::new_with_bytes(
            sela_showdowns::ID,
            &data,
            accounts::PostPrices {
                keeper: *keeper,
                showdown: showdown_pda(id),
                pool_a: s.pool_a,
                base_vault_a: s.base_vault_a,
                quote_vault_a: s.quote_vault_a,
                pool_b: s.pool_b,
                base_vault_b: s.base_vault_b,
                quote_vault_b: s.quote_vault_b,
            }
            .to_account_metas(None),
        )
    }

    pub fn lock(&mut self, id: u64, price_a: u64, price_b: u64) -> TransactionResult {
        let keeper = self.keeper.insecure_clone();
        let ix = self.post_ix(false, id, &keeper.pubkey(), price_a, price_b);
        self.send(ix, &[&keeper])
    }

    pub fn settle(&mut self, id: u64, price_a: u64, price_b: u64) -> TransactionResult {
        let keeper = self.keeper.insecure_clone();
        let ix = self.post_ix(true, id, &keeper.pubkey(), price_a, price_b);
        self.send(ix, &[&keeper])
    }

    pub fn payout_ix(
        &self,
        id: u64,
        user: &Pubkey,
        user_usdc: &Pubkey,
        rent_payer: &Pubkey,
    ) -> Instruction {
        let showdown = showdown_pda(id);
        Instruction::new_with_bytes(
            sela_showdowns::ID,
            &instruction::Payout {}.data(),
            accounts::Payout {
                showdown,
                entry: entry_pda(&showdown, user),
                rent_payer: *rent_payer,
                user_usdc: *user_usdc,
                vault: vault(&showdown),
                usdc_mint: USDC_MINT,
                token_program: token::ID,
            }
            .to_account_metas(None),
        )
    }

    /// Pays out a user who paid their own entry rent; sent by the cranker.
    pub fn payout(&mut self, id: u64, user: &User) -> TransactionResult {
        let ix = self.payout_ix(id, &user.kp.pubkey(), &user.usdc, &user.kp.pubkey());
        let cranker = self.cranker.insecure_clone();
        self.send(ix, &[&cranker])
    }

    pub fn close_ix(&self, id: u64, keeper: &Pubkey, keeper_usdc: &Pubkey) -> Instruction {
        let showdown = showdown_pda(id);
        Instruction::new_with_bytes(
            sela_showdowns::ID,
            &instruction::CloseShowdown {}.data(),
            accounts::CloseShowdown {
                keeper: *keeper,
                showdown,
                vault: vault(&showdown),
                keeper_usdc: *keeper_usdc,
                usdc_mint: USDC_MINT,
                token_program: token::ID,
            }
            .to_account_metas(None),
        )
    }

    /// `close_showdown` signed by the keeper.
    pub fn close(&mut self, id: u64, keeper_usdc: &Pubkey) -> TransactionResult {
        let keeper = self.keeper.insecure_clone();
        let ix = self.close_ix(id, &keeper.pubkey(), keeper_usdc);
        self.send(ix, &[&keeper])
    }
}
