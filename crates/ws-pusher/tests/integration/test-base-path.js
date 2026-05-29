const WebSocket = require('ws');
const chalk = require('chalk');

// Simple WebSocket connection test
// Note: This test requires the ws-pusher service to be running locally
// Start with: cargo run -p ws-pusher -- -c crates/ws-pusher/config/config.local.yml

const wsUrl = process.env.WS_URL || 'ws://localhost:12939/';

console.log(chalk.blue('WebSocket Connection Test'));
console.log(chalk.gray(`WebSocket URL: ${wsUrl}`));
console.log('');

function runTest() {
  console.log(chalk.yellow('Testing direct WebSocket connection...'));
  
  const ws = new WebSocket(wsUrl);
  let connected = false;
  
  const timeout = setTimeout(() => {
    if (!connected) {
      ws.close();
      console.log(chalk.red('Connection timeout'));
      process.exit(1);
    }
  }, 3000);
  
  ws.on('open', () => {
    connected = true;
    clearTimeout(timeout);
    console.log(chalk.green('WebSocket connected'));
    
    // Send a test subscription message
    ws.send(JSON.stringify({
      op: 'subscribe',
      params: {
        mints: ['TestMint'],
        event_types: ['trade']
      }
    }));
    
    setTimeout(() => {
      ws.close();
      console.log(chalk.blue('Test completed'));
      process.exit(0);
    }, 500);
  });
  
  ws.on('error', (error) => {
    clearTimeout(timeout);
    console.log(chalk.red(`Connection failed: ${error.message}`));
    process.exit(1);
  });
}

// Handle cleanup
process.on('SIGINT', () => {
  console.log(chalk.yellow('\n\nTest interrupted'));
  process.exit(1);
});

runTest();
