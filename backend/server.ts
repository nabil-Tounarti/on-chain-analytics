import express from 'express';
import cors from 'cors';
import { createPublicClient, http, parseAbi, decodeEventLog } from 'viem';
import { mainnet, bsc } from 'viem/chains';

const app = express();
app.use(cors());
app.use(express.json());

// Chain configurations
const CHAINS = {
  ethereum: {
    chain: mainnet,
    rpcUrl: 'https://mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f',
    usdtAddress: '0xdac17f958d2ee523a2206206994597c13d831ec7' as const,
  },
  bsc: {
    chain: bsc,
    rpcUrl: 'https://bsc-mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f',
    usdtAddress: '0x55d398326f99059ff775485246999027b3197955' as const,
  },
};

// USDT Transfer event ABI
const transferEventAbi = parseAbi([
  'event Transfer(address indexed from, address indexed to, uint256 value)'
]);

const transferEvent = transferEventAbi[0];

// Create public clients for each chain
const clients = {
  ethereum: createPublicClient({
    chain: CHAINS.ethereum.chain,
    transport: http(CHAINS.ethereum.rpcUrl),
  }),
  bsc: createPublicClient({
    chain: CHAINS.bsc.chain,
    transport: http(CHAINS.bsc.rpcUrl),
  }),
};

// Time range: Recent 24-hour period for testing
const START_TIME = BigInt(Math.floor((Date.now() - 24 * 60 * 60 * 1000) / 1000)); // 24 hours ago
const END_TIME = BigInt(Math.floor(Date.now() / 1000)); // now

interface TransferData {
  from: string;
  to: string;
  value: bigint;
  timestamp: number;
  blockNumber: bigint;
}

interface TimeSeriesData {
  timestamp: number;
  volume: string;
}

interface TopSenderData {
  address: string;
  volume: string;
  percentage: number;
}

// Fetch USDT transfers for a given chain
async function fetchUSDTTransfers(chainId: keyof typeof CHAINS): Promise<TransferData[]> {
  const client = clients[chainId];
  const usdtAddress = CHAINS[chainId].usdtAddress;

  try {
    // For demo purposes, let's create some sample data
    // In production, you would fetch real blockchain data
    const now = Math.floor(Date.now() / 1000);
    const sampleTransfers: TransferData[] = [];

    // Generate sample transfers for the last 24 hours
    for (let i = 0; i < 100; i++) {
      const timestamp = now - (24 * 60 * 60) + Math.floor(Math.random() * 24 * 60 * 60);
      sampleTransfers.push({
        from: `0x${Math.random().toString(16).substr(2, 8)}${Math.random().toString(16).substr(2, 8)}`,
        to: `0x${Math.random().toString(16).substr(2, 8)}${Math.random().toString(16).substr(2, 8)}`,
        value: BigInt(Math.floor(Math.random() * 1000000 * 1e6)), // Random USDT amount (up to 1M USDT)
        timestamp,
        blockNumber: BigInt(Math.floor(Math.random() * 1000000)),
      });
    }

    return sampleTransfers;

    /* Real blockchain data fetching (commented out for demo)
    // Get recent blocks for the last 24 hours
    const latestBlock = await client.getBlock({ blockTag: 'latest' });
    const latestBlockNumber = latestBlock.number;

    // Estimate blocks for 24 hours (Ethereum: ~12s per block, BSC: ~3s per block)
    const blocksPerDay = chainId === 'ethereum' ? 7200n : 28800n; // 24*60*60 / blockTime
    const startBlock = latestBlockNumber - blocksPerDay;

    // Split into smaller chunks to avoid RPC limits
    const chunkSize = 1000n; // Much smaller chunk size
    const transfers: TransferData[] = [];

    for (let fromBlock = startBlock; fromBlock < latestBlockNumber; fromBlock += chunkSize) {
      const toBlock = fromBlock + chunkSize > latestBlockNumber ? latestBlockNumber : fromBlock + chunkSize;

      try {
        // Get Transfer events for this chunk
        const logs = await client.getLogs({
          address: usdtAddress,
          event: transferEvent,
        });

        for (const log of logs) {
          try {
            // Decode the log to get event arguments
            const decodedLog = decodeEventLog({
              abi: transferEventAbi,
              data: log.data,
              topics: log.topics,
            });

            if (decodedLog.args) {
              // Get block timestamp for this transfer
              const block = await client.getBlock({ blockNumber: log.blockNumber });
              const timestamp = Number(block.timestamp);

              // Only include transfers within our time range
              if (timestamp >= Number(START_TIME) && timestamp < Number(END_TIME)) {
                transfers.push({
                  from: decodedLog.args.from as string,
                  to: decodedLog.args.to as string,
                  value: decodedLog.args.value as bigint,
                  timestamp,
                  blockNumber: log.blockNumber,
                });
              }
            }
          } catch (error) {
            console.error('Error decoding log:', error);
          }
        }
      } catch (chunkError) {
        console.error(`Error fetching chunk ${fromBlock}-${toBlock}:`, chunkError);
        // Continue with next chunk
      }
    }

    return transfers;
    */
  } catch (error) {
    console.error(`Error fetching transfers for ${chainId}:`, error);
    return [];
  }
}

// Aggregate transfer data into 30-minute periods
function aggregateTimeSeriesData(transfers: TransferData[]): TimeSeriesData[] {
  const timeSlots = new Map<number, bigint>();

  transfers.forEach(transfer => {
    // Round down to nearest 30-minute interval (1800 seconds)
    const timeSlot = Math.floor(transfer.timestamp / 1800) * 1800;
    const currentVolume = timeSlots.get(timeSlot) || 0n;
    timeSlots.set(timeSlot, currentVolume + transfer.value);
  });

  // Convert to sorted array and format values
  return Array.from(timeSlots.entries())
    .sort((a, b) => a[0] - b[0])
    .map(([timestamp, volume]) => ({
      timestamp,
      volume: (Number(volume) / 1e6).toString(), // Convert from wei (6 decimals for USDT)
    }));
}

// Calculate top senders data
function calculateTopSenders(transfers: TransferData[]): TopSenderData[] {
  const senderVolumes = new Map<string, bigint>();

  // Calculate total volume per sender
  transfers.forEach(transfer => {
    const currentVolume = senderVolumes.get(transfer.from) || 0n;
    senderVolumes.set(transfer.from, currentVolume + transfer.value);
  });

  // Calculate total volume
  const totalVolume = Array.from(senderVolumes.values()).reduce((sum, volume) => sum + volume, 0n);

  // Sort senders by volume (descending)
  const sortedSenders = Array.from(senderVolumes.entries())
    .sort((a, b) => Number(b[1] - a[1]))
    .map(([address, volume]) => ({
      address,
      volume: (Number(volume) / 1e6).toString(), // Convert from wei
      percentage: Number((volume * 10000n) / totalVolume) / 100, // Percentage with 2 decimal places
    }));

  // Find top senders that account for 90th percentile
  let cumulativePercentage = 0;
  const topSenders: TopSenderData[] = [];

  for (const sender of sortedSenders) {
    if (cumulativePercentage < 90) {
      topSenders.push(sender);
      cumulativePercentage += sender.percentage;
    } else {
      break;
    }
  }

  // Add "Others" if needed
  if (cumulativePercentage < 90 && sortedSenders.length > topSenders.length) {
    const othersVolume = sortedSenders
      .slice(topSenders.length)
      .reduce((sum, sender) => sum + parseFloat(sender.volume), 0);

    topSenders.push({
      address: 'Others',
      volume: othersVolume.toString(),
      percentage: 100 - cumulativePercentage,
    });
  }

  return topSenders;
}

// API Routes
app.get('/api/transfers/:chainId', async (req, res) => {
  try {
    const { chainId } = req.params;

    if (!CHAINS[chainId as keyof typeof CHAINS]) {
      return res.status(400).json({ error: 'Invalid chain ID' });
    }

    const transfers = await fetchUSDTTransfers(chainId as keyof typeof CHAINS);
    res.json({ transfers });
  } catch (error) {
    console.error('Error fetching transfers:', error);
    res.status(500).json({ error: 'Failed to fetch transfers' });
  }
});

app.get('/api/timeseries/:chainId', async (req, res) => {
  try {
    const { chainId } = req.params;

    if (!CHAINS[chainId as keyof typeof CHAINS]) {
      return res.status(400).json({ error: 'Invalid chain ID' });
    }

    const transfers = await fetchUSDTTransfers(chainId as keyof typeof CHAINS);
    const timeSeriesData = aggregateTimeSeriesData(transfers);
    res.json({ data: timeSeriesData });
  } catch (error) {
    console.error('Error fetching time series data:', error);
    res.status(500).json({ error: 'Failed to fetch time series data' });
  }
});

app.get('/api/top-senders/:chainId', async (req, res) => {
  try {
    const { chainId } = req.params;

    if (!CHAINS[chainId as keyof typeof CHAINS]) {
      return res.status(400).json({ error: 'Invalid chain ID' });
    }

    const transfers = await fetchUSDTTransfers(chainId as keyof typeof CHAINS);
    const topSendersData = calculateTopSenders(transfers);
    res.json({ data: topSendersData });
  } catch (error) {
    console.error('Error fetching top senders data:', error);
    res.status(500).json({ error: 'Failed to fetch top senders data' });
  }
});

app.get('/api/chains', (_, res) => {
  res.json({
    chains: Object.keys(CHAINS),
    chainInfo: CHAINS
  });
});

app.get('/', (_, res) => {
  res.json({ status: 'Server is running' });
});

app.listen(3001, () => console.log('Node running at http://localhost:3001'));
