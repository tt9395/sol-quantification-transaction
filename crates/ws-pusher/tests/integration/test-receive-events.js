const WebSocket = require('ws');
const chalk = require('chalk');

// Configuration
const wsUrl = process.env.WS_URL || 'ws://localhost:8081/';
const TIMEOUT = 60000; // 60 seconds to wait for events
const WAIT_TIME = parseInt(process.env.WAIT_TIME) || 20000; // Wait 20 seconds for events before closing

// Token mints to subscribe to (comma-separated)
// Special mints: "all" (all events), "all_pumpfun" (PumpFun only), "all_raydium" (Raydium only)
const TOKEN_MINTS = process.env.TOKEN_MINTS || 'So11111111111111111111111111111111111111112';
const mints = TOKEN_MINTS.split(',').map(m => m.trim());

console.log(chalk.blue('WebSocket Event Reception Test'));
console.log(chalk.gray(`WebSocket URL: ${wsUrl}`));
console.log(chalk.gray(`Waiting up to ${WAIT_TIME/1000} seconds for trade events...`));
console.log(chalk.yellow(`\nNote: Make sure the TOKEN_MINTS you're subscribing to have active events!`));
console.log(chalk.gray(`Current mints: ${mints.join(', ')}`));
console.log(chalk.gray(`To specify different mints: TOKEN_MINTS=mint1,mint2 npm run test:events`));
console.log(chalk.gray(`Special subscriptions: TOKEN_MINTS=all (all events), TOKEN_MINTS=all_pumpfun, TOKEN_MINTS=all_raydium`));
console.log('');

// Test results
const results = {
  connection: false,
  subscription: false,
  events: []
};

// Create WebSocket connection
console.log(chalk.yellow('Connecting to WebSocket...'));
const ws = new WebSocket(wsUrl);

// Set timeout for the entire test
const testTimeout = setTimeout(() => {
  console.log(chalk.red('\nTest timeout reached'));
  printResults();
  ws.close();
  process.exit(results.events.length > 0 ? 0 : 1);
}, TIMEOUT);

// Connection opened
ws.on('open', () => {
  results.connection = true;
  console.log(chalk.green('Connected successfully'));
  
  // Subscribe to specified mints
  const subscriptionMsg = {
    op: 'subscribe',
    params: {
      mints: mints,
      event_types: ['trade', 'k_line'], // snake_case as per serde rename
      kline_intervals: ['1m', '5m', '15m', '1h'] // Use shortened format as per serde rename
    }
  };
  
  console.log(chalk.yellow('\nSending subscription...'));
  console.log(chalk.gray(JSON.stringify(subscriptionMsg, null, 2)));
  
  ws.send(JSON.stringify(subscriptionMsg));
  results.subscription = true;
  console.log(chalk.green('Subscription sent'));
  console.log(chalk.blue(`\nWaiting ${WAIT_TIME/1000} seconds for events from Redis pubsub...`));
  
  // Wait for events, then close
  setTimeout(() => {
    console.log(chalk.blue('\nWait time completed'));
    ws.close();
  }, WAIT_TIME);
});

// Message received
ws.on('message', (data) => {
  console.log(chalk.gray(`\nRaw message received: ${data.toString().substring(0, 200)}...`));
  
  try {
    const event = JSON.parse(data);
    results.events.push(event);
    
    console.log(chalk.green(`\nEvent #${results.events.length} received:`));
    
    // Display event type and key details
    if (event.base) {
      // Trade event
      console.log(chalk.cyan(`  Type: Trade Event (${event.base.dex})`));
      console.log(chalk.gray(`  Mint: ${event.mint}`));
      console.log(chalk.gray(`  Tx Type: ${event.base.txType}`));
      console.log(chalk.gray(`  Trader: ${event.base.traderPublicKey.substring(0, 8)}...`));
      console.log(chalk.gray(`  Timestamp: ${new Date(event.base.timestamp).toISOString()}`));
      
      if (event.tokenAmount !== undefined) {
        console.log(chalk.gray(`  Token Amount: ${event.tokenAmount}`));
      }
      if (event.marketCapSol !== undefined) {
        console.log(chalk.gray(`  Market Cap (SOL): ${event.marketCapSol}`));
      }
    } else if (event.interval) {
      // K-line event
      console.log(chalk.cyan(`  Type: K-line Event (${event.interval})`));
      console.log(chalk.gray(`  Mint: ${event.mint}`));
      console.log(chalk.gray(`  Open: ${event.open}, Close: ${event.close}`));
      console.log(chalk.gray(`  High: ${event.high}, Low: ${event.low}`));
      console.log(chalk.gray(`  Volume: ${event.volume}`));
    } else if (event.signature && event.name) {
      // Token creation event
      console.log(chalk.cyan(`  Type: Token Creation Event`));
      console.log(chalk.gray(`  Name: ${event.name} (${event.symbol})`));
      console.log(chalk.gray(`  Mint: ${event.mint}`));
      console.log(chalk.gray(`  Initial Buy: ${event.initialBuy} SOL`));
    } else {
      // Unknown event type
      console.log(chalk.yellow(`  Type: Unknown Event`));
      console.log(chalk.gray(`  Raw: ${JSON.stringify(event).substring(0, 100)}...`));
    }
    
  } catch (e) {
    console.log(chalk.red('\nInvalid message received:'));
    console.log(chalk.gray(data.toString()));
  }
});

// Connection closed
ws.on('close', (code, reason) => {
  clearTimeout(testTimeout);
  console.log(chalk.yellow(`\nConnection closed (code: ${code}${reason ? ', reason: ' + reason : ''})`));
  printResults();
  process.exit(results.connection && results.events.length > 0 ? 0 : 1);
});

// Error handling
ws.on('error', (error) => {
  console.log(chalk.red(`\nError: ${error.message}`));
  
  if (error.code === 'ECONNREFUSED') {
    console.log(chalk.red('   Make sure ws-pusher is running on ' + wsUrl));
  }
});

// Print test results
function printResults() {
  console.log(chalk.blue('\nTest Results:'));
  console.log(chalk.gray('─'.repeat(50)));
  
  console.log(`  Connection:     ${results.connection ? chalk.green('PASS') : chalk.red('FAIL')}`);
  console.log(`  Subscription:   ${results.subscription ? chalk.green('PASS') : chalk.gray('SKIP')}`);
  console.log(`  Events Received: ${results.events.length > 0 ? chalk.green(`${results.events.length} events`) : chalk.red('No events')}`);
  
  if (results.events.length > 0) {
    console.log(chalk.green(`\n  Event Summary:`));
    const eventTypes = {};
    results.events.forEach(event => {
      let type = 'unknown';
      if (event.base) type = `trade-${event.base.dex}`;
      else if (event.interval) type = `kline-${event.interval}`;
      else if (event.signature && event.name) type = 'token-creation';
      
      eventTypes[type] = (eventTypes[type] || 0) + 1;
    });
    
    Object.entries(eventTypes).forEach(([type, count]) => {
      console.log(chalk.gray(`    - ${type}: ${count}`));
    });
  }
  
  console.log(chalk.gray('─'.repeat(50)));
  console.log(`  Overall:        ${results.connection && results.events.length > 0 ? chalk.green('PASS') : chalk.red('FAIL')}`);
  
  if (!results.connection) {
    console.log(chalk.red('\n  Could not connect to ws-pusher'));
  } else if (results.events.length === 0) {
    console.log(chalk.yellow('\n  Connected but no events received'));
    console.log(chalk.yellow('  Possible reasons:'));
    console.log(chalk.yellow('  - No events being published to Redis pubsub channel'));
    console.log(chalk.yellow('  - Subscription filter not matching any events'));
    console.log(chalk.yellow('  - Redis connection issue in ws-pusher'));
  }
}

// Handle process termination
process.on('SIGINT', () => {
  console.log(chalk.yellow('\n\nTest interrupted'));
  ws.close();
  process.exit(1);
});