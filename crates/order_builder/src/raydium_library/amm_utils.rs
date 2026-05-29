
use anyhow::Result;
use arrayref::array_ref;

use crate::{
    ray_ammv4,
    raydium_library::{
        amm_math,
        amm_types::{AmmDepositInfoResult, AmmKeys, AmmSwapInfoResult, AmmWithdrawInfoResult},
    },
};

use crate::raydium_common::{common_utils, rpc};

use crate::ray_ammv4::state::Loadable;

use solana_client::rpc_client::RpcClient;
use solana_sdk::pubkey::Pubkey;

pub fn calculate_deposit_info(
    rpc_client: &RpcClient,
    amm_program: Pubkey,
    pool_id: Pubkey,
    amount_specified: u64,
    another_min_limit: bool,
    slippage_bps: u64,
    base_side: u64,
) -> Result<AmmDepositInfoResult> {
    // load amm keys
    let amm_keys = load_amm_keys(&rpc_client, &amm_program, &pool_id).unwrap();
    // reload accounts data to calculate amm pool vault amount
    // get multiple accounts at the same time to ensure data consistency
    let load_pubkeys = vec![
        pool_id,
        amm_keys.amm_target,
        amm_keys.amm_pc_vault,
        amm_keys.amm_coin_vault,
    ];
    let rsps = rpc::get_multiple_accounts(&rpc_client, &load_pubkeys).unwrap();
    let accounts = array_ref![rsps, 0, 4];
    let [
        amm_account,
        amm_target_account,
        amm_pc_vault_account,
        amm_coin_vault_account,
    ] = accounts;

    let amm_state =
        ray_ammv4::state::AmmInfo::load_from_bytes(&amm_account.as_ref().unwrap().data).unwrap();
    let mut amm_state = amm_state.clone();
    let amm_target_state =
        ray_ammv4::state::TargetOrders::load_from_bytes(&amm_target_account.as_ref().unwrap().data)
            .unwrap();
    let amm_pc_vault =
        common_utils::unpack_token(&amm_pc_vault_account.as_ref().unwrap().data).unwrap();
    let amm_coin_vault =
        common_utils::unpack_token(&amm_coin_vault_account.as_ref().unwrap().data).unwrap();

    // assert for amm not share any liquidity to openbook
    assert_eq!(
        ray_ammv4::state::AmmStatus::from_u64(amm_state.status).orderbook_permission(),
        false
    );
    // calculate pool vault amount without take pnl
    let (amm_pool_pc_vault_amount, amm_pool_coin_vault_amount) =
        ray_ammv4::math::Calculator::calc_total_without_take_pnl_no_orderbook(
            amm_pc_vault.base.amount,
            amm_coin_vault.base.amount,
            &amm_state,
        )
        .unwrap();
    // calculate pool vault amount after take pnl
    let (pool_pc_vault_amount, pool_coin_vault_amount) = amm_math::pool_vault_deduct_pnl(
        amm_pool_pc_vault_amount,
        amm_pool_coin_vault_amount,
        &mut amm_state,
        &amm_target_state,
    )
    .unwrap();

    let (max_coin_amount, max_pc_amount, another_min_amount) =
        amm_math::deposit_amount_with_slippage(
            pool_pc_vault_amount,
            pool_coin_vault_amount,
            amount_specified,
            another_min_limit,
            base_side,
            slippage_bps,
        )
        .unwrap();
    Ok(AmmDepositInfoResult {
        pool_id,
        amm_authority: amm_keys.amm_authority,
        amm_open_orders: amm_keys.amm_open_order,
        amm_target_orders: amm_keys.amm_target,
        amm_lp_mint: amm_keys.amm_lp_mint,
        amm_coin_mint: amm_keys.amm_coin_mint,
        amm_pc_mint: amm_keys.amm_pc_mint,
        amm_coin_vault: amm_keys.amm_coin_vault,
        amm_pc_vault: amm_keys.amm_pc_vault,
        market: amm_keys.amm_open_order, // padding readonly account
        market_event_queue: amm_keys.amm_open_order, // padding readonly account
        max_coin_amount,
        max_pc_amount,
        another_min_amount,
        base_side,
    })
}

pub fn calculate_withdraw_info(
    rpc_client: &RpcClient,
    amm_program: Pubkey,
    pool_id: Pubkey,
    input_lp_amount: u64,
    slippage_bps: Option<u64>,
) -> Result<AmmWithdrawInfoResult> {
    // load amm keys
    let amm_keys = load_amm_keys(&rpc_client, &amm_program, &pool_id).unwrap();
    // reload accounts data to calculate amm pool vault amount
    // get multiple accounts at the same time to ensure data consistency
    let load_pubkeys = vec![
        pool_id,
        amm_keys.amm_target,
        amm_keys.amm_pc_vault,
        amm_keys.amm_coin_vault,
    ];
    let rsps = rpc::get_multiple_accounts(&rpc_client, &load_pubkeys).unwrap();
    let accounts = array_ref![rsps, 0, 4];
    let [
        amm_account,
        amm_target_account,
        amm_pc_vault_account,
        amm_coin_vault_account,
    ] = accounts;

    let amm_state =
        ray_ammv4::state::AmmInfo::load_from_bytes(&amm_account.as_ref().unwrap().data).unwrap();
    let mut amm_state = amm_state.clone();
    let amm_target_state =
        ray_ammv4::state::TargetOrders::load_from_bytes(&amm_target_account.as_ref().unwrap().data)
            .unwrap();
    let amm_pc_vault =
        common_utils::unpack_token(&amm_pc_vault_account.as_ref().unwrap().data).unwrap();
    let amm_coin_vault =
        common_utils::unpack_token(&amm_coin_vault_account.as_ref().unwrap().data).unwrap();

    // assert for amm not share any liquidity to openbook
    assert_eq!(
        ray_ammv4::state::AmmStatus::from_u64(amm_state.status).orderbook_permission(),
        false
    );
    // calculate pool vault amount without take pnl
    let (amm_pool_pc_vault_amount, amm_pool_coin_vault_amount) =
        ray_ammv4::math::Calculator::calc_total_without_take_pnl_no_orderbook(
            amm_pc_vault.base.amount,
            amm_coin_vault.base.amount,
            &amm_state,
        )
        .unwrap();
    // calculate pool vault amount after take pnl
    let (pool_pc_vault_amount, pool_coin_vault_amount) = amm_math::pool_vault_deduct_pnl(
        amm_pool_pc_vault_amount,
        amm_pool_coin_vault_amount,
        &mut amm_state,
        &amm_target_state,
    )
    .unwrap();

    let (receive_min_coin_amount, receive_min_pc_amount) =
        amm_math::withdraw_amounts_with_slippage(
            pool_pc_vault_amount,
            pool_coin_vault_amount,
            amm_state.lp_amount,
            input_lp_amount,
            slippage_bps,
        )
        .unwrap();
    Ok(AmmWithdrawInfoResult {
        pool_id,
        amm_authority: amm_keys.amm_authority,
        amm_open_orders: amm_keys.amm_open_order,
        amm_target_orders: amm_keys.amm_target,
        amm_lp_mint: amm_keys.amm_lp_mint,
        amm_coin_vault: amm_keys.amm_coin_vault,
        amm_pc_vault: amm_keys.amm_pc_vault,
        amm_coin_mint: amm_keys.amm_coin_mint,
        amm_pc_mint: amm_keys.amm_pc_mint,
        market_program: amm_keys.market_program, // padding readonly account
        market: amm_keys.market,                 // padding readwrite account
        market_coin_vault: amm_keys.amm_open_order, //padding readwrite account
        market_pc_vault: amm_keys.amm_open_order, //padding readwrite account
        market_vault_signer: amm_keys.amm_authority, // padding readonly account
        market_event_queue: amm_keys.amm_open_order, // padding readwrite account
        market_bids: amm_keys.amm_open_order,    // padding readwrite account
        market_asks: amm_keys.amm_open_order,    // padding readwrite account
        receive_min_coin_amount,
        receive_min_pc_amount,
    })
}

pub fn calculate_swap_info(
    rpc_client: &RpcClient,
    amm_program: Pubkey,
    pool_id: Pubkey,
    user_input_token_mint: Pubkey,
    amount_specified: u64,
    slippage_bps: u64,
    base_in: bool,
) -> Result<AmmSwapInfoResult> {
    // load amm keys
    let amm_keys = load_amm_keys(&rpc_client, &amm_program, &pool_id).unwrap();
    // reload accounts data to calculate amm pool vault amount
    // get multiple accounts at the same time to ensure data consistency
    let load_pubkeys = vec![
        pool_id,
        amm_keys.amm_pc_vault,
        amm_keys.amm_coin_vault,
        //user_input_token,
    ];

    let rsps = rpc::get_multiple_accounts(&rpc_client, &load_pubkeys).unwrap();

    let accounts = array_ref![rsps, 0, 3];

    let [
        amm_account,
        amm_pc_vault_account,
        amm_coin_vault_account,
        //user_input_token_account,
    ] = accounts;

    let amm_state = {
        let _state =
            ray_ammv4::state::AmmInfo::load_from_bytes(&amm_account.as_ref().unwrap().data)
                .unwrap();
        _state.clone()
        //let amm_state = amm_state.clone();
    };

    let amm_pc_vault =
        common_utils::unpack_token(&amm_pc_vault_account.as_ref().unwrap().data).unwrap();

    let amm_coin_vault =
        common_utils::unpack_token(&amm_coin_vault_account.as_ref().unwrap().data).unwrap();

    //let user_input_token_info =
    //    common_utils::unpack_token(&user_input_token_account.as_ref().unwrap().data).unwrap();

    // assert for amm not share any liquidity to openbook
    assert_eq!(
        ray_ammv4::state::AmmStatus::from_u64(amm_state.status).orderbook_permission(),
        false
    );

    eprintln!("\n    +++++++++   amm_state: {:?}\n", amm_state);
    eprintln!("\n    +++++++++   amm_pc_vault: {:?}\n", amm_pc_vault);
    eprintln!("\n    +++++++++   amm_coin_vault: {:?}\n", amm_coin_vault);

    // calculate pool vault amount without take pnl
    let (amm_pool_pc_vault_amount, amm_pool_coin_vault_amount) =
        ray_ammv4::math::Calculator::calc_total_without_take_pnl_no_orderbook(
            amm_pc_vault.base.amount,
            amm_coin_vault.base.amount,
            &amm_state,
        )
        .unwrap();

    let (swap_direction, input_mint, output_mint) =
        //if user_input_token_info.base.mint == amm_keys.amm_coin_mint {
        if user_input_token_mint == amm_keys.amm_coin_mint {
            (
                ray_ammv4::math::SwapDirection::Coin2PC,
                amm_keys.amm_coin_mint,
                amm_keys.amm_pc_mint,
            )
        } else if user_input_token_mint == amm_keys.amm_pc_mint {
            (
                ray_ammv4::math::SwapDirection::PC2Coin,
                amm_keys.amm_pc_mint,
                amm_keys.amm_coin_mint,
            )
        } else {
            panic!("input tokens not match pool vaults");
        };

    let other_amount_threshold = amm_math::swap_with_slippage(
        amm_pool_pc_vault_amount,
        amm_pool_coin_vault_amount,
        amm_state.fees.swap_fee_numerator,
        amm_state.fees.swap_fee_denominator,
        swap_direction,
        amount_specified,
        base_in,
        slippage_bps,
    )?;

    let market_account = rpc_client.get_account(&amm_keys.market)?;

    struct DexMktInfo {
        pub bids: Pubkey,
        pub asks: Pubkey,
        pub event_queue: Pubkey,
        pub coin_vault: Pubkey,
        pub pc_vault: Pubkey,
        pub vault_signer: Pubkey,
    }

    let load_mkt_v1 = |mkt_acct: &solana_sdk::account::Account, program_id, allow_disabled| {
        eprintln!("load-mkt-v1: mkt_acct_data.len={}", mkt_acct.data.len());
        let (head, data, tail) = arrayref::array_refs![&mkt_acct.data, 5; ..; 7];

        //eprintln!("load-mkt-v1: head ({}): {:?}", head.len(), head);
        //eprintln!("load-mkt-v1: data ({}): {:?}", data.len(), data);
        //eprintln!("load-mkt-v1: tail ({}): {:?}", tail.len(), tail);
        eprintln!(
            "mk-state-len: {}",
            size_of::<serum_dex::state::MarketState>()
        );

        let state: serum_dex::state::MarketState = *bytemuck::from_bytes(&data);

        eprintln!("load-mkt-v1: state: {:?}", state);

        let mk2pk = |ref_u64_4: [u64; 4]| -> Pubkey {
            Pubkey::new_from_array(*bytemuck::cast_ref::<[u64; 4], [u8; 32]>(&ref_u64_4))
        };

        let own_address = mk2pk(state.own_address);
        let pc_mint = mk2pk(state.pc_mint);
        let coin_mint = mk2pk(state.coin_mint);
        let pc_vault = mk2pk(state.pc_vault);
        let coin_vault = mk2pk(state.coin_vault);
        let event_q = mk2pk(state.event_q);
        let bids = mk2pk(state.bids);
        let asks = mk2pk(state.asks);
        let vault_signer_nonce = state.vault_signer_nonce;

        let vault_signer_seeds = [
            own_address.as_ref(),
            bytemuck::bytes_of(&vault_signer_nonce),
        ];

        let vault_signer = Pubkey::create_program_address(&vault_signer_seeds, program_id).unwrap();

        let pc_lsize = state.pc_lot_size;
        let coin_lsize = state.coin_lot_size;

        eprintln!("load-mkt-v1: pc-lot-size: {}", pc_lsize);
        eprintln!("load-mkt-v1: coin-lot-size: {}", coin_lsize);
        // eprintln!(
        //     "load-mkt-v1: own-address: https://solscan.io/address/{:?}",
        //     own_address
        // );

        // eprintln!("load-mkt-v1: bids: https://solscan.io/address/{:?}", bids);

        // eprintln!("load-mkt-v1: asks: https://solscan.io/address/{:?}", asks);

        // eprintln!(
        //     "load-mkt-v1: pc-mint: https://solscan.io/address/{:?}",
        //     pc_mint
        // );

        // eprintln!(
        //     "load-mkt-v1: coin-mint: https://solscan.io/address/{:?}",
        //     coin_mint
        // );

        // eprintln!(
        //     "load-mkt-v1: pc-vault: https://solscan.io/address/{:?}",
        //     pc_vault
        // );

        // eprintln!(
        //     "load-mkt-v1: coin-vault: https://solscan.io/address/{:?}",
        //     coin_vault
        // );

        // eprintln!(
        //     "load-mkt-v1: req-q: https://solscan.io/address/{:?}",
        //     event_q
        // );

        // eprintln!(
        //     "load-mkt-v1: vault-signer: https://solscan.io/address/{:?}",
        //     vault_signer
        // );

        DexMktInfo {
            bids,
            asks,
            event_queue: event_q,
            coin_vault,
            pc_vault,
            vault_signer,
        }
    };

    let load_mkt_v2 = |_mkt_acct, _program_id, _allow_disabled| unimplemented!();

    let load_mkt = |mkt_acct, program_id, allow_disabled| {
        let flags = serum_dex::state::Market::account_flags(&market_account.data).unwrap();
        eprintln!("flags: {:?}", flags);
        if flags.intersects(serum_dex::state::AccountFlag::Permissioned) {
            load_mkt_v2(mkt_acct, program_id, allow_disabled)
        } else {
            load_mkt_v1(mkt_acct, program_id, allow_disabled)
        }
    };

    let serum_mkt = load_mkt(&market_account, &amm_keys.market_program, true);

    Ok(AmmSwapInfoResult {
        pool_id,
        amm_authority: amm_keys.amm_authority,
        amm_open_orders: amm_keys.amm_open_order,
        amm_target_orders: amm_keys.amm_target,
        amm_coin_vault: amm_keys.amm_coin_vault,
        amm_pc_vault: amm_keys.amm_pc_vault,
        input_mint,
        output_mint,
        market_program: amm_keys.market_program, // padding readonly account
        market: amm_keys.market,                 // padding readwrite account
        market_coin_vault: serum_mkt.coin_vault, // padding readwrite account
        market_pc_vault: serum_mkt.pc_vault,     // padding readwrite account
        market_vault_signer: serum_mkt.vault_signer, // padding readonly account
        market_event_queue: serum_mkt.event_queue, // padding readwrite account
        market_bids: serum_mkt.bids,             // padding readwrite account
        market_asks: serum_mkt.asks,             // padding readwrite account
        amount_specified,
        other_amount_threshold,
    })
}

// only use for initialize_amm_pool, because the keys of some amm pools are not used in this way.
pub fn get_amm_pda_keys(
    amm_program: &Pubkey,
    market_program: &Pubkey,
    market: &Pubkey,
    coin_mint: &Pubkey,
    pc_mint: &Pubkey,
) -> Result<AmmKeys> {
    let amm_pool = ray_ammv4::processor::get_associated_address_and_bump_seed(
        &amm_program,
        &market,
        ray_ammv4::processor::AMM_ASSOCIATED_SEED,
        &amm_program,
    )
    .0;
    let (amm_authority, nonce) =
        Pubkey::find_program_address(&[ray_ammv4::processor::AUTHORITY_AMM], &amm_program);
    let amm_open_order = ray_ammv4::processor::get_associated_address_and_bump_seed(
        &amm_program,
        &market,
        ray_ammv4::processor::OPEN_ORDER_ASSOCIATED_SEED,
        &amm_program,
    )
    .0;
    let amm_lp_mint = ray_ammv4::processor::get_associated_address_and_bump_seed(
        &amm_program,
        &market,
        ray_ammv4::processor::LP_MINT_ASSOCIATED_SEED,
        &amm_program,
    )
    .0;
    let amm_coin_vault = ray_ammv4::processor::get_associated_address_and_bump_seed(
        &amm_program,
        &market,
        ray_ammv4::processor::COIN_VAULT_ASSOCIATED_SEED,
        &amm_program,
    )
    .0;
    let amm_pc_vault = ray_ammv4::processor::get_associated_address_and_bump_seed(
        &amm_program,
        &market,
        ray_ammv4::processor::PC_VAULT_ASSOCIATED_SEED,
        &amm_program,
    )
    .0;
    let amm_target = ray_ammv4::processor::get_associated_address_and_bump_seed(
        &amm_program,
        &market,
        ray_ammv4::processor::TARGET_ASSOCIATED_SEED,
        &amm_program,
    )
    .0;

    Ok(AmmKeys {
        amm_pool,
        amm_target,
        amm_coin_vault,
        amm_pc_vault,
        amm_lp_mint,
        amm_open_order,
        amm_coin_mint: *coin_mint,
        amm_pc_mint: *pc_mint,
        amm_authority,
        market: *market,
        market_program: *market_program,
        nonce,
    })
}

pub fn load_amm_keys(
    client: &RpcClient,
    amm_program: &Pubkey,
    amm_pool: &Pubkey,
) -> Result<AmmKeys> {
    let amm_data = rpc::get_account(client, &amm_pool)?.unwrap();
    let amm = ray_ammv4::state::AmmInfo::load_from_bytes(&amm_data).unwrap();

    // eprintln!("\n********* load_amm_keys *********");
    // eprintln!("*** amm_program: {:?}", amm_program);
    // eprintln!("*** amm_pool: {:?}", amm_pool);
    // eprintln!("*** amm: {:?}\n", amm);

    Ok(AmmKeys {
        amm_pool: *amm_pool,
        amm_target: amm.target_orders,
        amm_coin_vault: amm.coin_vault,
        amm_pc_vault: amm.pc_vault,
        amm_lp_mint: amm.lp_mint,
        amm_open_order: amm.open_orders,
        amm_coin_mint: amm.coin_vault_mint,
        amm_pc_mint: amm.pc_vault_mint,
        amm_authority: ray_ammv4::processor::Processor::authority_id(
            amm_program,
            ray_ammv4::processor::AUTHORITY_AMM,
            amm.nonce as u8,
        )?,
        market: amm.market,
        market_program: amm.market_program,
        nonce: amm.nonce as u8,
    })
}
