import React from 'react'
import { motion } from 'framer-motion'
import { Chain } from '@/types/api'
import { cn } from '@/lib/utils'

interface ChainSelectorProps {
  selectedChain: Chain
  onChainChange: (chain: Chain) => void
  isLoading?: boolean
  className?: string
}

const chainConfig = {
  ethereum: {
    name: 'Ethereum',
    icon: '🔷',
    color: 'bg-blue-500',
    hoverColor: 'hover:bg-blue-600',
    borderColor: 'border-blue-500'
  },
  bsc: {
    name: 'BSC',
    icon: '🟡',
    color: 'bg-yellow-500',
    hoverColor: 'hover:bg-yellow-600',
    borderColor: 'border-yellow-500'
  }
}

export const ChainSelector: React.FC<ChainSelectorProps> = ({
  selectedChain,
  onChainChange,
  isLoading = false,
  className
}) => {
  return (
    <motion.div
      initial={{ opacity: 0, y: -20 }}
      animate={{ opacity: 1, y: 0 }}
      className={cn('flex items-center space-x-4', className)}
    >
      <span className="text-sm font-medium text-muted-foreground">Network:</span>
      <div className="flex rounded-lg border border-border p-1 bg-muted/50">
        {(Object.keys(chainConfig) as Chain[]).map((chain) => {
          const config = chainConfig[chain]
          const isSelected = selectedChain === chain
          
          return (
            <motion.button
              key={chain}
              whileHover={{ scale: 1.02 }}
              whileTap={{ scale: 0.98 }}
              onClick={() => !isLoading && onChainChange(chain)}
              disabled={isLoading}
              className={cn(
                'relative flex items-center space-x-2 px-4 py-2 rounded-md text-sm font-medium transition-all duration-200',
                isSelected
                  ? `${config.color} text-white shadow-lg`
                  : `${config.hoverColor} text-muted-foreground hover:text-foreground`,
                isLoading && 'opacity-50 cursor-not-allowed'
              )}
            >
              <span className="text-lg">{config.icon}</span>
              <span>{config.name}</span>
              
              {isSelected && (
                <motion.div
                  layoutId="activeChain"
                  className="absolute inset-0 rounded-md bg-white/10"
                  initial={false}
                  transition={{ type: "spring", bounce: 0.2, duration: 0.6 }}
                />
              )}
              
              {isLoading && isSelected && (
                <motion.div
                  animate={{ rotate: 360 }}
                  transition={{ duration: 1, repeat: Infinity, ease: "linear" }}
                  className="w-3 h-3 border-2 border-white/30 border-t-white rounded-full"
                />
              )}
            </motion.button>
          )
        })}
      </div>
      
      {isLoading && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          className="text-xs text-muted-foreground"
        >
          Switching networks...
        </motion.div>
      )}
    </motion.div>
  )
}

interface ChainInfoProps {
  chain: Chain
  className?: string
}

export const ChainInfo: React.FC<ChainInfoProps> = ({ chain, className }) => {
  const config = chainConfig[chain]
  
  return (
    <motion.div
      initial={{ opacity: 0, x: -20 }}
      animate={{ opacity: 1, x: 0 }}
      className={cn(
        'flex items-center space-x-3 p-3 rounded-lg bg-muted/50 border',
        config.borderColor,
        className
      )}
    >
      <div className={`w-8 h-8 rounded-full ${config.color} flex items-center justify-center`}>
        <span className="text-white text-sm">{config.icon}</span>
      </div>
      <div>
        <div className="font-medium">{config.name}</div>
        <div className="text-xs text-muted-foreground">
          {chain === 'ethereum' ? 'Mainnet' : 'BNB Smart Chain'}
        </div>
      </div>
    </motion.div>
  )
}
