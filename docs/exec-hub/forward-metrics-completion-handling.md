# Implement Forward Metrics Completion Handling

## Objective
Add support for handling completed forward metrics calculations by:
1. Adding a new event type
2. Modifying the forward metrics manager to return completion events
3. Updating the trade server to persist completed metrics

## Implementation Steps

### 1. Add New Event Type
Add a new variant to the `SystemEvent` enum:
```rust
ForwardMetricsComplete {
    signal_id: u32,
    metrics: ForwardMetrics
}
```

### 2. Modify ForwardMetricsCalculatorManager
Update `handle_event` to return an optional SystemEvent:
```rust
async fn handle_event(&mut self, event: &SystemEvent) -> Result<Option<SystemEvent>>;
```
When metrics are finalized (likely in `handle_timer`), return:
```rust
Ok(Some(SystemEvent::ForwardMetricsComplete {
    signal_id: /* signal ID */,
    metrics: /* completed metrics */
}))
```

### 3. Update TradeServer
Modify the `run` method to handle the new event:
```rust
match self.forward_metrics_manager.handle_event(&event).await {
    Ok(Some(SystemEvent::ForwardMetricsComplete { signal_id, metrics })) => {
        if let Err(e) = self.token_selection_repo
            .update_forward_metrics(signal_id, &metrics)
            .await 
        {
            error!("Failed to update forward metrics for signal {}: {}", signal_id, e);
        }
    }
    Ok(None) => {}
    Err(e) => {
        error!("Failed to handle trade event in forward metrics manager: {}", e);
    }
}
```

## Key Considerations
- No need to enqueue the ForwardMetricsComplete event back to the coordinator
- Ensure proper error handling for database updates
- Maintain existing error logging for failed metric calculations
- Keep the signal ID tracking consistent with the existing implementation

## Testing Requirements
1. Verify that completed metrics are properly persisted to the database
2. Ensure error cases are properly logged
3. Confirm that normal event processing continues unaffected
4. Test with multiple signals completing at different times
