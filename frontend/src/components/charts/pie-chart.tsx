import React from 'react'
import {
  PieChart,
  Pie,
  Cell,
  ResponsiveContainer,
  Tooltip,
  Legend
} from 'recharts'
import { motion } from 'framer-motion'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { formatCurrency, formatAddress, formatPercentage } from '@/lib/utils'
import { SenderStats } from '@/types/api'

interface PieChartProps {
  data: SenderStats[]
  isLoading?: boolean
  className?: string
}

const COLORS = [
  '#3b82f6', // blue-500
  '#06b6d4', // cyan-500  
  '#10b981', // emerald-500
  '#8b5cf6', // violet-500
  '#f59e0b', // amber-500
  '#ef4444', // red-500
  '#ec4899', // pink-500
  '#6366f1', // indigo-500
]

const CustomTooltip = ({ active, payload }: any) => {
  if (active && payload && payload.length) {
    const data = payload[0].payload
    return (
      <motion.div
        initial={{ opacity: 0, scale: 0.9 }}
        animate={{ opacity: 1, scale: 1 }}
        className="bg-background border border-border rounded-lg p-4 shadow-lg max-w-xs"
      >
        <div className="space-y-2">
          <p className="font-medium text-sm break-all">
            {data.address}
          </p>
          <div className="space-y-1">
            <p className="text-primary font-semibold">
              {formatCurrency(data.volume)}
            </p>
            <p className="text-muted-foreground text-sm">
              {formatPercentage(data.percentage)} of total volume
            </p>
          </div>
        </div>
      </motion.div>
    )
  }
  return null
}

const CustomLabel = ({ cx, cy, midAngle, innerRadius, outerRadius, percent }: any) => {
  const RADIAN = Math.PI / 180
  const radius = innerRadius + (outerRadius - innerRadius) * 0.5
  const x = cx + radius * Math.cos(-midAngle * RADIAN)
  const y = cy + radius * Math.sin(-midAngle * RADIAN)

  if (percent < 0.05) return null // Don't show label for small slices

  return (
    <text
      x={x}
      y={y}
      fill="white"
      textAnchor={x > cx ? 'start' : 'end'}
      dominantBaseline="central"
      className="text-xs font-medium"
    >
      {`${(percent * 100).toFixed(0)}%`}
    </text>
  )
}

const CustomLegend = ({ payload }: any) => {
  return (
    <div className="flex flex-wrap gap-2 justify-center max-w-full">
      {payload.map((entry: any, index: number) => (
        <div
          key={index}
          className="flex items-center space-x-1 text-xs max-w-[120px] truncate"
          title={entry.value}
        >
          <div
            className="w-3 h-3 rounded-sm flex-shrink-0"
            style={{ backgroundColor: entry.color }}
          />
          <span className="truncate">
            {entry.value}
          </span>
        </div>
      ))}
    </div>
  )
}

export const TopSendersPieChart: React.FC<PieChartProps> = ({
  data,
  isLoading = false,
  className
}) => {
  const chartData = data.map((item, index) => ({
    ...item,
    name: formatAddress(item.address),
    color: COLORS[index % COLORS.length]
  }))

  if (isLoading) {
    return (
      <Card className={className}>
        <CardHeader>
          <CardTitle>Top USDT Senders</CardTitle>
          <CardDescription>Addresses with highest transfer volumes (90th percentile)</CardDescription>
        </CardHeader>
        <CardContent>
          <div className="h-[400px] flex items-center justify-center">
            <div className="text-center space-y-4">
              <div className="animate-pulse space-y-2">
                <div className="w-32 h-32 bg-muted rounded-full mx-auto"></div>
                <div className="h-4 bg-muted rounded w-3/4 mx-auto"></div>
                <div className="h-4 bg-muted rounded w-1/2 mx-auto"></div>
              </div>
              <p className="text-sm text-muted-foreground">Loading sender data...</p>
            </div>
          </div>
        </CardContent>
      </Card>
    )
  }

  if (!data || data.length === 0) {
    return (
      <Card className={className}>
        <CardHeader>
          <CardTitle>Top USDT Senders</CardTitle>
          <CardDescription>Addresses with highest transfer volumes (90th percentile)</CardDescription>
        </CardHeader>
        <CardContent>
          <div className="h-[400px] flex items-center justify-center">
            <p className="text-muted-foreground">No sender data available</p>
          </div>
        </CardContent>
      </Card>
    )
  }

  return (
    <motion.div
      initial={{ opacity: 0, y: 20 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.5, delay: 0.2 }}
      className={className}
    >
      <Card>
        <CardHeader>
          <CardTitle>Top USDT Senders</CardTitle>
          <CardDescription>
            Addresses with highest transfer volumes (90th percentile) - {data.length} addresses
          </CardDescription>
        </CardHeader>
        <CardContent>
          <div className="h-[400px]">
            <ResponsiveContainer width="100%" height="100%">
              <PieChart>
                <Pie
                  data={chartData}
                  cx="50%"
                  cy="50%"
                  labelLine={false}
                  label={CustomLabel}
                  outerRadius={120}
                  fill="#8884d8"
                  dataKey="volume"
                  animationBegin={0}
                  animationDuration={1000}
                >
                  {chartData.map((entry, index) => (
                    <Cell key={`cell-${index}`} fill={entry.color} />
                  ))}
                </Pie>
                <Tooltip content={<CustomTooltip />} />
                <Legend
                  content={<CustomLegend />}
                  verticalAlign="bottom"
                  height={60}
                />
              </PieChart>
            </ResponsiveContainer>
          </div>

          {/* Top Senders List */}
          <div className="mt-6 space-y-2">
            <h4 className="text-sm font-medium text-muted-foreground">Top Senders Details</h4>
            <div className="space-y-1 max-h-32 overflow-y-auto">
              {data.slice(0, 5).map((sender, index) => (
                <motion.div
                  key={sender.address}
                  initial={{ opacity: 0, x: -20 }}
                  animate={{ opacity: 1, x: 0 }}
                  transition={{ delay: 0.3 + index * 0.1 }}
                  className="flex items-center justify-between text-xs p-2 rounded bg-muted/50"
                >
                  <div className="flex items-center space-x-2">
                    <div
                      className="w-3 h-3 rounded-full"
                      style={{ backgroundColor: COLORS[index % COLORS.length] }}
                    />
                    <span className="font-mono">
                      {formatAddress(sender.address)}
                    </span>
                  </div>
                  <div className="text-right">
                    <div className="font-medium">
                      {formatCurrency(sender.volume)}
                    </div>
                    <div className="text-muted-foreground">
                      {formatPercentage(sender.percentage)}
                    </div>
                  </div>
                </motion.div>
              ))}
            </div>
          </div>
        </CardContent>
      </Card>
    </motion.div>
  )
}
