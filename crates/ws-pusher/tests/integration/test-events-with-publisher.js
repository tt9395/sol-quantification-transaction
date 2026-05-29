const WebSocket = require('ws');
const chalk = require('chalk');
const redis = require('redis');

// Configuration
const wsUrl = process.env.WS_URL || 'ws://localhost:12939/';
const REDIS_URL = process.env.REDIS_URL || 'redis://127.0.0.1:6379';
const TRADES_PUBSUB_CHANNEL = process.env.TRADES_PUBSUB_CHANNEL || '/tx_sub/trades/pubsub';

// Test configuration
const TEST_TIMEOUT = 30000; // 30 seconds total timeout
const PUBLISH_INTERVAL = 1000; // Publish events every 1 second
const TEST_MINT = 'MINTFORTEST1111111111111111111111111111111';

console.log(chalk.blue('🔧 WebSocket Trade Event Reception Test'));
console.log(chalk.gray(`WebSocket URL: ${wsUrl}`));
console.log(chalk.gray(`Redis URL: ${REDIS_URL}`));
console.log(chalk.gray(`Trades PubSub Channel: ${TRADES_PUBSUB_CHANNEL}`));
console.log(chalk.gray(`Test Mint: ${TEST_MINT}`));
console.log('');

// Test results
const results = {
  connection: false,
  subscription: false,
  publishedEvents: 0,
  receivedEvents: 0,
  events: []
};

// Create Redis client for publishing
const redisClient = redis.createClient({
  url: REDIS_URL
});

// Create test trade event
function createTestTradeEvent(index) {
  const timestamp = Date.now();
  const txTypes = ['Buy', 'Sell'];
  const txType = txTypes[index % 2];
  
  // The event needs to match the PumpFunTradeEvent structure exactly
  // Note: serde rename_all = "camelCase" is used, so we need camelCase for JSON
  return {
    base: {
      dex: 'PumpFun',
      signature: `test_sig_${timestamp}_${index}`,
      traderPublicKey: `test_trader_${index % 3}`,
      timestamp: timestamp,
      slot: 100000 + index,
      txType: txType.toLowerCase()
    },
    mint: TEST_MINT,
    tokenAmount: 100.5 + (index * 10),
    newTokenBalance: 1000.0 + (index * 100),
    bondingCurveKey: 'test_bonding_curve',
    vTokensInBondingCurve: 900000.0,
    vSolInBondingCurve: 30.0,
    marketCapSol: 1000.0 + (index * 0.5),
    realSolReserves: 29.0,
    realTokenReserves: 870000.0,
    feeRecipient: 'test_fee_recipient',
    feeBasisPoints: 100,
    feeAmount: 0.01,
    creator: 'test_creator',
    creatorFeeBasisPoints: 50,
    creatorFeeAmount: 0.005
  };
}


async function connectRedis() {
  console.log(chalk.yellow('📡 Connecting to Redis...'));
  
  redisClient.on('error', (err) => {
    console.log(chalk.red(`❌ Redis Client Error: ${err}`));
  });
  
  redisClient.on('connect', () => {
    console.log(chalk.green('✅ Connected to Redis'));
  });
  
  await redisClient.connect();
}

async function publishTestEvents() {
  let eventIndex = 0;
  
  const publishInterval = setInterval(async () => {
    try {
      // Publish trade event - wrapped in TokenEvent enum
      const tradeEvent = createTestTradeEvent(eventIndex);
      const txType = tradeEvent.base.txType.toLowerCase(); // Convert "Buy" to "buy"  
      const wrappedTradeEvent = {
        [txType]: tradeEvent
      };
      await redisClient.publish(TRADES_PUBSUB_CHANNEL, JSON.stringify(wrappedTradeEvent));
      results.publishedEvents++;
      console.log(chalk.cyan(`📤 Published trade event #${eventIndex + 1} (${tradeEvent.base.txType})`));
      
      eventIndex++;
    } catch (error) {
      console.log(chalk.red(`❌ Error publishing event: ${error.message}`));
    }
  }, PUBLISH_INTERVAL);
  
  return publishInterval;
}

async function runTest() {
  try {
    // Connect to Redis first
    await connectRedis();
    
    // Start publishing test events
    const publishInterval = await publishTestEvents();
    
    // Create WebSocket connection
    console.log(chalk.yellow('\n📡 Connecting to WebSocket...'));
    const ws = new WebSocket(wsUrl);
    
    // Set timeout for the entire test
    const testTimeout = setTimeout(() => {
      console.log(chalk.blue('\n⏱️  Test completed'));
      clearInterval(publishInterval);
      ws.close();
      redisClient.quit();
      printResults();
      process.exit(results.receivedEvents > 0 ? 0 : 1);
    }, TEST_TIMEOUT);
    
    // Connection opened
    ws.on('open', () => {
      results.connection = true;
      console.log(chalk.green('✅ WebSocket connected successfully'));
      
      // Subscribe to test mint
      const subscriptionMsg = {
        op: 'subscribe',
        params: {
          mints: [TEST_MINT],
          event_types: ['trade']
        }
      };
      
      console.log(chalk.yellow('\n📤 Sending subscription...'));
      console.log(chalk.gray(JSON.stringify(subscriptionMsg, null, 2)));
      
      ws.send(JSON.stringify(subscriptionMsg));
      results.subscription = true;
      console.log(chalk.green('✅ Subscription sent'));
      console.log(chalk.blue('\n⏳ Publishing and receiving events...'));
    });
    
    // Message received
    ws.on('message', (data) => {
      try {
        const event = JSON.parse(data);
        results.events.push(event);
        results.receivedEvents++;
        
        console.log(chalk.green(`\n📥 Event #${results.receivedEvents} received:`));
        
        // Display trade event details
        if (event.base) {
          // Trade event
          console.log(chalk.cyan(`  Type: Trade Event (${event.base.dex})`));
          console.log(chalk.gray(`  Tx Type: ${event.base.txType}`));
          console.log(chalk.gray(`  Signature: ${event.base.signature}`));
          console.log(chalk.gray(`  Token Amount: ${event.tokenAmount}`));
          console.log(chalk.gray(`  Market Cap (SOL): ${event.marketCapSol}`));
        }
        
      } catch (e) {
        console.log(chalk.red('\n📥 Invalid message received:'));
        console.log(chalk.gray(data.toString()));
      }
    });
    
    // Connection closed
    ws.on('close', (code, reason) => {
      clearTimeout(testTimeout);
      clearInterval(publishInterval);
      console.log(chalk.yellow(`\n🔌 WebSocket connection closed (code: ${code}${reason ? ', reason: ' + reason : ''})`));
    });
    
    // Error handling
    ws.on('error', (error) => {
      console.log(chalk.red(`\n❌ WebSocket Error: ${error.message}`));
      
      if (error.code === 'ECONNREFUSED') {
        console.log(chalk.red('   Make sure ws-pusher is running on ' + wsUrl));
      }
    });
    
  } catch (error) {
    console.log(chalk.red(`\n❌ Test Error: ${error.message}`));
    process.exit(1);
  }
}

// Print test results
function printResults() {
  console.log(chalk.blue('\n📊 Test Results:'));
  console.log(chalk.gray('─'.repeat(50)));
  
  console.log(`  WebSocket Connection:  ${results.connection ? chalk.green('✅ PASS') : chalk.red('❌ FAIL')}`);
  console.log(`  Subscription:          ${results.subscription ? chalk.green('✅ PASS') : chalk.gray('⏭️  SKIP')}`);
  console.log(`  Events Published:      ${chalk.cyan(results.publishedEvents)}`);
  console.log(`  Events Received:       ${results.receivedEvents > 0 ? chalk.green(`✅ ${results.receivedEvents}`) : chalk.red('❌ 0')}`);
  
  if (results.receivedEvents > 0) {
    console.log(chalk.green(`\n  Event Summary:`));
    const eventTypes = {};
    results.events.forEach(event => {
      let type = 'unknown';
      if (event.base) type = `trade-${event.base.txType}`;
      
      eventTypes[type] = (eventTypes[type] || 0) + 1;
    });
    
    Object.entries(eventTypes).forEach(([type, count]) => {
      console.log(chalk.gray(`    - ${type}: ${count}`));
    });
  }
  
  console.log(chalk.gray('─'.repeat(50)));
  console.log(`  Overall:               ${results.connection && results.receivedEvents > 0 ? chalk.green('✅ PASS') : chalk.red('❌ FAIL')}`);
  
  if (!results.connection) {
    console.log(chalk.red('\n  ⚠️  Could not connect to ws-pusher'));
  } else if (results.receivedEvents === 0) {
    console.log(chalk.yellow('\n  ⚠️  Connected but no events received'));
    console.log(chalk.yellow('  Check ws-pusher logs for Redis connection issues'));
  }
}

// Handle process termination
process.on('SIGINT', () => {
  console.log(chalk.yellow('\n\n⚠️  Test interrupted'));
  redisClient.quit();
  process.exit(1);
});

// Run the test
runTest();