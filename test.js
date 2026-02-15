import { ethers } from "ethers";

// 1. Force 'staticNetwork' to stop Ethers from asking "what chain is this?" every time
const provider = new ethers.JsonRpcProvider(
  "https://ethereum-rpc.publicnode.com",
  { name: "mainnet", chainId: 1 },
  { batchMaxCount: 100, staticNetwork: true }
);

const USDT_ADDRESS = "0xdac17f958d2ee523a2206206994597c13d831ec7";
const TRANSFER_SIG = ethers.id("Transfer(address,address,uint256)");
const START_TIMESTAMP = 1763337600;
const INTERVAL = 30 * 60;

// Limit how many network requests run at the same time (The Sweet Spot)
const MAX_CONCURRENCY = 8;

async function main() {
  const startBlock = 21000000;
  const endBlock = 21005000;
  const CHUNK_SIZE = 1000;

  console.time("⏱️ Total Execution Time");
  console.log("🚀 Launching Parallel Fetchers...");

  // Generate the block ranges first
  const ranges = [];
  for (let i = startBlock; i <= endBlock; i += CHUNK_SIZE) {
    ranges.push({ from: i, to: Math.min(i + CHUNK_SIZE - 1, endBlock) });
  }

  // 2. Parallel Fetching with Concurrency Limit
  let allLogs = [];
  const results = [];

  // This utility runs functions in parallel but limits the number of active ones
  for (let i = 0; i < ranges.length; i += MAX_CONCURRENCY) {
    const batch = ranges.slice(i, i + MAX_CONCURRENCY).map(range =>
      provider.getLogs({
        address: USDT_ADDRESS,
        topics: [TRANSFER_SIG],
        fromBlock: range.from,
        toBlock: range.to
      })
    );
    const chunkResults = await Promise.all(batch);
    allLogs = allLogs.concat(...chunkResults);
    process.stdout.write(`\rProgress: ${Math.round((i / ranges.length) * 100)}% | Logs: ${allLogs.length}`);
  }

  console.log(`\n✅ Fetched ${allLogs.length} logs.`);

  // 3. Fast Interpolation (Fetch start and end block only)
  const [bStart, bEnd] = await Promise.all([
    provider.getBlock(startBlock),
    provider.getBlock(endBlock)
  ]);
  const timeMult = (bEnd.timestamp - bStart.timestamp) / (endBlock - startBlock);

  // 4. Ultra-Fast Aggregation
  const timeSeries = {};
  const senders = {};
  const divisor = 1_000_000; // USDT decimals = 6

  for (const log of allLogs) {
    const estTs = Math.floor(bStart.timestamp + (log.blockNumber - startBlock) * timeMult);
    const slot = Math.floor((estTs - START_TIMESTAMP) / INTERVAL) * INTERVAL + START_TIMESTAMP;

    // Using BigInt(log.data) is faster than formatUnits in high-volume loops
    const value = Number(BigInt(log.data)) / divisor;
    const sender = "0x" + log.topics[1].slice(26);

    timeSeries[slot] = (timeSeries[slot] || 0) + value;
    senders[sender] = (senders[sender] || 0) + value;
  }

  // 5. Output
  console.table(Object.entries(timeSeries).slice(0, 5).map(([t, v]) => ({
    time: new Date(parseInt(t) * 1000).toISOString(),
    vol: Math.round(v)
  })));

  console.timeEnd("⏱️ Total Execution Time");
}

main().catch(console.error);
