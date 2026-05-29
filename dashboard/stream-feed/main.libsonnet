local g = import '../g.libsonnet';

local row = g.panel.row;

local panels = import '../common/panels.libsonnet';
local queries = import './queries.libsonnet';

g.dashboard.new(title='Tx Subscriptions')
+ g.dashboard.withUid('tx-subscriptions')
+ g.dashboard.withPanels(
  g.util.grid.makeGrid([
    row.new('Data Subscription')
    + row.withPanels([
      panels.timeSeries.short('transactions processed /s', queries.txSubTransactionsProcessed),
      panels.timeSeries.milliseconds('block time latency p50', queries.txSubBlocktimeLatencyP50),
      panels.timeSeries.short('Parsed Trades /s by DEX', queries.txSubParsedTradesRate),
    ]),
  ], panelWidth=6),
)

