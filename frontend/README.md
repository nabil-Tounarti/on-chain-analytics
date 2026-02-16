# USDT Analytics Frontend

A modern, responsive React application for analyzing USDT transfer volumes on Ethereum and BSC blockchains.

## Features

### 🎯 Core Functionality
- **Real-time Data Fetching**: Fetches blockchain data from your Rust backend
- **Multi-Chain Support**: Switch between Ethereum and BSC networks
- **Time-Series Analysis**: 30-minute aggregated transfer volumes
- **Top Senders Analysis**: 90th percentile sender statistics
- **Responsive Design**: Works perfectly on desktop, tablet, and mobile

### 🎨 User Experience
- **Progressive Loading**: Beautiful loading states with progress indicators
- **Error Handling**: Comprehensive error boundaries and retry mechanisms
- **Smooth Animations**: Framer Motion powered transitions
- **Interactive Charts**: Hover effects and detailed tooltips
- **Modern UI**: Tailwind CSS with shadcn/ui components

### ⚡ Performance Optimizations
- **Smart Loading**: 15-second load time management with progress updates
- **Skeleton Screens**: Immediate visual feedback
- **Efficient Re-renders**: Optimized React hooks
- **Responsive Charts**: Adaptive chart sizing

## Tech Stack

- **Frontend**: React 18 + TypeScript
- **Build Tool**: Vite
- **Styling**: Tailwind CSS + shadcn/ui
- **Charts**: Recharts
- **Animations**: Framer Motion
- **Icons**: Lucide React
- **State Management**: React Hooks

## Getting Started

### Prerequisites
- Node.js 20+
- npm 10+

### Installation

```bash
# Install dependencies
npm install

# Start development server
npm run dev

# Build for production
npm run build

# Preview production build
npm run preview
```

### Environment Variables

Create a `.env` file in the root:

```env
VITE_API_URL=http://localhost:3000
```

## Project Structure

```
src/
├── components/
│   ├── ui/              # Base UI components
│   ├── charts/          # Chart components
│   └── chain-selector.tsx
├── hooks/
│   └── use-volume-data.ts  # Custom data fetching hook
├── lib/
│   └── utils.ts        # Utility functions
├── types/
│   └── api.ts          # TypeScript interfaces
├── App.tsx             # Main application component
├── main.tsx           # Application entry point
└── index.css          # Global styles
```

## Key Features Explained

### 🔄 Smart Data Loading
- **Progressive Updates**: Shows meaningful progress during 15-second loads
- **Error Recovery**: Automatic retry with user-friendly error messages
- **Background Fetching**: Non-blocking data updates

### 📊 Interactive Visualizations
- **Time-Series Bar Chart**: Colorful, animated volume over time
- **Pie Chart**: Top senders with percentage breakdowns
- **Tooltips**: Rich hover information
- **Responsive**: Adapts to screen size

### 🎨 Modern Design
- **Dark/Light Support**: CSS variables for theming
- **Micro-interactions**: Hover states, transitions
- **Accessibility**: ARIA labels, keyboard navigation
- **Mobile-First**: Responsive breakpoints

## Integration with Backend

The frontend connects to your Rust backend via REST API:

```typescript
// Example API call
GET /api/stats?start_time=1763337600&end_time=1763424000&chain=ethereum&interval=1800&percentile=0.9
```

## Performance Considerations

### Loading Time Management
- **15-second loads** are handled with engaging progress indicators
- **Skeleton screens** provide immediate visual feedback
- **Progressive enhancement** loads data as it becomes available

### Memory Efficiency
- **React.memo** prevents unnecessary re-renders
- **Lazy loading** for large datasets
- **Efficient state management** with custom hooks

## Browser Support

- Chrome 90+
- Firefox 88+
- Safari 14+
- Edge 90+

## Development

### Code Style
- **TypeScript** for type safety
- **ESLint** for code quality
- **Prettier** for formatting (recommended)

### Components
- **Atomic Design**: Small, reusable components
- **Props Interface**: Clear TypeScript definitions
- **Storybook Ready**: Component isolation

## Deployment

### Build Process
```bash
npm run build
```

The build creates optimized static files in `dist/` ready for deployment to any static hosting service.

### Environment Configuration
- **Development**: Uses local backend (localhost:3000)
- **Production**: Configure API URL via environment variables

## Contributing

1. Follow the existing code style
2. Add TypeScript types for new props
3. Test on multiple screen sizes
4. Ensure accessibility compliance

## License

MIT License - feel free to use this in your projects!
