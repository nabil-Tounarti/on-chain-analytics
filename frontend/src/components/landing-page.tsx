import React, { useState } from 'react'
import { motion } from 'framer-motion'
import { ChainSelector } from '@/components/chain-selector'
import { useVolumeData } from '@/hooks/use-volume-data'
import { Chain } from '@/types/api'

interface TimestampOption {
  id: string
  name: string
  description: string
  timeRange: string
  startTime: number
  endTime: number
  estimatedTime: string
  isRecommended?: boolean
  isMainRequirement?: boolean
}

interface LandingPageProps {
  onTimestampSelected: () => void
}

export function LandingPage({ onTimestampSelected }: LandingPageProps) {
  const [selectedChain, setSelectedChain] = useState<Chain>('ethereum')
  const [showWarning, setShowWarning] = useState(false)
  const [pendingTimestamp, setPendingTimestamp] = useState<TimestampOption | null>(null)

  const { updateQuery } = useVolumeData()

  const timestampOptions: TimestampOption[] = [
    {
      id: 'demo',
      name: 'Quick Demo',
      description: 'Fast demonstration with moderate data volume',
      timeRange: 'Oct 27-28, 2024',
      startTime: 1730000000,
      endTime: 1730100000,
      estimatedTime: '~50 seconds',
      isRecommended: true
    },
    {
      id: 'requirement',
      name: 'Technical Test Requirement',
      description: 'Full day analysis as specified in requirements',
      timeRange: 'Nov 17, 2025 (24 hours)',
      startTime: 1763337600,
      endTime: 1763424000,
      estimatedTime: '~2 minutes',
      isMainRequirement: true
    }
  ]

  const handleTimestampSelect = (option: TimestampOption) => {
    if (option.isMainRequirement) {
      setPendingTimestamp(option)
      setShowWarning(true)
    } else {
      // Directly use the fast demo timestamp
      updateQuery({
        start_time: option.startTime,
        end_time: option.endTime,
        chain: selectedChain
      })
      onTimestampSelected()
    }
  }

  const handleProceedWithMainTimestamp = () => {
    if (pendingTimestamp) {
      updateQuery({
        start_time: pendingTimestamp.startTime,
        end_time: pendingTimestamp.endTime,
        chain: selectedChain
      })
      setShowWarning(false)
      setPendingTimestamp(null)
      onTimestampSelected()
    }
  }

  if (showWarning) {
    return (
      <div className="min-h-screen bg-background flex items-center justify-center p-4">
        <motion.div
          initial={{ opacity: 0, scale: 0.95 }}
          animate={{ opacity: 1, scale: 1 }}
          className="max-w-md w-full bg-card rounded-lg border shadow-lg p-6 space-y-4"
        >
          <div className="text-center space-y-4">
            <div className="w-16 h-16 bg-yellow-100 rounded-full flex items-center justify-center mx-auto">
              <svg className="w-8 h-8 text-yellow-600" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-2.5L13.732 4c-.77-.833-1.964-.833-2.732 0L4.082 15.5c-.77.833.192 2.5 1.732 2.5z" />
              </svg>
            </div>

            <h2 className="text-xl font-bold text-foreground">Performance Notice</h2>

            <div className="text-left space-y-3 text-sm text-muted-foreground">
              <p>
                <strong>Selected Time Range:</strong> {pendingTimestamp?.timeRange}
              </p>
              <p>
                <strong>Estimated Processing Time:</strong> {pendingTimestamp?.estimatedTime}
              </p>

              <div className="bg-muted/50 rounded-lg p-3 space-y-2">
                <h3 className="font-medium text-foreground">Why it takes ~2 minutes:</h3>
                <ul className="space-y-1 text-xs">
                  <li>• <strong>500,000+ transfer events</strong> to process</li>
                  <li>• <strong>Real-time blockchain data</strong> fetching</li>
                  <li>• <strong>Complex calculations</strong> for volume aggregations</li>
                  <li>• <strong>90th percentile analysis</strong> of top senders</li>
                  <li>• <strong>30-minute interval</strong> aggregations across 24 hours</li>
                </ul>
              </div>

              <p className="text-xs italic">
                This is the <strong>exact timestamp range</strong> required by the technical test specifications.
              </p>
            </div>

            <div className="flex gap-3 pt-2">
              <button
                onClick={() => setShowWarning(false)}
                className="flex-1 px-4 py-2 bg-muted text-muted-foreground rounded-md hover:bg-muted/80 transition-colors"
              >
                Go Back
              </button>
              <button
                onClick={handleProceedWithMainTimestamp}
                className="flex-1 px-4 py-2 bg-primary text-primary-foreground rounded-md hover:bg-primary/90 transition-colors font-medium"
              >
                Proceed Anyway
              </button>
            </div>
          </div>
        </motion.div>
      </div>
    )
  }

  return (
    <div className="min-h-screen bg-background">
      {/* Header */}
      <motion.header
        initial={{ opacity: 0, y: -20 }}
        animate={{ opacity: 1, y: 0 }}
        className="border-b bg-background/95 backdrop-blur supports-[backdrop-filter]:bg-background/60"
      >
        <div className="container mx-auto px-4 py-6">
          <div className="flex items-center justify-between">
            <div>
              <h1 className="text-3xl font-bold tracking-tight">USDT Analytics</h1>
              <p className="text-muted-foreground">
                Blockchain transfer analysis with performance optimization
              </p>
            </div>

            <ChainSelector
              selectedChain={selectedChain}
              onChainChange={setSelectedChain}
              isLoading={false}
            />
          </div>
        </div>
      </motion.header>

      {/* Main Content */}
      <main className="container mx-auto px-4 py-12">
        <motion.div
          initial={{ opacity: 0, y: 20 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.6 }}
          className="max-w-4xl mx-auto space-y-8"
        >
          {/* Introduction */}
          <div className="text-center space-y-4">
            <h2 className="text-2xl font-bold text-foreground">
              Choose Your Analysis Time Range
            </h2>
            <p className="text-muted-foreground max-w-2xl mx-auto">
              Select a timestamp range for USDT transfer analysis. The demo provides quick results,
              while the technical test requirement provides comprehensive analysis.
            </p>
          </div>

          {/* Timestamp Options */}
          <div className="grid md:grid-cols-2 gap-6">
            {timestampOptions.map((option, index) => (
              <motion.div
                key={option.id}
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.5, delay: index * 0.1 }}
                className={`relative bg-card rounded-lg border p-6 cursor-pointer transition-all hover:shadow-lg hover:border-primary/50 ${option.isRecommended ? 'ring-2 ring-primary/20' : ''
                  }`}
                onClick={() => handleTimestampSelect(option)}
              >
                {option.isRecommended && (
                  <div className="absolute -top-2 -right-2 bg-primary text-primary-foreground text-xs px-2 py-1 rounded-full">
                    Recommended
                  </div>
                )}

                {option.isMainRequirement && (
                  <div className="absolute -top-2 -right-2 bg-orange-500 text-white text-xs px-2 py-1 rounded-full">
                    Test Requirement
                  </div>
                )}

                <div className="space-y-4">
                  <div>
                    <h3 className="text-lg font-semibold text-foreground">{option.name}</h3>
                    <p className="text-sm text-muted-foreground mt-1">{option.description}</p>
                  </div>

                  <div className="space-y-2">
                    <div className="flex justify-between items-center">
                      <span className="text-sm font-medium">Time Range:</span>
                      <span className="text-sm text-muted-foreground">{option.timeRange}</span>
                    </div>

                    <div className="flex justify-between items-center">
                      <span className="text-sm font-medium">Processing Time:</span>
                      <span className={`text-sm font-medium ${option.estimatedTime.includes('15') ? 'text-green-600' : 'text-orange-600'
                        }`}>
                        {option.estimatedTime}
                      </span>
                    </div>
                  </div>

                  <div className="pt-2">
                    <button className="w-full px-4 py-2 bg-primary text-primary-foreground rounded-md hover:bg-primary/90 transition-colors">
                      {option.isMainRequirement ? 'View Details →' : 'Start Analysis →'}
                    </button>
                  </div>
                </div>
              </motion.div>
            ))}
          </div>

          {/* Information Section */}
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            transition={{ duration: 0.5, delay: 0.4 }}
            className="bg-muted/30 rounded-lg p-6 space-y-4"
          >
            <h3 className="text-lg font-semibold text-foreground">Understanding Performance</h3>

            <div className="grid md:grid-cols-2 gap-6">
              <div className="space-y-3">
                <h4 className="font-medium text-green-600">Quick Demo (22 seconds)</h4>
                <ul className="text-sm space-y-1 text-muted-foreground">
                  <li>• 137,000 transfer events</li>
                  <li>• Moderate data volume</li>
                  <li>• Fast processing</li>
                  <li>• Good for demonstrations</li>
                </ul>
              </div>

              <div className="space-y-3">
                <h4 className="font-medium text-orange-600">Technical Test (2 minutes)</h4>
                <ul className="text-sm space-y-1 text-muted-foreground">
                  <li>• ~500,000+ transfer events</li>
                  <li>• Full 24-hour analysis</li>
                  <li>• Comprehensive calculations</li>
                  <li>• Meets test requirements</li>
                </ul>
              </div>
            </div>

            <div className="text-xs text-muted-foreground pt-2 border-t">
              <strong>Note:</strong> Processing time depends on actual blockchain activity during the selected period.
              Higher transaction volumes require more processing time.
            </div>
          </motion.div>
        </motion.div>
      </main>
    </div>
  )
}
