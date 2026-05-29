# Token Analysis Signal Generator Design

## Overview
A signal generator designed to analyze token trading patterns in the critical first seconds after token creation, specifically targeting high-frequency, bot-heavy meme coin markets. The system maintains a short observation window and tracks trading events to identify potentially suspicious or manipulative trading patterns.

## Core Metrics

### 1. Early Buy Ratio (EBR)
- Purpose: Determine token health by analyzing early buying patterns
- Calculation: Buy volume in early window (2-3s) / Buy volume in total observation window (30s)
- Significance:
  - High ratio indicates concentrated early buying
  - May reveal coordinated buying by creator-controlled wallets
  - Helps identify potential manipulation setups

### 2. Early Sell Ratio (ESR)
- Purpose: Identify suspicious selling patterns immediately after creation
- Calculation: Sell volume in early window (2-3s) / Sell volume in total observation window (30s)
- Significance:
  - High ratio suggests automated/bot trading
  - May indicate creator wallet dumping
  - Helps identify potential rug pulls

## Implementation

### Event Handling

1. TokenCreation Event:
- Start observation for the new token
- Initialize metrics tracking
- Record creation timestamp

2. TokenTrade Event:
- Only process if token creation event was observed
- Add trade to token timeseries
- Categorize as buy/sell for respective ratios

3. Timer Event:
- Calculate EBR and ESR for tokens that have completed observation window
- Emit signals for completed analyses

## Signal Definition

Signal should include:
```
- observationWindow (e.g., 30s)
- earlyWindow (e.g., 3s)
- earlyBuyTotal
- observationWindowBuyTotal
- earlyBuyRatio
- earlySellTotal
- observationWindowSellTotal
- earlySellRatio
- tokenCreationTime
- numOfHolders
```

## Pattern Analysis

Combined metric interpretation:
1. High EBR + Low ESR
   - Potential pump setup
   - Concentrated buying with held positions

2. High EBR + High ESR
   - Likely bot trading
   - Possible wash trading
   - Immediate profit taking

3. Low EBR + High ESR
   - Possible rug pull
   - Suspicious immediate selling

## Implementation Considerations

1. Timing Precision
   - System must handle millisecond-level precision
   - Critical for accurate early window analysis
   - Important for bot pattern detection

2. Data Completeness
   - Must ensure no missing trades in early seconds
   - Incomplete data could skew ratios significantly

3. Performance
   - Quick calculation needed for real-time analysis
   - Efficient storage of short-term trade data
   - Fast signal emission for actionable insights
