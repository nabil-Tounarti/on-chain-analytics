import { useState, useCallback } from 'react'
import { VolumeQuery, VolumeResponse, LoadingState, ErrorState } from '@/types/api'

const API_BASE_URL = import.meta.env.VITE_API_URL || 'http://localhost:3000'

export function useVolumeData() {
  const [data, setData] = useState<VolumeResponse | null>(null)
  const [loading, setLoading] = useState<LoadingState>({
    isLoading: false,
    progress: 0,
    message: ''
  })
  const [error, setError] = useState<ErrorState>({
    hasError: false,
    message: '',
    retry: () => { }
  })

  const fetchData = useCallback(async (query: VolumeQuery) => {
    setLoading({
      isLoading: true,
      progress: 0,
      message: 'Initializing data fetch...'
    })

    setError({
      hasError: false,
      message: '',
      retry: () => fetchData(query)
    })

    try {
      const params = new URLSearchParams({
        start_time: query.start_time.toString(),
        end_time: query.end_time.toString(),
        chain: query.chain,
        interval: query.interval.toString(),
        percentile: query.percentile.toString()
      })

      const response = await fetch(`${API_BASE_URL}/api/stats?${params}`)
      
      if (!response.ok) {
        throw new Error(`HTTP error! status: ${response.status}`)
      }

      const result: VolumeResponse = await response.json()
      
      setData(result)
      setLoading({
        isLoading: false,
        progress: 100,
        message: 'Data loaded successfully!'
      })

      setTimeout(() => {
        setLoading(prev => ({ ...prev, message: '' }))
      }, 1000)

    } catch (err) {
      const errorMessage = err instanceof Error ? err.message : 'Failed to fetch data'
      
      setError({
        hasError: true,
        message: errorMessage,
        retry: () => fetchData(query)
      })

      setLoading({
        isLoading: false,
        progress: 0,
        message: ''
      })

      console.error('Fetch error:', err)
    }
  }, [])

  return {
    data,
    loading,
    error,
    fetchData
  }
}
