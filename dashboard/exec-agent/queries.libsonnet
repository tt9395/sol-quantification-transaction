local g = import '../g.libsonnet';
local prometheusQuery = g.query.prometheus;
local lokiQuery = g.query.loki;
local variables = import './variables.libsonnet';

{
  tokenEvents: prometheusQuery.new(
    'prometheus',
    |||
      avg by (job, env) (rate(trade_server_token_events{env=~"$%s"}[5m]))
    ||| % variables.env.name
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }}'),

  sniperLogs: lokiQuery.new(
    'loki-1',
    |||
      {job="sniper-staging-logs", env=~"$%s"} | json
    ||| % variables.env.name
  ),

  ordersExecuted: prometheusQuery.new(
    'prometheus',
    |||
      sum by (job, env, result) (rate(trade_server_orders_executed{env=~"$%s"}[5m]))
    ||| % variables.env.name
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }} - {{ result }}'),

  signalsProcessed: prometheusQuery.new(
    'prometheus',
    |||
      sum by (job, env, signal_type) (rate(trade_server_signals_processed{env=~"$%s"}[5m]))
    ||| % variables.env.name
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }} - {{ signal_type }}'),

  executionLatency: [
    prometheusQuery.new(
      'prometheus',
      |||
        histogram_quantile(
          0.95,
          sum by (le, job, env) (
            rate(trade_server_execution_latency_ms_bucket{env=~"$%s"}[5m])
          )
        )
      ||| % variables.env.name
    ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }} - p95'),
    prometheusQuery.new(
      'prometheus',
      |||
        histogram_quantile(
          0.50,
          sum by (le, job, env) (
            rate(trade_server_execution_latency_ms_bucket{env=~"$%s"}[5m])
          )
        )
      ||| % variables.env.name
    ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }} - p50'),
  ],

  fillRate: prometheusQuery.new(
    'prometheus',
    |||
      (
        sum by (job, env) (increase(trade_server_orders_executed{env=~"$%s", result="filled"}[30m]))
        /
        sum by (job, env) (increase(trade_server_signals_processed{env=~"$%s"}[30m]))
      ) * 100
    ||| % [variables.env.name, variables.env.name]
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }} - Fill Rate (%)'),

  timerEventsHandled: prometheusQuery.new(
    'prometheus',
    |||
      avg by (job, env) (rate(position_manager_timer_events_handled{env=~"$%s"}[5m]))
    ||| % variables.env.name
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }}'),

  updatePriceCalls: prometheusQuery.new(
    'prometheus',
    |||
      avg by (job, env) (rate(position_manager_update_price_calls{env=~"$%s"}[5m]))
    ||| % variables.env.name
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }}'),

  signalsGenerated: prometheusQuery.new(
    'prometheus',
    |||
      sum by (job, env, status) (rate(sniper_signals_generated{env=~"$%s"}[5m]))
    ||| % variables.env.name
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }} - {{ status }}'),

  watchedWallets: prometheusQuery.new(
    'prometheus',
    |||
      avg by (job, env) (sniper_watched_wallets_count{env=~"$%s"})
    ||| % variables.env.name
  ) + prometheusQuery.withLegendFormat('{{ job }} - {{ env }}'),
}
