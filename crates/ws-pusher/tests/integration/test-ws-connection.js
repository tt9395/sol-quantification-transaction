const WebSocket = require('ws');
const chalk = require('chalk');

// Configuration
const wsUrl = process.env.WS_URL || 'ws://localhost:12939/';
const TIMEOUT = 10000; // 10 seconds

console.log(chalk.blue('WebSocket Integration Test'));
console.log(chalk.gray(`WebSocket URL: ${wsUrl}`));
console.log('');

// Test results
const results = {
  connection: false,
  subscription: false,
  messageReceived: false,
  errors: []
};

// Create WebSocket connection
console.log(chalk.yellow('Connecting to WebSocket...'));
const ws = new WebSocket(wsUrl);

// Set timeout for the entire test
const testTimeout = setTimeout(() => {
  console.log(chalk.red('\nTest timeout reached'));
  printResults();
  ws.close();
  process.exit(1);
}, TIMEOUT);

// Connection opened
ws.on('open', () => {
  results.connection = true;
  console.log(chalk.green('Connected successfully'));
  
  // Send subscription message
  const subscriptionMsg = {
    op: 'subscribe',
    params: {
      mints: ['So11111111111111111111111111111111111111112'],
      event_types: ['trade'],
      kline_intervals: ['1m', '5m']
    }
  };
  
  console.log(chalk.yellow('\nSending subscription...'));
  console.log(chalk.gray(JSON.stringify(subscriptionMsg, null, 2)));
  
  ws.send(JSON.stringify(subscriptionMsg));
  results.subscription = true;
  console.log(chalk.green('Subscription sent'));
  
  // Wait a bit for messages, then close
  setTimeout(() => {
    console.log(chalk.blue('\nNo messages received (this is normal if no events are being published)'));
    ws.close();
  }, 3000);
});

// Message received
ws.on('message', (data) => {
  results.messageReceived = true;
  console.log(chalk.green('\nMessage received:'));
  
  try {
    const parsed = JSON.parse(data);
    console.log(chalk.gray(JSON.stringify(parsed, null, 2)));
  } catch (e) {
    console.log(chalk.gray(data.toString()));
  }
});

// Connection closed
ws.on('close', (code, reason) => {
  clearTimeout(testTimeout);
  console.log(chalk.yellow(`\nConnection closed (code: ${code}${reason ? ', reason: ' + reason : ''})`));
  printResults();
  process.exit(results.connection ? 0 : 1);
});

// Error handling
ws.on('error', (error) => {
  results.errors.push(error.message);
  console.log(chalk.red(`\nError: ${error.message}`));
  
  if (error.code === 'ECONNREFUSED') {
    console.log(chalk.red('   Make sure ws-pusher is running on ' + wsUrl));
  }
});

// Print test results
function printResults() {
  console.log(chalk.blue('\nTest Results:'));
  console.log(chalk.gray('─'.repeat(40)));
  
  console.log(`  Connection:     ${results.connection ? chalk.green('PASS') : chalk.red('FAIL')}`);
  console.log(`  Subscription:   ${results.subscription ? chalk.green('PASS') : chalk.gray('SKIP')}`);
  console.log(`  Message Recv:   ${results.messageReceived ? chalk.green('PASS') : chalk.gray('SKIP (no events)')}`);
  
  if (results.errors.length > 0) {
    console.log(chalk.red(`\n  Errors: ${results.errors.length}`));
    results.errors.forEach(err => console.log(chalk.red(`    - ${err}`)));
  }
  
  console.log(chalk.gray('─'.repeat(40)));
  console.log(`  Overall:        ${results.connection ? chalk.green('PASS') : chalk.red('FAIL')}`);
}

// Handle process termination
process.on('SIGINT', () => {
  console.log(chalk.yellow('\n\nTest interrupted'));
  ws.close();
  process.exit(1);
});
