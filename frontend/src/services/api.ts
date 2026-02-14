import type { TimeSeriesData, TopSenderData, ChainId } from '../types';

const API_BASE_URL = 'http://localhost:3001/api';

export const api = {
  // Get time series data for a specific chain
  async getTimeSeriesData(chainId: ChainId): Promise<TimeSeriesData[]> {
    const response = await fetch(`${API_BASE_URL}/timeseries/${chainId}`);
    if (!response.ok) {
      throw new Error(`Failed to fetch time series data: ${response.statusText}`);
    }
    const result = await response.json();
    return result.data;
  },

  // Get top senders data for a specific chain
  async getTopSendersData(chainId: ChainId): Promise<TopSenderData[]> {
    const response = await fetch(`${API_BASE_URL}/top-senders/${chainId}`);
    if (!response.ok) {
      throw new Error(`Failed to fetch top senders data: ${response.statusText}`);
    }
    const result = await response.json();
    return result.data;
  },

  // Get available chains
  async getChains(): Promise<{ chains: ChainId[] }> {
    const response = await fetch(`${API_BASE_URL}/chains`);
    if (!response.ok) {
      throw new Error(`Failed to fetch chains: ${response.statusText}`);
    }
    return response.json();
  },
};
