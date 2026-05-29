# Token Selection Signal Generator Design

## Overview
A higher-level signal generator that combines signals from other generators to make token selection decisions. It primarily processes pattern detection signals and token analysis signals to identify promising tokens within trending symbol groups.

## Core Concepts

### Symbol-Based Pattern Recognition
- When a pattern is detected for a symbol, it indicates the symbol is "hot"
- All tokens sharing this symbol are monitored during an observation window
- Multiple pattern detections for the same symbol indicate continued trend strength
- Each pattern detection extends the observation window

### Signal Processing Windows
1. **Symbol Observation Window**
   - Configurable duration (e.g., 15 minutes)
   - Started by pattern detection
   - Extended by subsequent pattern detections
   - Symbol considered "active" during this window

2. **Token Analysis Cache Window**
   - Longer than symbol observation window (e.g., 1 hour)
   - Rolling window for recent token analysis signals
   - Maintains historical context for newly active symbols
   - Prevents unbounded memory growth

### Window Relationships
- Analysis cache window > Symbol observation window
- Allows historical context when symbols become active
- Balances signal capture with memory efficiency

## Data Structures

```rust
struct TokenSelectionSignalGenerator {
    // Track active symbols and their expiration
    active_symbols: Map<Symbol, (PatternDetectedSignal, DateTime<Utc>)>,
    
    // Cache recent token analyses grouped by symbol
    recent_token_analyses: Map<Symbol, VecDeque<(DateTime<Utc>, TokenAnalysisSignal)>>,
    
    // Configuration
    symbol_window: Duration,
    analysis_cache_window: Duration,
}
```

## Processing Logic

### Pattern Detection Signal
1. When received:
   - If symbol already active: extend observation window
   - If symbol not active: mark active and process cached analyses
   - Evaluate all relevant token analyses for signal generation

### Token Analysis Signal
1. When received:
   - Add to recent_token_analyses under symbol
   - If symbol active: evaluate for signal generation
   - Maintain cache window size

### Timer Event
1. Regular cleanup:
   - Remove expired symbols
   - Remove old analysis signals beyond cache window

### Signal Generation
- Apply configured filters to each candidate token
- Generate selection signals for tokens meeting criteria
- Include selection reason and relevant metrics

## Example Scenarios

### Scenario 1: Normal Pattern -> Analysis Flow
```
Time 0: TokenAnalysis received for mint1 (symbol: "PEPE")
Time 2: TokenAnalysis received for mint2 (symbol: "PEPE")
Time 5: PatternDetected for symbol "PEPE" 
Time 7: TokenAnalysis received for mint3 (symbol: "PEPE")
```
- All analyses within cache window evaluated
- Selection signals possible for any qualifying mint

### Scenario 2: Pattern Extension
```
Time 0: PatternDetected for "DOGE"
Time 10: TokenAnalysis for mint4 (symbol: "DOGE")
Time 14: PatternDetected for "DOGE" again
```
- Symbol window extends at Time 14
- Previous analyses remain valid
- Continues evaluating new analyses

### Scenario 3: Expiration Handling
```
Time 0: TokenAnalysis for mint5 (symbol: "MOON")
Time 30: PatternDetected for "MOON"
Time 90: TokenAnalysis for mint6 (symbol: "MOON")
```
With 60min analysis cache, 15min symbol window:
- Time 0 analysis expires from cache
- Time 30 pattern finds no cached signals
- Time 90 analysis ignored (symbol expired)

## Memory Management
- Bounded memory usage through:
  - Fixed-duration symbol observation window
  - Rolling analysis cache window
  - Regular cleanup of expired data

## Configuration Parameters
1. Symbol observation window duration
2. Analysis cache window duration
3. Token selection filters and thresholds
