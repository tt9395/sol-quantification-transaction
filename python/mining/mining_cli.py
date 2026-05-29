import os
import argparse
import logging
import logging.config
from datetime import datetime, timedelta
from mining_data import MiningData, TimeRange

def get_db_params():
    """Retrieve database connection parameters from environment variables"""
    return {
        'dbname': os.getenv('DB_NAME'),
        'user': os.getenv('DB_USER'),
        'password': os.getenv('DB_PASSWORD'),
        'host': os.getenv('DB_HOST'),
        'port': os.getenv('DB_PORT', '5432')
    }

def setup_logging():
    """Configure logging"""
    logging.config.dictConfig({
        'version': 1,
        'disable_existing_loggers': False,
        'formatters': {
            'standard': {
                'format': '%(asctime)s [%(levelname)s] %(name)s: %(message)s'
            },
        },
        'handlers': {
            'default': {
                'level': 'INFO',
                'formatter': 'standard',
                'class': 'logging.StreamHandler',
            },
        },
        'root': {
            'handlers': ['default'],
            'level': 'INFO',
        }
    })

def parse_datetime(datetime_str: str) -> datetime:
    """Parse datetime string in YYYY-MM-DD HH:MM:SS format"""
    return datetime.strptime(datetime_str, '%Y-%m-%d %H:%M:%S')

def populate_data(args):
    """Handle data population command"""
    db_params = get_db_params()
    mining_data = MiningData(db_params)
    
    if args.backfill:
        mining_data.backfill(
            start_time=parse_datetime(args.start_time),
            end_time=parse_datetime(args.end_time),
            batch_hours=args.batch_hours
        )
    else:
        mining_data.update_recent(hours=args.hours)

def main():
    """CLI entry point for market data analysis"""
    parser = argparse.ArgumentParser(description='Cryptocurrency market data analysis tools')
    subparsers = parser.add_subparsers(dest='command', help='Available commands')

    # Data population command
    populate_parser = subparsers.add_parser('populate', help='Populate mining data')
    populate_parser.add_argument('--backfill', action='store_true', help='Backfill historical data')
    populate_parser.add_argument('--start-time', help='Start time (YYYY-MM-DD HH:MM:SS)')
    populate_parser.add_argument('--end-time', help='End time (YYYY-MM-DD HH:MM:SS)')
    populate_parser.add_argument('--batch-hours', type=int, default=24, help='Hours per batch')
    populate_parser.add_argument('--hours', type=int, default=24, help='Hours to update for recent data')

    args = parser.parse_args()
    setup_logging()

    if args.command == 'populate':
        if args.backfill and (not args.start_time or not args.end_time):
            parser.error("--start-time and --end-time are required for backfill")
        populate_data(args)
    else:
        parser.print_help()

if __name__ == '__main__':
    main()
