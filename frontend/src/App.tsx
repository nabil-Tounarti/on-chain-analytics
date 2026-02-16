import React, { useState } from 'react'
import { motion } from 'framer-motion'
import { ErrorBoundary } from '@/components/ui/error-boundary'
import { ChainSelector } from '@/components/chain-selector'
import { StatsCards, LoadingScreen } from '@/components/stats-cards'
import { TimeSeriesChart } from '@/components/charts/time-series-chart'
import { TopSendersPieChart } from '@/components/charts/pie-chart'
import { LandingPage } from '@/components/landing-page'
import { useVolumeData } from '@/hooks/use-volume-data'
import { Chain } from '@/types/api'

function App() {
  const [showLanding, setShowLanding] = useState(true)
  const [currentQuery, setCurrentQuery] = useState<any>(null)

  // Simple hook - no auto-fetch, no complex state
  const { data, loading, error, fetchData } = useVolumeData()

  // Show landing page initially
  if (showLanding) {
    return (
      <LandingPage
        onTimestampSelected={(query) => {
          setCurrentQuery(query)
          setShowLanding(false)
        }}
        fetchData={fetchData}
      />
    )
  }

  if (error.hasError) {
    return (
      <div className="min-h-screen bg-background">
        <ErrorBoundary>
          <div className="container mx-auto px-4 py-8">
            <div className="flex justify-center">
              <div className="text-center space-y-4">
                <h1 className="text-3xl font-bold text-destructive">Error Loading Data</h1>
                <p className="text-muted-foreground max-w-md">{error.message}</p>
                <div className="space-x-3">
                  <button
                    onClick={error.retry}
                    className="px-4 py-2 bg-primary text-primary-foreground rounded-md hover:bg-primary/90 transition-colors"
                  >
                    Retry
                  </button>
                  <button
                    onClick={() => setShowLanding(true)}
                    className="px-4 py-2 bg-muted text-muted-foreground rounded-md hover:bg-muted/80 transition-colors"
                  >
                    Change Time Range
                  </button>
                </div>
              </div>
            </div>
          </div>
        </ErrorBoundary>
      </div>
    )
  }

  return (
    <ErrorBoundary>
      <div className="min-h-screen bg-background">
        {/* Header */}
        <motion.header
          initial={{ opacity: 0, y: -20 }}
          animate={{ opacity: 1, y: 0 }}
          className="border-b bg-background/95 backdrop-blur supports-[backdrop-filter]:bg-background/60 sticky top-0 z-50"
        >
          <div className="container mx-auto px-4 py-6">
            <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between space-y-4 sm:space-y-0">
              <div>
                <h1 className="text-3xl font-bold tracking-tight">USDT Analytics</h1>
                <p className="text-muted-foreground">
                  Real-time blockchain transfer analysis for Ethereum and BSC
                </p>
              </div>

              <div className="flex items-center space-x-4">
                <button
                  onClick={() => setShowLanding(true)}
                  className="px-3 py-1 text-sm bg-muted text-muted-foreground rounded-md hover:bg-muted/80 transition-colors"
                >
                  Change Time Range
                </button>
                <ChainSelector
                  selectedChain={currentQuery?.chain || 'ethereum'}
                  onChainChange={(chain) => {
                    if (currentQuery) {
                      const newQuery = { ...currentQuery, chain }
                      setCurrentQuery(newQuery)
                      fetchData(newQuery)
                    }
                  }}
                  isLoading={loading.isLoading}
                />
              </div>
            </div>
          </div>
        </motion.header>

        {/* Main Content */}
        <main className="container mx-auto px-4 py-8">
          {loading.isLoading ? (
            <LoadingScreen
              progress={loading.progress}
              message={loading.message}
            />
          ) : (
            <motion.div
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              transition={{ duration: 0.5 }}
              className="space-y-8"
            >
              {/* Stats Cards */}
              <StatsCards data={data} isLoading={loading.isLoading} />

              {/* Charts Grid */}
              <div className="grid grid-cols-1 xl:grid-cols-2 gap-8">
                {/* Time Series Chart */}
                <div className="xl:col-span-2">
                  <TimeSeriesChart
                    data={data?.time_series || []}
                    isLoading={loading.isLoading}
                  />
                </div>

                {/* Pie Chart */}
                <TopSendersPieChart
                  data={data?.top_senders || []}
                  isLoading={loading.isLoading}
                />

                {/* Additional Info Card */}
                <motion.div
                  initial={{ opacity: 0, y: 20 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ duration: 0.6, delay: 0.2 }}
                  className="bg-card rounded-lg border p-6"
                >
                  <h3 className="text-lg font-semibold mb-4">Analysis Details</h3>
                  <div className="space-y-2 text-sm">
                    <div className="flex justify-between">
                      <span className="text-muted-foreground">Time Range:</span>
                      <span>{currentQuery?.start_time} to {currentQuery?.end_time}</span>
                    </div>
                    <div className="flex justify-between">
                      <span className="text-muted-foreground">Chain:</span>
                      <span className="capitalize">{currentQuery?.chain}</span>
                    </div>
                    <div className="flex justify-between">
                      <span className="text-muted-foreground">Interval:</span>
                      <span>{currentQuery?.interval}s</span>
                    </div>
                  </div>
                </motion.div>
              </div>
            </motion.div>
          )}
        </main>
      </div>
    </ErrorBoundary>
  )
}

export default App
