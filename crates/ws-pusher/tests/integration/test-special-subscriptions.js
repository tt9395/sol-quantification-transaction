const WebSocket = require('ws');
const chalk = require('chalk');

// Configuration
const wsUrl = process.env.WS_URL || 'ws://localhost:12939/ws-pusher';
const TIMEOUT = 30000; // 30 seconds timeout
const WAIT_TIME = parseInt(process.env.WAIT_TIME) || 10000; // Wait 10 seconds for events

// Special subscription to test
const SUBSCRIPTION_TYPE = process.env.SUBSCRIPTION_TYPE || 'all';

console.log(chalk.blue('WebSocket Special Subscription Test'));
console.log(chalk.gray(`WebSocket URL: ${wsUrl}`));
console.log(chalk.gray(`Testing subscription: ${SUBSCRIPTION_TYPE}`));
console.log(chalk.gray(`Waiting up to ${WAIT_TIME/1000} seconds for events...`));
console.log('');

// Test results
const results = {
  connection: false,
  subscription: false,
  events: {
    pumpfun: 0,
    raydium: 0,
    total: 0
  },
  rejectedSubscription: false
};

// Create WebSocket connection
console.log(chalk.yellow('Connecting to WebSocket...'));
const ws = new WebSocket(wsUrl);

// Set timeout for the entire test
const testTimeout = setTimeout(() => {
  console.log(chalk.red('\nTest timeout reached'));
  printResults();
  ws.close();
  process.exit(results.events.total > 0 ? 0 : 1);
}, TIMEOUT);

// Connection opened
ws.on('open', () => {
  results.connection = true;
  console.log(chalk.green('Connected successfully'));
  
  // Subscribe to special subscription
  const subscriptionMsg = {
    op: 'subscribe',
    params: {
      mints: [SUBSCRIPTION_TYPE],
      event_types: ['trade'],
    }
  };
  
  console.log(chalk.yellow('\nSending special subscription...'));
  console.log(chalk.gray(JSON.stringify(subscriptionMsg, null, 2)));
  
  ws.send(JSON.stringify(subscriptionMsg));
  results.subscription = true;
  console.log(chalk.green('Subscription sent'));
  console.log(chalk.blue(`\nWaiting ${WAIT_TIME/1000} seconds for events...`));
  
  // Wait for events, then close
  setTimeout(() => {
    console.log(chalk.blue('\nWait time completed'));
    ws.close();
  }, WAIT_TIME);
});

// Message received
ws.on('message', (data) => {
  try {
    const rawEvent = JSON.parse(data);
    results.events.total++;
    
    // Log raw event for debugging
    if (results.events.total <= 3) {
      console.log(chalk.yellow(`\nRaw event #${results.events.total}:`));
      console.log(chalk.gray(JSON.stringify(rawEvent, null, 2)));
    }
    
    // Extract the actual event from the wrapper
    // The event is wrapped with the transaction type as the key (e.g., "buy", "sell", "create", "swap")
    const eventKeys = Object.keys(rawEvent);
    const eventType = eventKeys[0]; // "buy", "sell", etc.
    const event = rawEvent[eventType];
    
    // Determine DEX type and mint
    let dexType = 'unknown';
    let mint = 'N/A';
    
    if (event && event.base && event.base.dex) {
      dexType = event.base.dex.toLowerCase();
      if (dexType === 'pumpfun') {
        results.events.pumpfun++;
        mint = event.mint || 'N/A';
      } else if (dexType.includes('raydium') || dexType === 'rayammv4') {
        results.events.raydium++;
        // For Raydium, we can show either input or output token mint
        mint = event.inputTokenMint || event.outputTokenMint || 'N/A';
      }
    }
    
    if (results.events.total <= 5) {
      console.log(chalk.green(`\nEvent #${results.events.total} received (${dexType}):`));
      console.log(chalk.gray(`  Event Type: ${eventType}`));
      console.log(chalk.gray(`  Mint: ${mint}`));
      console.log(chalk.gray(`  DEX: ${event?.base?.dex || 'N/A'}`));
      console.log(chalk.gray(`  Trader: ${event?.base?.traderPublicKey?.substring(0, 8) || 'N/A'}...`));
      console.log(chalk.gray(`  Tx Type: ${event?.base?.txType || 'N/A'}`));
    } else if (results.events.total === 6) {
      console.log(chalk.gray('\n... (showing first 5 events only)'));
    }
    
  } catch (e) {
    // Check if it's a rejection message
    const message = data.toString();
    if (message.includes('Rejecting subscription') || message.includes('not enabled')) {
      results.rejectedSubscription = true;
      console.log(chalk.red('\nSubscription rejected: Special subscriptions not enabled'));
    } else {
      console.log(chalk.red('\nInvalid message received:'));
      console.log(chalk.gray(message.substring(0, 100) + '...'));
    }
  }
});

// Connection closed
ws.on('close', (code, reason) => {
  clearTimeout(testTimeout);
  console.log(chalk.yellow(`\nConnection closed (code: ${code}${reason ? ', reason: ' + reason : ''})`));
  printResults();
  
  // Determine exit code
  let exitCode = 0;
  if (!results.connection) {
    exitCode = 1;
  } else if (SUBSCRIPTION_TYPE !== 'all' && results.rejectedSubscription) {
    // If testing a special subscription and it was rejected, that's expected
    exitCode = 0;
  } else if (results.events.total === 0 && !results.rejectedSubscription) {
    exitCode = 1;
  }
  
  process.exit(exitCode);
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
  
  if (results.rejectedSubscription) {
    console.log(chalk.yellow(`  Special subscription "${SUBSCRIPTION_TYPE}" was rejected (expected if not enabled)`));
  } else {
    console.log(`  Events Received: ${results.events.total > 0 ? chalk.green(`${results.events.total} events`) : chalk.red('No events')}`);
    
    if (results.events.total > 0) {
      console.log(chalk.green(`\n  Event Breakdown:`));
      console.log(chalk.gray(`    - PumpFun: ${results.events.pumpfun}`));
      console.log(chalk.gray(`    - Raydium: ${results.events.raydium}`));
      console.log(chalk.gray(`    - Other: ${results.events.total - results.events.pumpfun - results.events.raydium}`));
      
      // Verify subscription filtering
      if (SUBSCRIPTION_TYPE === 'all_pumpfun' && results.events.raydium > 0) {
        console.log(chalk.red('\n  WARNING: Received Raydium events with all_pumpfun subscription!'));
      } else if (SUBSCRIPTION_TYPE === 'all_raydium' && results.events.pumpfun > 0) {
        console.log(chalk.red('\n  WARNING: Received PumpFun events with all_raydium subscription!'));
      }
    }
  }
  
  console.log(chalk.gray('─'.repeat(50)));
  
  const success = results.connection && (results.events.total > 0 || results.rejectedSubscription);
  console.log(`  Overall:        ${success ? chalk.green('PASS') : chalk.red('FAIL')}`);
}

// Handle process termination
process.on('SIGINT', () => {
  console.log(chalk.yellow('\n\nTest interrupted'));
  ws.close();
  process.exit(1);
});