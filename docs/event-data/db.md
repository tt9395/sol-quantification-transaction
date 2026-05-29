<pumpfun_trades_from_events_mv_v1_schema>
describe table pumpfun_trades_from_events_mv_v1;

output:
ts	DateTime('UTC')					
day	Date					
queue	String					
txType	String					
signature	String					
mint	String					
traderPublicKey	String					
tokenAmount	Float64					
newTokenBalance	Nullable(Float64)					
bondingCurveKey	Nullable(String)					
vTokensInBondingCurve	Float64					
vSolInBondingCurve	Float64					
price	Float64					
marketCapSol	Float64					
realSolReserves	Float64					
realTokenReserves	Float64					
feeRecipient	String					
feeBasisPoints	UInt16					
feeAmount	Float64					
creator	String					
creatorFeeBasisPoints	UInt16					
creatorFeeAmount	Float64					
timestamp	UInt64					
slot	UInt64					
raw_json	String			
</pumpfun_trades_from_events_mv_v1_schema>		
