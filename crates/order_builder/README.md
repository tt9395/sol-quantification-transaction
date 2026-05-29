# txn_maker

`txn_maker` generates swap trades and other supporting instructions

## Endpoints

- `/healthcheck`
- `/ammv4_swap`
- `/pfun_swap`

## Response format

Responses for instruction/transaction generating endpoints will consist of an object :

```typescript
type TxnMakerResponse = 
  | ({
      encoded64: string;
    })
  | ({
      error: string;
    });
```

where `encoded64` is the base64-encoded transaction, messages are returned in 'V0' format.

## Requests

### Common fields for requests (`common_fields`)

```typescript
type CommonFields = {
  signer: string;
  payer: string;

  durableNonce?: string;     // optional dura nonce account

  computeUnitPx?: number;    // u64
  computeUnitLimit?: number; // u32
  jitoTip?: number;          // u64
  blxrTip?: number;          // u64
  nozomiTip?: number;        // u64
  zslotTip?: number;         // u64
  noLaterThan?: number;      // u64, max slot otherwise revert
                             // depends on being passed a valid program id in config

  logStr?: string;           // logged as memo as is
  logData?: Buffer;          // logged hex-encoded (:02x)
}                        
```

### `/ammv4_swap`

```typescript
type AMMv4SwapReq = {
 
  ...(common_fields),

  inAmount: number;          // u64
  baseOut: boolean;
  market: string;            // serum mkt pubkey
  inputToken: string;        // mint pubkey
}
```

### `/pfun_swap`

```typescript
type PfunSwapReq = {
 
  ...(common_fields),

  mint: string; // pubkey, token mint
  isBuy: boolean;
  amount: number; // u64
  maxOrMin: number; // u64, min out or max in for buy/sell
}
```

## arguments to txn-maker svc

Supports `env`.

```
Options:
  -c, --config-file <CONFIG_FILE>  
```
