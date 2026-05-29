local g = import '../g.libsonnet';
local prometheusQuery = g.query.prometheus;

{
  txSubTransactionsProcessed: prometheusQuery.new(
    'prometheus',
    |||
      avg by (instance) (rate(tx_sub_transactions_processed{job="tx-sub"}[5m]))
    |||
  ) + prometheusQuery.withLegendFormat('{{ instance }}'),
  txSubBlocktimeLatencyP50: prometheusQuery.new(
    'prometheus',
    |||
      histogram_quantile(0.5, sum by (le, instance) (rate(tx_sub_block_time_latency_ms_bucket{job="tx-sub"}[5m])))
    |||
  ) + prometheusQuery.withLegendFormat('{{ instance }}'),

  txSubParsedTradesRate: prometheusQuery.new(
    'prometheus',
    |||
      sum by (dex, instance) (rate(tx_sub_parsed_trades_total{job="tx-sub"}[5m]))
    |||
  ) + prometheusQuery.withLegendFormat('{{ dex }} {{ instance }}'),
}
