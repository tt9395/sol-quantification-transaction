# Data Pipeline Overview

## Architecture Overview

Our crypto data ingestion pipeline is designed to fetch and process data from multiple exchanges, maintaining high reliability and data quality.

### Technology Stack

- **Apache Airflow**: Orchestration engine
  - LocalExecutor for lightweight deployment
  - Docker-based deployment
  - Built-in retry logic
- **Docker Compose**: Deployment platform
  - Simpler than Kubernetes for our scale
  - Manages Airflow and database containers
- **PostgreSQL**: Dual instance setup
  - Airflow metadata storage
  - Application data storage
  - TimescaleDB extension enabled

### Pipeline Components

```mermaid
flowchart TB
    subgraph Schedule["Schedule Controls"]
        daily["Daily Tasks"]
        four_hour["4-Hour Tasks"]
        hourly["Hourly Tasks"]
    end

    subgraph ExchangeTiming["Exchange-Specific Timing"]
        binance_eod["Binance EOD"]
        okx_eod["OKX EOD"]
    end

    subgraph DataCollection["Data Collection"]
        subgraph Daily["Daily Tasks"]
            instruments["Update Instruments"]
        end
        
        subgraph FourHourly["4-Hour Tasks"]
            funding["Funding Rates"]
        end
        
        subgraph Hourly["Hourly Tasks"]
            mark_prices["Mark Prices"]
            contract_prices["Contract Prices"]
        end
    end

    subgraph Processing["Data Processing"]
        symbol_norm["Symbol Normalization"]
        fallback_norm["Fallback Normalization"]
        view_refresh["Refresh Views"]
    end

    subgraph Validation["Data Validation"]
        quality_checks["Quality Checks"]
        gap_detection["Gap Detection"]
        alert_system["Alert System"]
    end

    daily --> instruments
    four_hour --> funding
    hourly --> mark_prices & contract_prices

    ExchangeTiming --> DataCollection

    instruments & funding & mark_prices & contract_prices --> symbol_norm
    symbol_norm -- "on failure" --> fallback_norm
    symbol_norm & fallback_norm --> view_refresh
    view_refresh --> quality_checks --> gap_detection --> alert_system
```

## Key Design Decisions

### Schedule Timing

- Daily tasks at UTC midnight
- Four-hour tasks aligned with funding updates
- Hourly tasks for regular price updates

### Exchange Integration

- Support for multiple exchanges
- Exchange-specific timing adjustments
- Standardized data formats

### Data Quality

- Multi-level validation
- Automated gap detection
- Alert system for anomalies

## Cross-References

- Implementation Guide for setup details
- Monitoring & Alerts for data quality monitoring
