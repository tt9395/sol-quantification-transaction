# Funding Rate Arbitrage

## Logic
- Cross CEX funding arb, eg BN: +0.01%, OKX: +0.08% -> long BN short OKX
- Profit comes from funding rate differential
- Costs include spread and trading fees
- Net profit = funding income - total costs

## Profit & Cost Calculation

### Entry Costs
1. Spread Cost = (Long Exchange Ask - Short Exchange Bid)
2. Trading Fee Cost = (Long Position × Long Fee) + (Short Position × Short Fee)
3. Total Entry Cost = Spread Cost + Trading Fee Cost

### Expected Funding Income
1. One Funding Period (8h) Net Income = Position Size × Mark Price × (Higher Rate - Lower Rate)
2. Guaranteed Income = One Period Income × (Hours Remaining / 8)

### Example Calculation
```
Time Context:
- Current time: 8:30 AM
- Last funding time: 8:00 AM
- Next funding time: 16:00 AM (7.5 hours remaining)

Prices & Rates:
Binance (Long):
- Ask price: $60,100
- Funding rate: +0.01% (we pay)
- Maker fee: 0.01%

OKX (Short):
- Bid price: $59,900
- Funding rate: +0.08% (we receive)
- Maker fee: 0.01%

Mark Price: $60,000

Costs Calculation:
1. Spread Cost = $60,100 - $59,900 = $200
2. Trading Fee Cost = ($60,100 × 0.01%) + ($59,900 × 0.01%) = $12
3. Total Entry Cost = $200 + $12 = $212

Income Calculation:
1. One Period Income = 1 BTC × $60,000 × (0.08% - 0.01%) = $42
2. Guaranteed Income = $42 × (7.5/8) = $39.375

Net Result:
- Total Cost: $212
- Guaranteed Income: $39.375
- Not profitable in this case
```

## Exit Strategy

### Exit Conditions
1. Spread Compression
   - When the price spread between exchanges narrows
   - Example: Entry with $200 spread (Buy Binance $60,100, Sell OKX $59,900)
   - Exit when spread narrows (Sell Binance $60,000, Buy OKX $59,950)
   - Net spread P&L improves from -$200 to -$150

2. Funding Rate Deterioration
   - When funding differential drops below historical norms
   - When differential shows signs of becoming negative

### Early Exit Evaluation
Balance between remaining funding income and spread gains:
1. Exit if spread gain > remaining funding × 1.2
2. Hold if remaining funding > spread gain × 1.5
3. Consider market volatility and capital efficiency

## Data Mining
1. Filter out coins that both CEX listed
2. Filter out by volume (>1m) -> for better liquidity
3. Filter out by funding rate arbitrage (by order) -> APY ranking
4. Collect price data (1m) & if possible top 1% bid & ask for 1m
5. Set spread threshold for each pairs and backtest with funding
6. Check historical funding diff. time period for selected pairs

## Signal Generator
Entry criteria:
1. Guaranteed funding income > Total costs
2. Sufficient remaining time until next funding
3. Volume > 1m on both exchanges
4. Spread within threshold
5. Income > costs × 1.2 (20% minimum profit)

## Execution
Opening positions:
- Limit order on thinner orderbook CEX
- Best bid/ask other CEX once executed
- Set spread as stop loss

Closing positions:
- Mirror opening execution method
- Use maker orders when possible
- Monitor spot-perpetual relationship near funding updates
