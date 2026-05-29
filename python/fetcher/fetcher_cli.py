import os
import argparse
from binance_funding_rates_fetcher import BinanceFundingRateFetcher
from binance_spot_price_fetcher import BinanceSpotPriceFetcher
from binance_hist_funding_rates_fetcher import BinanceHistoricalFundingRateFetcher
from binance_hist_spot_price_fetcher import BinanceHistoricalSpotPriceFetcher
from binance_hist_mark_price_fetcher import BinanceHistoricalMarkPriceFetcher
from binance_future_instruments_fetcher import BinanceFutureInstrumentsFetcher
from binance_hist_contract_price_fetcher import BinanceHistoricalPriceFetcher
from okx_hist_spot_price_fetcher import OKXHistoricalSpotPriceFetcher
from okx_hist_mark_price_fetcher import OKXHistoricalMarkPriceFetcher
from okx_funding_rates_fetcher import OKXFundingRateFetcher
from okx_hist_funding_rates_fetcher import OKXHistoricalFundingRateFetcher
from okx_future_instruments_fetcher import OKXFutureInstrumentsFetcher
from okx_hist_contract_price_fetcher import OKXHistoricalPriceFetcher
from datetime import datetime, timedelta

def get_db_params():
    """Retrieve database connection parameters from environment variables"""
    return {
        'dbname': os.getenv('DB_NAME'),
        'user': os.getenv('DB_USER'),
        'password': os.getenv('DB_PASSWORD'),
        'host': os.getenv('DB_HOST'),
        'port': os.getenv('DB_PORT', '5432')
    }

def get_api_credentials_bn():
    """Retrieve Binance API credentials from environment variables"""
    return {
        'api_key': os.getenv('BINANCE_API_KEY'),
        'api_secret': os.getenv('BINANCE_API_SECRET')
    }

def get_api_credentials_okx():
    """Retrieve OKX API credentials from environment variables"""
    return {
        'api_key': os.getenv('OKX_API_KEY'),
        'api_secret': os.getenv('OKX_API_SECRET'),
        'passphrase': os.getenv('OKX_PASSPHRASE')
    } 

def run_funding_rates(args):
    """Run Binance funding rates fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_bn()
    
    if args.mode == 'current':
        fetcher = BinanceFundingRateFetcher(db_params, **credentials)
        fetcher.run()
    elif args.mode == 'historical':
        fetcher = BinanceHistoricalFundingRateFetcher(db_params, **credentials)
        
        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)
        
        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None
        
        fetcher.fetch_all_historical_rates(start_time, end_time, symbols)

def run_spot_prices(args):
    """Run Binance spot price fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_bn()
    
    if args.mode == 'current':
        fetcher = BinanceSpotPriceFetcher(db_params, **credentials)
        fetcher.run()
    elif args.mode == 'historical':
        fetcher = BinanceHistoricalSpotPriceFetcher(db_params, **credentials)
        
        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)
        
        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None
        
        fetcher.fetch_historical_prices(start_time, end_time, symbols)

def run_okx_funding_rates(args):
    """Run OKX funding rates fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_okx()
    
    if args.mode == 'current':
        fetcher = OKXFundingRateFetcher(db_params, **credentials)
        fetcher.run()
    elif args.mode == 'historical':
        fetcher = OKXHistoricalFundingRateFetcher(db_params, **credentials)
        
        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)
        
        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None
        
        fetcher.fetch_all_historical_rates(start_time, end_time, symbols)

def run_okx_spot_prices(args):
    """Run OKX spot price fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_okx()
    
    if args.mode == 'current':
        fetcher = OKXHistoricalSpotPriceFetcher(db_params, **credentials)
        fetcher.run()
    elif args.mode == 'historical':
        fetcher = OKXHistoricalSpotPriceFetcher(db_params, **credentials)
        
        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)
        
        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None
        
        fetcher.fetch_historical_prices(start_time, end_time, symbols)

def run_okx_mark_prices(args):
    """Run OKX mark price fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_okx()
    
    if args.mode == 'current':
        # Note: No current mark price fetcher, so we'll just log this
        print("Current mark price fetching not implemented")
    elif args.mode == 'historical':
        fetcher = OKXHistoricalMarkPriceFetcher(db_params, **credentials)
        
        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)
        
        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None
        
        fetcher.fetch_all_historical_mark_prices(start_time, end_time, symbols)

def run_okx_instruments(args):
    """Run OKX instruments fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_okx()
    
    fetcher = OKXFutureInstrumentsFetcher(db_params, **credentials)
    fetcher.run()

def run_okx_contract_prices(args):
    """Run OKX historical contract price fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_okx()

    if args.mode == 'historical':
        fetcher = OKXHistoricalPriceFetcher(db_params, **credentials)

        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)

        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None

        fetcher.fetch_all_historical_prices(start_time, end_time, symbols)

def run_binance_instruments(args):
    """Run Binance instruments fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_bn()
    
    fetcher = BinanceFutureInstrumentsFetcher(db_params, **credentials)
    fetcher.run()

def run_contract_prices(args):
    """Run Binance historical contract price fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_bn()

    if args.mode == 'historical':
        fetcher = BinanceHistoricalPriceFetcher(db_params, **credentials)

        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)

        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None

        fetcher.fetch_all_historical_prices(start_time, end_time, symbols)

def run_mark_prices(args):
    """Run Binance mark price fetcher"""
    db_params = get_db_params()
    credentials = get_api_credentials_bn()
    
    if args.mode == 'current':
        # Note: No current mark price fetcher, so we'll just log this
        print("Current mark price fetching not implemented")
    elif args.mode == 'historical':
        fetcher = BinanceHistoricalMarkPriceFetcher(db_params, **credentials)
        
        # Determine date range
        end_time = datetime.now()
        start_time = end_time - timedelta(days=args.days)
        
        # Optional symbols filter
        symbols = args.symbols.split(',') if args.symbols else None
        
        fetcher.fetch_all_historical_mark_prices(start_time, end_time, symbols)

def main():
    parser = argparse.ArgumentParser(description='Cryptocurrency Data Fetchers')
    subparsers = parser.add_subparsers(help='Exchanges', dest='exchange')

    # Binance Subcommands
    binance_parser = subparsers.add_parser('binance', help='Binance data fetching')
    binance_subparsers = binance_parser.add_subparsers(dest='data_type')

    # Binance Funding Rates
    binance_funding_parser = binance_subparsers.add_parser('funding-rates', help='Funding rates')
    binance_funding_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    binance_funding_parser.add_argument('--days', type=int, default=30)
    binance_funding_parser.add_argument('--symbols', type=str)
    binance_funding_parser.set_defaults(func=run_funding_rates)

    # Binance Spot Prices
    binance_spot_parser = binance_subparsers.add_parser('spot-prices', help='Spot prices')
    binance_spot_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    binance_spot_parser.add_argument('--days', type=int, default=5)
    binance_spot_parser.add_argument('--symbols', type=str)
    binance_spot_parser.set_defaults(func=run_spot_prices)

    # Binance Mark Prices
    binance_mark_parser = binance_subparsers.add_parser('mark-prices', help='Mark prices')
    binance_mark_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    binance_mark_parser.add_argument('--days', type=int, default=5)
    binance_mark_parser.add_argument('--symbols', type=str)
    binance_mark_parser.set_defaults(func=run_mark_prices)

    # Binance Instruments
    binance_instruments_parser = binance_subparsers.add_parser('instruments', help='Futures instruments')
    binance_instruments_parser.set_defaults(func=run_binance_instruments)

    # Binance Contract Prices
    binance_contract_parser = binance_subparsers.add_parser('contract-prices', help='Perpetual contract prices')
    binance_contract_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    binance_contract_parser.add_argument('--days', type=int, default=5)
    binance_contract_parser.add_argument('--symbols', type=str)
    binance_contract_parser.set_defaults(func=run_contract_prices)

    # OKX Subcommands
    okx_parser = subparsers.add_parser('okx', help='OKX data fetching')
    okx_subparsers = okx_parser.add_subparsers(dest='data_type')

    # OKX Funding Rates
    okx_funding_parser = okx_subparsers.add_parser('funding-rates', help='Funding rates')
    okx_funding_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    okx_funding_parser.add_argument('--days', type=int, default=30)
    okx_funding_parser.add_argument('--symbols', type=str)
    okx_funding_parser.set_defaults(func=run_okx_funding_rates)

    # OKX Spot Prices
    okx_spot_parser = okx_subparsers.add_parser('spot-prices', help='Spot prices')
    okx_spot_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    okx_spot_parser.add_argument('--days', type=int, default=5)
    okx_spot_parser.add_argument('--symbols', type=str)
    okx_spot_parser.set_defaults(func=run_okx_spot_prices)

    # OKX Mark Prices
    okx_mark_parser = okx_subparsers.add_parser('mark-prices', help='Mark prices')
    okx_mark_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    okx_mark_parser.add_argument('--days', type=int, default=5)
    okx_mark_parser.add_argument('--symbols', type=str)
    okx_mark_parser.set_defaults(func=run_okx_mark_prices)

    # OKX Instruments
    okx_instruments_parser = okx_subparsers.add_parser('instruments', help='Futures instruments')
    okx_instruments_parser.set_defaults(func=run_okx_instruments)

    # OKX Contract Prices
    okx_contract_parser = okx_subparsers.add_parser('contract-prices', help='Perpetual contract prices')
    okx_contract_parser.add_argument('--mode', choices=['current', 'historical'], default='current')
    okx_contract_parser.add_argument('--days', type=int, default=5)
    okx_contract_parser.add_argument('--symbols', type=str)
    okx_contract_parser.set_defaults(func=run_okx_contract_prices)
    
    # Parse arguments
    args = parser.parse_args()
    
    # If no subcommand is provided, show help
    if not args.exchange:
        parser.print_help()
        return
    
    # Run the appropriate function
    args.func(args)

if __name__ == "__main__":
    main()
