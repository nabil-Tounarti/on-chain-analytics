export interface TimeSlot {
  timestamp: number
  volume: number
}

export interface SenderStats {
  address: string
  volume: number
  percentage: number
}

export interface VolumeResponse {
  time_series: TimeSlot[]
  top_senders: SenderStats[]
  processing_time_ms: number
  total_logs: number
  total_volume: number
}

export interface VolumeQuery {
  start_time: number
  end_time: number
  chain: 'ethereum' | 'bsc'
  interval?: number
  percentile?: number
}

export type Chain = 'ethereum' | 'bsc'

export interface LoadingState {
  isLoading: boolean
  progress: number
  message: string
}

export interface ErrorState {
  hasError: boolean
  message: string
  retry: () => void
}
