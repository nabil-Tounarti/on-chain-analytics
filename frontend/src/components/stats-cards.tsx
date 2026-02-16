import React from 'react'
import { motion } from 'framer-motion'
import { BarChart3, PieChart, Activity, Clock, DollarSign, Users } from 'lucide-react'
import { formatCurrency } from '@/lib/utils'
import { VolumeResponse } from '@/types/api'

interface StatsCardsProps {
  data: VolumeResponse | null
  isLoading?: boolean
  className?: string
}

interface StatCardProps {
  title: string
  value: string | number
  subtitle?: string
  icon: React.ReactNode
  isLoading?: boolean
  delay?: number
}

const StatCard: React.FC<StatCardProps> = ({ 
  title, 
  value, 
  subtitle, 
  icon, 
  isLoading = false,
  delay = 0 
}) => {
  return (
    <motion.div
      initial={{ opacity: 0, y: 20 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.5, delay }}
      className="bg-card rounded-lg border p-6 shadow-sm"
    >
      <div className="flex items-center justify-between">
        <div className="space-y-1">
          <p className="text-sm font-medium text-muted-foreground">{title}</p>
          {isLoading ? (
            <div className="space-y-2">
              <div className="h-6 bg-muted rounded w-24 animate-pulse"></div>
              {subtitle && <div className="h-4 bg-muted rounded w-16 animate-pulse"></div>}
            </div>
          ) : (
            <>
              <p className="text-2xl font-bold">{value}</p>
              {subtitle && <p className="text-xs text-muted-foreground">{subtitle}</p>}
            </>
          )}
        </div>
        <div className="text-muted-foreground">
          {icon}
        </div>
      </div>
    </motion.div>
  )
}

export const StatsCards: React.FC<StatsCardsProps> = ({ 
  data, 
  isLoading = false,
  className 
}) => {
  const formatProcessingTime = (ms: number) => {
    if (ms < 1000) return `${ms}ms`
    return `${(ms / 1000).toFixed(1)}s`
  }

  return (
    <div className={`grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-6 ${className}`}>
      <StatCard
        title="Total Volume"
        value={data ? formatCurrency(data.total_volume) : '$0'}
        subtitle="USDT transferred"
        icon={<DollarSign className="w-5 h-5" />}
        isLoading={isLoading}
        delay={0}
      />
      
      <StatCard
        title="Total Transactions"
        value={data ? data.total_logs.toLocaleString() : '0'}
        subtitle="Transfer events"
        icon={<Activity className="w-5 h-5" />}
        isLoading={isLoading}
        delay={0.1}
      />
      
      <StatCard
        title="Processing Time"
        value={data ? formatProcessingTime(data.processing_time_ms) : '0ms'}
        subtitle="Server response"
        icon={<Clock className="w-5 h-5" />}
        isLoading={isLoading}
        delay={0.2}
      />
      
      <StatCard
        title="Top Senders"
        value={data ? data.top_senders.length : 0}
        subtitle="Unique addresses"
        icon={<Users className="w-5 h-5" />}
        isLoading={isLoading}
        delay={0.3}
      />
    </div>
  )
}

interface LoadingScreenProps {
  progress: number
  message: string
}

export const LoadingScreen: React.FC<LoadingScreenProps> = ({ progress, message }) => {
  return (
    <motion.div
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className="min-h-[400px] flex items-center justify-center"
    >
      <div className="text-center space-y-8 max-w-md">
        <motion.div
          animate={{ rotate: 360 }}
          transition={{ duration: 2, repeat: Infinity, ease: "linear" }}
          className="w-16 h-16 border-4 border-primary border-t-transparent rounded-full mx-auto"
        />
        
        <div className="space-y-4">
          <h3 className="text-lg font-semibold">{message}</h3>
          
          <div className="space-y-2">
            <div className="flex justify-between text-sm text-muted-foreground">
              <span>Loading progress</span>
              <span>{Math.round(progress)}%</span>
            </div>
            <div className="w-full bg-secondary rounded-full h-2">
              <motion.div
                className="bg-primary h-2 rounded-full"
                initial={{ width: 0 }}
                animate={{ width: `${progress}%` }}
                transition={{ duration: 0.3 }}
              />
            </div>
          </div>
          
          <div className="text-xs text-muted-foreground space-y-1">
            <p>• Fetching blockchain data</p>
            <p>• Processing transfer events</p>
            <p>• Calculating aggregations</p>
          </div>
        </div>
      </div>
    </motion.div>
  )
}
