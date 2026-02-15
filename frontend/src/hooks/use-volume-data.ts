import { useState, useEffect, useCallback } from 'react'
import { VolumeQuery, VolumeResponse, LoadingState, ErrorState, Chain } from '@/types/api'

const API_BASE_URL = import.meta.env.VITE_API_URL || 'http://localhost:3000'

const DEFAULT_QUERY: VolumeQuery = {
  start_time: 1730000000, // October 27, 2024 (fast demo)
  end_time: 1730100000,   // October 28, 2024
  chain: 'ethereum',
  interval: 1800,         // 30 minutes
  percentile: 0.9         // 90th percentile
}

export function useVolumeData(initialQuery: Partial<VolumeQuery> = {}) {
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
  const [query, setQuery] = useState<VolumeQuery>({ ...DEFAULT_QUERY, ...initialQuery })

  const fetchData = useCallback(async (customQuery?: VolumeQuery) => {
    const finalQuery = customQuery || query

    setLoading({
      isLoading: true,
      progress: 0,
      message: 'Initializing data fetch...'
    })

    setError({
      hasError: false,
      message: '',
      retry: () => fetchData(finalQuery)
    })

    try {
      // Simulate progress updates for better UX during the ~25 second wait
      const progressSteps = [
        { progress: 10, message: 'Connecting to blockchain...' },
        { progress: 30, message: 'Finding block range for timestamps...' },
        { progress: 60, message: 'Fetching transfer events...' },
        { progress: 85, message: 'Processing 137K+ transactions...' },
        { progress: 95, message: 'Calculating volume aggregations...' },
        { progress: 99, message: 'Finalizing results...' }
      ]

      let currentStep = 0
      const progressInterval = setInterval(() => {
        if (currentStep < progressSteps.length) {
          const step = progressSteps[currentStep]
          setLoading(prev => ({
            ...prev,
            progress: step.progress,
            message: step.message
          }))
          currentStep++
        }
      }, 4000) // Update every 4 seconds for ~25 second total

      const params = new URLSearchParams({
        start_time: finalQuery.start_time.toString(),
        end_time: finalQuery.end_time.toString(),
        chain: finalQuery.chain,
        interval: finalQuery.interval?.toString() || '1800',
        percentile: finalQuery.percentile?.toString() || '0.9'
      })

      const response = await fetch(`${API_BASE_URL}/api/stats?${params}`, {
        method: 'GET',
        headers: {
          'Content-Type': 'application/json',
        },
      })

      clearInterval(progressInterval)

      if (!response.ok) {
        throw new Error(`HTTP error! status: ${response.status}`)
      }

      const result: VolumeResponse = await response.json()

      setLoading({
        isLoading: true,
        progress: 100,
        message: 'Loading complete!'
      })

      // Small delay to show 100% completion
      setTimeout(() => {
        setData(result)
        setLoading({
          isLoading: false,
          progress: 0,
          message: ''
        })
      }, 500)

    } catch (err) {
      setLoading({
        isLoading: false,
        progress: 0,
        message: ''
      })

      const errorMessage = err instanceof Error ? err.message : 'An unknown error occurred'

      setError({
        hasError: true,
        message: errorMessage,
        retry: () => fetchData(finalQuery)
      })
    }
  }, [query])

  const updateQuery = useCallback((newQuery: Partial<VolumeQuery>) => {
    setQuery(prev => ({ ...prev, ...newQuery }))
  }, [])

  const refetch = useCallback(() => {
    fetchData()
  }, [fetchData])

  const changeChain = useCallback((chain: Chain) => {
    updateQuery({ chain })
  }, [updateQuery])

  useEffect(() => {
    fetchData()
  }, []) // Only fetch on initial mount

  useEffect(() => {
    if (query.chain) {
      fetchData(query)
    }
  }, [query.chain]) // Refetch when chain changes

  return {
    data,
    loading,
    error,
    query,
    updateQuery,
    refetch,
    changeChain,
    isLoading: loading.isLoading
  }
}
