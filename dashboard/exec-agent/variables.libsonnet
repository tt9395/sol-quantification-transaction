local g = import '../g.libsonnet';
local var = g.dashboard.variable;

{
  env:
    var.query.new('env')
    + var.query.withDatasource(type='prometheus', uid='prometheus')
    + var.query.queryTypes.withLabelValues(
      'env',
      'trade_server_token_events',
    )
    + var.query.withRefresh('time')
    + var.query.selectionOptions.withMulti()
    + var.query.selectionOptions.withIncludeAll(),
}
