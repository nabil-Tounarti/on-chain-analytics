import React from 'react';
import { BarChart, Bar, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer } from 'recharts';
import type { TimeSeriesData } from '../types';

interface TimeSeriesChartProps {
  data: TimeSeriesData[];
  loading?: boolean;
}

const TimeSeriesChart: React.FC<TimeSeriesChartProps> = ({ data, loading }) => {
  // Format timestamp to readable time
  const formatTime = (timestamp: number) => {
    const date = new Date(timestamp * 1000);
    return date.toLocaleTimeString('en-US', {
      hour: '2-digit',
      minute: '2-digit',
      hour12: false
    });
  };

  // Format data for recharts
  const chartData = data.map(item => ({
    time: formatTime(item.timestamp),
    volume: parseFloat(item.volume),
    timestamp: item.timestamp,
  }));

  if (loading) {
    return (
      <div className="flex items-center justify-center h-96">
        <div className="text-lg text-gray-600">Loading time series data...</div>
      </div>
    );
  }

  if (chartData.length === 0) {
    return (
      <div className="flex items-center justify-center h-96">
        <div className="text-lg text-gray-600">No data available for the selected time range</div>
      </div>
    );
  }

  return (
    <div className="w-full">
      <h2 className="text-xl font-bold mb-4 text-gray-800">
        USDT Transfer Volume (30-minute intervals)
      </h2>
      <ResponsiveContainer width="100%" height={400}>
        <BarChart data={chartData} margin={{ top: 20, right: 30, left: 20, bottom: 5 }}>
          <CartesianGrid strokeDasharray="3 3" />
          <XAxis
            dataKey="time"
            angle={-45}
            textAnchor="end"
            height={80}
          />
          <YAxis
            label={{ value: 'Volume (USDT)', angle: -90, position: 'insideLeft' }}
          />
          <Tooltip
            formatter={(value: number | undefined) => [`${(value || 0).toLocaleString()} USDT`, 'Volume']}
            labelFormatter={(label) => `Time: ${label}`}
          />
          <Bar
            dataKey="volume"
            fill="#3b82f6"
            name="Volume (USDT)"
          />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
};

export default TimeSeriesChart;
