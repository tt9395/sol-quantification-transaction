local g = import '../g.libsonnet';

local panels = import '../common/panels.libsonnet';
local queries = import './queries.libsonnet';

g.dashboard.new(title='Sniper Logs')
+ g.dashboard.withUid('sniper-logs')
+ g.dashboard.withPanels(
  panels.logs.base('All logs', queries.sniperLogs) +
  g.panel.logs.panelOptions.withGridPos(h=15, w=24, x=0, y=0)
)
