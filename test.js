import { ethers } from "ethers";

const provider = new ethers.JsonRpcProvider("https://mainnet.infura.io/v3/beac65db41a7469f99f1a47c2d493e2f");

const USDT_ADDRESS = "0xdac17f958d2ee523a2206206994597c13d831ec7";
const TRANSFER_EVENT_SIG = ethers.id("Transfer(address,address,uint256)");
const START_TIMESTAMP = 1763337600;
const END_TIMESTAMP = 1763424000;
const INTERVAL = 30 * 60; 

async function fetchLogsRecursive(address, eventSig, fromBlock, toBlock) {
    try {
        const logs = await provider.getLogs({ address, fromBlock, toBlock, topics: [eventSig] });
        process.stdout.write(`.`); // Simple progress indicator
        return logs;
    } catch (err) {
        const mid = Math.floor((fromBlock + toBlock) / 2);
        if (fromBlock === mid) return [];
        const left = await fetchLogsRecursive(address, eventSig, fromBlock, mid);
        const right = await fetchLogsRecursive(address, eventSig, mid + 1, toBlock);
        return left.concat(right);
    }
}

async function main() {
    console.log("🚀 Starting Data Fetch...");

    // 1. Get Block Range (Using the numbers from your successful log)
    const startBlock = 23815180;
    const endBlock = 23822303;

    // 2. Fetch Logs
    console.log(`Fetching logs from block ${startBlock} to ${endBlock}...`);
    const logs = await fetchLogsRecursive(USDT_ADDRESS, TRANSFER_EVENT_SIG, startBlock, endBlock);
    console.log(`\n✅ Total Logs Found: ${logs.length}`);

    // 3. Map unique blocks to timestamps (The Speed Fix)
    // We only need timestamps for blocks that actually had transfers
    const uniqueBlocks = [...new Set(logs.map(l => l.blockNumber))];
    console.log(`Fetching timestamps for ${uniqueBlocks.length} unique blocks...`);
    
    const blockMap = new Map();
    const batchSize = 50; 
    
    for (let i = 0; i < uniqueBlocks.length; i += batchSize) {
        const batch = uniqueBlocks.slice(i, i + batchSize);
        const results = await Promise.all(batch.map(bn => provider.getBlock(bn)));
        results.forEach(b => { if(b) blockMap.set(b.number, b.timestamp); });
        process.stdout.write(`\rProgress: ${Math.round((i / uniqueBlocks.length) * 100)}%`);
    }

    // 4. Aggregate Data
    console.log("\n📊 Aggregating statistics...");
    const timeSeries = {};
    const senders = {};

    for (const log of logs) {
        const timestamp = blockMap.get(log.blockNumber);
        if (!timestamp) continue;

        const intervalStart = Math.floor((timestamp - START_TIMESTAMP) / INTERVAL) * INTERVAL + START_TIMESTAMP;
        const value = parseFloat(ethers.formatUnits(log.data, 6));
        const sender = "0x" + log.topics[1].slice(26);

        timeSeries[intervalStart] = (timeSeries[intervalStart] || 0) + value;
        senders[sender] = (senders[sender] || 0) + value;
    }

    // 5. Final Output
    const sortedTimeSeries = Object.keys(timeSeries)
        .sort((a, b) => a - b)
        .map(ts => ({ time: new Date(ts * 1000).toISOString(), volume: timeSeries[ts] }));

    console.log("=== TIME SERIES SAMPLE ===");
    console.table(sortedTimeSeries);

    const topSenders = Object.entries(senders)
        .sort((a, b) => b[1] - a[1])
        .slice(0, 10);

    console.log("=== TOP 10 SENDERS ===");
    console.table(topSenders);
}

main().catch(err => {
    console.error("❌ Fatal Error:", err);
    process.exit(1);
});
