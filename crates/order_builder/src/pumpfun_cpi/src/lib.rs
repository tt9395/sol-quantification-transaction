#![allow(warnings)]

//anchor_gen::generate_cpi_crate!("idl.classic.json");

use bytemuck::{Pod, Zeroable};

use anchor_lang::prelude::*;
pub mod typedefs {
    #![doc = r" User-defined types."]
    use anchor_lang::prelude::borsh::{BorshDeserialize, BorshSerialize};
    use serde::{Deserialize, Serialize};

    use super::*;
    #[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default)]
    pub struct Global {
        pub initialized: bool,
        pub authority: Pubkey,
        pub fee_recipient: Pubkey,
        pub initial_virtual_token_reserves: u64,
        pub initial_virtual_sol_reserves: u64,
        pub initial_real_token_reserves: u64,
        pub token_total_supply: u64,
        pub fee_basis_points: u64,
    }
    #[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default)]
    pub struct LastWithdraw {
        pub last_withdraw_timestamp: i64,
    }

    #[repr(C)]
    #[derive(
        BorshSerialize,
        BorshDeserialize,
        Serialize,
        Deserialize,
        //AnchorSerialize,
        //AnchorDeserialize,
        Clone,
        Copy,
        Debug,
        Default,
        //Pod,
        //Zeroable,
    )]
    pub struct BondingCurve {
        pub virtual_token_reserves: u64,
        pub virtual_sol_reserves: u64,
        pub real_token_reserves: u64,
        pub real_sol_reserves: u64,
        pub token_total_supply: u64,
        pub complete: bool,
        pub creator: Pubkey,
    }
    #[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, Default)]
    pub struct CreateEvent {
        pub name: String,
        pub symbol: String,
        pub uri: String,
        pub mint: Pubkey,
        pub bonding_curve: Pubkey,
        pub user: Pubkey,
    }
    #[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default)]
    pub struct TradeEvent {
        pub mint: Pubkey,
        pub sol_amount: u64,
        pub token_amount: u64,
        pub is_buy: bool,
        pub user: Pubkey,
        pub timestamp: i64,
        pub virtual_sol_reserves: u64,
        pub virtual_token_reserves: u64,
        pub real_sol_reserves: u64,
        pub real_token_reserves: u64,
    }
    #[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default)]
    pub struct CompleteEvent {
        pub user: Pubkey,
        pub mint: Pubkey,
        pub bonding_curve: Pubkey,
        pub timestamp: i64,
    }
    #[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Default)]
    pub struct SetParamsEvent {
        pub fee_recipient: Pubkey,
        pub initial_virtual_token_reserves: u64,
        pub initial_virtual_sol_reserves: u64,
        pub initial_real_token_reserves: u64,
        pub token_total_supply: u64,
        pub fee_basis_points: u64,
    }
}
pub mod state {
    #![doc = r" Structs of accounts which hold state."]
    use super::*;
    #[account]
    #[doc = " Account: BondingCurve"]
    #[derive(Copy, Default)]
    pub struct BondingCurve {
        pub virtual_token_reserves: u64,
        pub virtual_sol_reserves: u64,
        pub real_token_reserves: u64,
        pub real_sol_reserves: u64,
        pub token_total_supply: u64,
        pub complete: bool,
    }
    #[account]
    #[doc = " Account: Global"]
    #[derive(Copy, Default)]
    pub struct Global {
        pub initialized: bool,
        pub authority: Pubkey,
        pub fee_recipient: Pubkey,
        pub initial_virtual_token_reserves: u64,
        pub initial_virtual_sol_reserves: u64,
        pub initial_real_token_reserves: u64,
        pub token_total_supply: u64,
        pub fee_basis_points: u64,
    }
}
pub mod ix_accounts {
    #![doc = r" Accounts used in instructions."]
    use super::*;
    #[derive(Accounts)]
    pub struct Initialize<'info> {
        #[account(mut)]
        pub global: AccountInfo<'info>,
        #[account(mut)]
        pub user: Signer<'info>,
        pub system_program: AccountInfo<'info>,
    }
    #[derive(Accounts)]
    pub struct SetParams<'info> {
        #[account(mut)]
        pub global: AccountInfo<'info>,
        #[account(mut)]
        pub user: Signer<'info>,
        pub system_program: AccountInfo<'info>,
        pub event_authority: AccountInfo<'info>,
        pub program: AccountInfo<'info>,
    }
    #[derive(Accounts)]
    pub struct Create<'info> {
        #[account(mut)]
        pub mint: Signer<'info>,
        pub mint_authority: AccountInfo<'info>,
        #[account(mut)]
        pub bonding_curve: AccountInfo<'info>,
        #[account(mut)]
        pub associated_bonding_curve: AccountInfo<'info>,
        pub global: AccountInfo<'info>,
        pub mpl_token_metadata: AccountInfo<'info>,
        #[account(mut)]
        pub metadata: AccountInfo<'info>,
        #[account(mut)]
        pub user: Signer<'info>,
        pub system_program: AccountInfo<'info>,
        pub token_program: AccountInfo<'info>,
        pub associated_token_program: AccountInfo<'info>,
        pub rent: AccountInfo<'info>,
        pub event_authority: AccountInfo<'info>,
        pub program: AccountInfo<'info>,
    }
    #[derive(Accounts)]
    pub struct Buy<'info> {
        pub global: AccountInfo<'info>,
        #[account(mut)]
        pub fee_recipient: AccountInfo<'info>,
        pub mint: AccountInfo<'info>,
        #[account(mut)]
        pub bonding_curve: AccountInfo<'info>,
        #[account(mut)]
        pub associated_bonding_curve: AccountInfo<'info>,
        #[account(mut)]
        pub associated_user: AccountInfo<'info>,
        #[account(mut)]
        pub user: Signer<'info>,
        pub system_program: AccountInfo<'info>,
        pub token_program: AccountInfo<'info>,
        pub rent: AccountInfo<'info>,
        pub event_authority: AccountInfo<'info>,
        pub program: AccountInfo<'info>,
    }
    #[derive(Accounts)]
    pub struct Sell<'info> {
        pub global: AccountInfo<'info>,
        #[account(mut)]
        pub fee_recipient: AccountInfo<'info>,
        pub mint: AccountInfo<'info>,
        #[account(mut)]
        pub bonding_curve: AccountInfo<'info>,
        #[account(mut)]
        pub associated_bonding_curve: AccountInfo<'info>,
        #[account(mut)]
        pub associated_user: AccountInfo<'info>,
        #[account(mut)]
        pub user: Signer<'info>,
        pub system_program: AccountInfo<'info>,
        pub associated_token_program: AccountInfo<'info>,
        pub token_program: AccountInfo<'info>,
        pub event_authority: AccountInfo<'info>,
        pub program: AccountInfo<'info>,
    }
    #[derive(Accounts)]
    pub struct Withdraw<'info> {
        pub global: AccountInfo<'info>,
        #[account(mut)]
        pub last_withdraw: AccountInfo<'info>,
        pub mint: AccountInfo<'info>,
        #[account(mut)]
        pub bonding_curve: AccountInfo<'info>,
        #[account(mut)]
        pub associated_bonding_curve: AccountInfo<'info>,
        #[account(mut)]
        pub associated_user: AccountInfo<'info>,
        #[account(mut)]
        pub user: Signer<'info>,
        pub system_program: AccountInfo<'info>,
        pub token_program: AccountInfo<'info>,
        pub rent: AccountInfo<'info>,
        pub event_authority: AccountInfo<'info>,
        pub program: AccountInfo<'info>,
    }
}
use ix_accounts::*;
pub use state::*;
pub use typedefs::*;
#[program]
pub mod pump {
    #![doc = " Anchor CPI crate generated from pump v0.1.0 using [anchor-gen](https://crates.io/crates/anchor-gen) v0.3.1."]
    use super::*;
    pub fn initialize(_ctx: Context<Initialize>) -> Result<()> {
        unimplemented!("This program is a wrapper for CPI.")
    }
    pub fn set_params(
        _ctx: Context<SetParams>,
        _fee_recipient: Pubkey,
        _initial_virtual_token_reserves: u64,
        _initial_virtual_sol_reserves: u64,
        _initial_real_token_reserves: u64,
        _token_total_supply: u64,
        _fee_basis_points: u64,
    ) -> Result<()> {
        unimplemented!("This program is a wrapper for CPI.")
    }
    pub fn create(
        _ctx: Context<Create>,
        _name: String,
        _symbol: String,
        _uri: String,
    ) -> Result<()> {
        unimplemented!("This program is a wrapper for CPI.")
    }
    pub fn buy(_ctx: Context<Buy>, _amount: u64, _max_sol_cost: u64) -> Result<()> {
        unimplemented!("This program is a wrapper for CPI.")
    }
    pub fn sell(_ctx: Context<Sell>, _amount: u64, _min_sol_output: u64) -> Result<()> {
        unimplemented!("This program is a wrapper for CPI.")
    }
    pub fn withdraw(_ctx: Context<Withdraw>) -> Result<()> {
        unimplemented!("This program is a wrapper for CPI.")
    }
}

declare_id!("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");
