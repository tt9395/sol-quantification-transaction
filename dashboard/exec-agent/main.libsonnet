local g = import '../g.libsonnet';

local row = g.panel.row;

local panels = import '../common/panels.libsonnet';
local queries = import './queries.libsonnet';
local variables = import './variables.libsonnet';

g.dashboard.new(title='Sniper')
+ g.dashboard.withUid('sniper')
+ g.dashboard.withVariables([
  variables.env,
])
+ g.dashboard.withPanels(
  g.util.grid.makeGrid([
    row.new('Trade Server')
    // Panels for Trade Server metrics
    + row.withPanels([
      panels.timeSeries.short('token events processed /s', queries.tokenEvents),
      panels.timeSeries.milliseconds('Execution Latency (ms)', queries.executionLatency),
      panels.timeSeries.short('Orders Executed /s', queries.ordersExecuted),
      panels.timeSeries.short('Signals Processed /s', queries.signalsProcessed),
      panels.timeSeries.percentage('Fill Rate (%)', queries.fillRate),
    ]),
    row.new('Position Manager & Sniper Core')
    // Panels for Position Manager and core Sniper metrics
    + row.withPanels([
        panels.timeSeries.short('Timer Events Handled /s', queries.timerEventsHandled),
        panels.timeSeries.short('Update Price Calls /s', queries.updatePriceCalls),
        panels.timeSeries.short('Signals Generated /s', queries.signalsGenerated),
        panels.timeSeries.short('Watched Wallets', queries.watchedWallets),
    ]),
  ], panelWidth=6, panelHeight=8), // Adjusted panelWidth to 6 to fit 4 panels per row
)

