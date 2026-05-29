# Data Ingestion

core logic:
- the program listens for token creation events and persist them in database
- from token creation events, it derives a list of tokens to subscribe the trade events for
- it subscribes to the trade events for the list of tokens and persist the trade events in database

maintaining the subscription list:
- when a token is first created, it is added to the token subscription list
- after 24 hours, the token is removed from the subscription list

## Components

TokenCreationSubscriber:
- responsible for subscribing and persisting token creation events

TokenSubscriptionManager:
- responsible for maintaining the token subscription table

TradeSubscriber:
- responsible for subscribing for trade events
- periodically sync its subscription with the token subscription table

