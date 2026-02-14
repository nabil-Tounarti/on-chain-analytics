import React from 'react';
import type { ChainId } from '../types';

interface ChainSelectorProps {
  selectedChain: ChainId;
  onChainChange: (chain: ChainId) => void;
  loading?: boolean;
}

const ChainSelector: React.FC<ChainSelectorProps> = ({ 
  selectedChain, 
  onChainChange, 
  loading = false 
}) => {
  const chains: { value: ChainId; label: string; color: string }[] = [
    { value: 'ethereum', label: 'Ethereum', color: 'bg-blue-500' },
    { value: 'bsc', label: 'Binance Smart Chain', color: 'bg-yellow-500' },
  ];

  return (
    <div className="flex items-center space-x-4">
      <label htmlFor="chain-select" className="text-sm font-medium text-gray-700">
        Select Chain:
      </label>
      <div className="relative">
        <select
          id="chain-select"
          value={selectedChain}
          onChange={(e) => onChainChange(e.target.value as ChainId)}
          disabled={loading}
          className="appearance-none bg-white border border-gray-300 rounded-md py-2 pl-3 pr-10 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-blue-500 disabled:opacity-50 disabled:cursor-not-allowed"
        >
          {chains.map((chain) => (
            <option key={chain.value} value={chain.value}>
              {chain.label}
            </option>
          ))}
        </select>
        <div className="pointer-events-none absolute inset-y-0 right-0 flex items-center px-2 text-gray-700">
          <svg className="fill-current h-4 w-4" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20">
            <path d="M9.293 12.95l.707.707L15.657 8l-1.414-1.414L10 10.828 5.757 6.586 4.343 8z"/>
          </svg>
        </div>
      </div>
      {loading && (
        <div className="flex items-center space-x-2">
          <div className="animate-spin rounded-full h-4 w-4 border-b-2 border-blue-500"></div>
          <span className="text-sm text-gray-600">Loading...</span>
        </div>
      )}
    </div>
  );
};

export default ChainSelector;
