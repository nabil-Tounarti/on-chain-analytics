import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import ChainSelector from './components/ChainSelector';
import TimeSeriesChart from './components/TimeSeriesChart';
import TopSendersChart from './components/TopSendersChart';
import { api } from './services/api';
import type { ChainId, TimeSeriesData, TopSenderData } from './types';

function App() {
  const [selectedChain, setSelectedChain] = useState<ChainId>('ethereum');

  // Fetch time series data
  const {
    data: timeSeriesData = [],
    isLoading: timeSeriesLoading,
    error: timeSeriesError,
    refetch: refetchTimeSeries
  } = useQuery<TimeSeriesData[]>({
    queryKey: ['timeSeries', selectedChain],
    queryFn: () => api.getTimeSeriesData(selectedChain),
    staleTime: 5 * 60 * 1000, // 5 minutes
  });

  // Fetch top senders data
  const {
    data: topSendersData = [],
    isLoading: topSendersLoading,
    error: topSendersError,
    refetch: refetchTopSenders
  } = useQuery<TopSenderData[]>({
    queryKey: ['topSenders', selectedChain],
    queryFn: () => api.getTopSendersData(selectedChain),
    staleTime: 5 * 60 * 1000, // 5 minutes
  });

  const handleChainChange = (chain: ChainId) => {
    setSelectedChain(chain);
  };

  const isLoading = timeSeriesLoading || topSendersLoading;
  const hasError = timeSeriesError || topSendersError;

  return (
    <div className="min-h-screen bg-gray-50">
      <div className="container mx-auto px-4 py-8">
        <header className="mb-8">
          <h1 className="text-3xl font-bold text-gray-900 mb-2">
            USDT Transfer Analytics
          </h1>
          <p className="text-gray-600">
            Real-time analytics for USDT transfers on Ethereum and Binance Smart Chain
          </p>
        </header>

        <div className="mb-8">
          <ChainSelector
            selectedChain={selectedChain}
            onChainChange={handleChainChange}
            loading={isLoading}
          />
        </div>

        {hasError && (
          <div className="mb-6 p-4 bg-red-100 border border-red-400 text-red-700 rounded">
            <p className="font-semibold">Error loading data</p>
            <p className="text-sm">
              {timeSeriesError?.message || topSendersError?.message || 'Unknown error occurred'}
            </p>
            <button
              onClick={() => {
                refetchTimeSeries();
                refetchTopSenders();
              }}
              className="mt-2 px-4 py-2 bg-red-500 text-white rounded hover:bg-red-600"
            >
              Retry
            </button>
          </div>
        )}

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-8">
          <div className="bg-white p-6 rounded-lg shadow-md">
            <TimeSeriesChart data={timeSeriesData} loading={timeSeriesLoading} />
          </div>

          <div className="bg-white p-6 rounded-lg shadow-md">
            <TopSendersChart data={topSendersData} loading={topSendersLoading} />
          </div>
        </div>

        <div className="mt-8 text-center text-sm text-gray-500">
          <p>
            Data for November 17th, 2024 (UTC) |
            Chain: <span className="font-semibold">{selectedChain === 'ethereum' ? 'Ethereum' : 'Binance Smart Chain'}</span>
          </p>
        </div>
      </div>
    </div>
  );
}

export default App;
