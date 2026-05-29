use crate::raydium_common::common_types::{TEN_THOUSAND, TokenInfo};
use anyhow::{Result, format_err};
use solana_account_decoder::{
    UiAccountData,
    parse_token::{TokenAccountType, UiAccountState},
};
use solana_client::{rpc_client::RpcClient, rpc_request::TokenAccountsFilter};
use solana_sdk::{account::Account as CliAccount, pubkey::Pubkey, signer::keypair::Keypair};
use spl_token_2022::{
    extension::StateWithExtensions,
    state::{Account, Mint},
};
use std::convert::TryFrom;

pub fn amount_with_slippage(amount: u64, slippage_bps: u64, up_towards: bool) -> Result<u64> {
    let amount = amount as u128;
    let slippage_bps = slippage_bps as u128;
    let amount_with_slippage = if up_towards {
        amount
            .checked_mul(slippage_bps.checked_add(TEN_THOUSAND).unwrap())
            .unwrap()
            .checked_div(TEN_THOUSAND)
            .unwrap()
    } else {
        amount
            .checked_mul(TEN_THOUSAND.checked_sub(slippage_bps).unwrap())
            .unwrap()
            .checked_div(TEN_THOUSAND)
            .unwrap()
    };

    eprintln!(
        "\n^^^^^^^^\n    before={}       slippage={};   amount_with_slippage={}\n^^^^^^^^\n",
        amount, slippage_bps, amount_with_slippage
    );

    u64::try_from(amount_with_slippage)
        .map_err(|_| format_err!("failed to read keypair from {}", amount_with_slippage))
}

pub fn read_keypair_file(s: &str) -> Result<Keypair> {
    solana_sdk::signature::read_keypair_file(s)
        .map_err(|_| format_err!("failed to read keypair from {}", s))
}

pub fn unpack_token(token_data: &[u8]) -> Result<StateWithExtensions<Account>> {
    let token = StateWithExtensions::<Account>::unpack(&token_data)?;
    Ok(token)
}

pub fn unpack_mint(token_data: &[u8]) -> Result<StateWithExtensions<Mint>> {
    let mint = StateWithExtensions::<Mint>::unpack(&token_data)?;
    Ok(mint)
}

pub fn deserialize_account<T: Copy>(account: &CliAccount, is_anchor_account: bool) -> Result<T> {
    let mut account_data = account.data.as_slice();

    if is_anchor_account {
        account_data = &account_data[8..std::mem::size_of::<T>() + 8];
    }

    Ok(unsafe { *(&account_data[0] as *const u8 as *const T) })
}

pub fn get_nft_accounts_by_owner_with_specified_program(
    client: &RpcClient,
    owner: &Pubkey,
    token_program: Pubkey,
) -> Vec<TokenInfo> {
    let all_tokens = client
        .get_token_accounts_by_owner(owner, TokenAccountsFilter::ProgramId(spl_token::id()))
        .unwrap();
    let mut nft_accounts_info = Vec::new();
    for keyed_account in all_tokens {
        if let UiAccountData::Json(parsed_account) = keyed_account.account.data {
            if parsed_account.program == "spl-token" || parsed_account.program == "spl-token-2022" {
                if let Ok(TokenAccountType::Account(ui_token_account)) =
                    serde_json::from_value(parsed_account.parsed)
                {
                    let _frozen = ui_token_account.state == UiAccountState::Frozen;

                    let token = ui_token_account
                        .mint
                        .parse::<Pubkey>()
                        .unwrap_or_else(|err| panic!("Invalid mint: {}", err));
                    let token_account = keyed_account
                        .pubkey
                        .parse::<Pubkey>()
                        .unwrap_or_else(|err| panic!("Invalid token account: {}", err));
                    let token_amount = ui_token_account
                        .token_amount
                        .amount
                        .parse::<u64>()
                        .unwrap_or_else(|err| panic!("Invalid token amount: {}", err));

                    let _close_authority = ui_token_account.close_authority.map_or(*owner, |s| {
                        s.parse::<Pubkey>()
                            .unwrap_or_else(|err| panic!("Invalid close authority: {}", err))
                    });

                    if ui_token_account.token_amount.decimals == 0 && token_amount == 1 {
                        nft_accounts_info.push(TokenInfo {
                            key: token_account,
                            mint: token,
                            program: token_program,
                            amount: token_amount,
                            decimals: ui_token_account.token_amount.decimals,
                        });
                    }
                }
            }
        }
    }
    nft_accounts_info
}
