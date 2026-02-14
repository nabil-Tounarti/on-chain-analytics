export interface TimeSeriesData {
  timestamp: number;
  volume: string;
}

export interface TopSenderData {
  address: string;
  volume: string;
  percentage: number;
}

export interface ChainInfo {
  ethereum: {
    chain: any;
    rpcUrl: string;
    usdtAddress: string;
  };
  bsc: {
    chain: any;
    rpcUrl: string;
    usdtAddress: string;
  };
}

export type ChainId = 'ethereum' | 'bsc';
