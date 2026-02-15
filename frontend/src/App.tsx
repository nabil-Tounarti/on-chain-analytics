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
  const {
    data,
    loading,
    error,
    query,
    changeChain,
    isLoading,
    updateQuery
  } = useVolumeData()

  // Show landing page if no timestamp has been selected yet
  if (showLanding) {
    return <LandingPage onTimestampSelected={() => setShowLanding(false)} />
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
                    Try Again
                  </button>
                  <button
                    onClick={() => setShowLanding(true)}
                    className="px-4 py-2 bg-muted text-muted-foreground rounded-md hover:bg-muted/80 transition-colors"
                  >
                    Back to Selection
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
                  selectedChain={query.chain}
                  onChainChange={changeChain}
                  isLoading={isLoading}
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
              <StatsCards data={data} isLoading={isLoading} />

              {/* Charts Grid */}
              <div className="grid grid-cols-1 xl:grid-cols-2 gap-8">
                {/* Time Series Chart */}
                <div className="xl:col-span-2">
                  <TimeSeriesChart
                    data={data?.time_series || []}
                    isLoading={isLoading}
                  />
                </div>

                {/* Pie Chart */}
                <TopSendersPieChart
                  data={data?.top_senders || []}
                  isLoading={isLoading}
                />

                {/* Additional Info Card */}
                <motion.div
                  initial={{ opacity: 0, y: 20 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ duration: 0.5, delay: 0.4 }}
                  className="bg-card rounded-lg border p-6 shadow-sm"
                >
                  <h3 className="text-lg font-semibold mb-4">About This Analysis</h3>
                  <div className="space-y-3 text-sm text-muted-foreground">
                    <p>
                      <strong>Time Range:</strong> {query.start_time === 1763337600 ? 'November 17, 2025 (24 hours)' : 'October 27-28, 2024'}
                    </p>
                    <p>
                      <strong>Interval:</strong> 30-minute aggregations
                    </p>
                    <p>
                      <strong>Percentile:</strong> Top 90% of senders by volume
                    </p>
                    <p>
                      <strong>Network:</strong> {query.chain === 'ethereum' ? 'Ethereum Mainnet' : 'BSC Mainnet'}
                    </p>
                    <p>
                      <strong>Data Source:</strong> Real-time blockchain RPC calls
                    </p>
                  </div>

                  <div className="mt-6 p-4 bg-muted/50 rounded-lg">
                    <h4 className="font-medium text-foreground mb-2">Performance Notes</h4>
                    <ul className="text-xs space-y-1 text-muted-foreground">
                      <li>• Data fetching takes {query.start_time === 1763337600 ? '~2 minutes' : '~22 seconds'} due to blockchain processing</li>
                      <li>• Transfer events are aggregated in 30-minute intervals</li>
                      <li>• Top senders represent 90th percentile of total volume</li>
                      <li>• All calculations are performed server-side for accuracy</li>
                    </ul>
                  </div>
                </motion.div>
              </div>
            </motion.div>
          )}
        </main>

        {/* Footer */}
        <motion.footer
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          transition={{ delay: 0.8 }}
          className="border-t bg-muted/50 mt-16"
        >
          <div className="container mx-auto px-4 py-6">
            <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between space-y-2 sm:space-y-0">
              <p className="text-sm text-muted-foreground">
                © 2024 USDT Analytics. Built for blockchain transparency.
              </p>
              <div className="flex items-center space-x-4 text-sm text-muted-foreground">
                <span>Ethereum & BSC</span>
                <span>•</span>
                <span>Real-time Data</span>
              </div>
            </div>
          </div>
        </motion.footer>
      </div>
    </ErrorBoundary>
  )
}

export default App
