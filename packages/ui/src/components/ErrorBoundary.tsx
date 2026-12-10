import React, { Component, ErrorInfo, ReactNode } from 'react'
import { AlertTriangle, RefreshCw, Home, Code2 } from 'lucide-react'
import { clsx } from 'clsx'

interface Props {
  children: ReactNode
  fallback?: ReactNode
  onError?: (error: Error, errorInfo: ErrorInfo) => void
}

interface State {
  hasError: boolean
  error: Error | null
}

export class ErrorBoundary extends Component<Props, State> {
  public state: State = {
    hasError: false,
    error: null,
  }

  public static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error }
  }

  public componentDidCatch(error: Error, errorInfo: ErrorInfo): void {
    console.error('ErrorBoundary caught an error:', error, errorInfo)
    this.props.onError?.(error, errorInfo)
  }

  private handleRetry = (): void => {
    this.setState({ hasError: false, error: null })
  }

  private handleGoHome = (): void => {
    window.location.href = '/'
  }

  public render(): ReactNode {
    if (this.state.hasError) {
      if (this.props.fallback) {
        return this.props.fallback
      }

      return (
        <div
          className={clsx(
            'fixed inset-0 z-50 flex flex-col items-center justify-center',
            'bg-quanteon-bg/95 backdrop-blur-sm p-4'
          )}
          role="alert"
        >
          <div className="w-full max-w-md rounded-2xl bg-quanteon-bg-elevated border border-quanteon-border shadow-2xl overflow-hidden">
            <div className="flex flex-col items-center p-8 text-center">
              <div className="w-16 h-16 rounded-full bg-quanteon-error/10 flex items-center justify-center mb-4">
                <AlertTriangle className="w-8 h-8 text-quanteon-error" />
              </div>

              <h2 className="text-xl font-semibold text-quanteon-text-primary mb-2">
                Something went wrong
              </h2>

              <p className="text-sm text-quanteon-text-secondary mb-6 px-4">
                An unexpected error occurred. Our team has been notified.
                You can try refreshing the page or going back to the dashboard.
              </p>

              {this.state.error && (
                <details className="w-full mb-4 text-left">
                  <summary className="text-xs font-mono text-quanteon-text-secondary cursor-pointer hover:text-quanteon-text-primary mb-2">
                    Error details
                  </summary>
                  <pre className={clsx(
                    'p-3 rounded-lg bg-quanteon-bg border border-quanteon-border',
                    'text-[11px] font-mono text-quanteon-text-secondary overflow-auto max-h-40'
                  )}>
                    {this.state.error.message}
                    {this.state.error.stack && '\n\n' + this.state.error.stack}
                  </pre>
                </details>
              )}

              <div className="flex items-center justify-center gap-3 w-full px-4 pt-2">
                <button
                  type="button"
                  onClick={this.handleRetry}
                  className={clsx(
                    'flex-1 flex items-center justify-center gap-2 px-4 py-2.5 rounded-lg',
                    'font-medium text-sm transition-colors',
                    'bg-quanteon-primary text-quanteon-bg hover:bg-quanteon-primary/90'
                  )}
                >
                  <RefreshCw className="w-4 h-4" />
                  <span>Try Again</span>
                </button>

                <button
                  type="button"
                  onClick={this.handleGoHome}
                  className={clsx(
                    'flex-1 flex items-center justify-center gap-2 px-4 py-2.5 rounded-lg',
                    'font-medium text-sm transition-colors',
                    'bg-quanteon-bg-secondary text-quanteon-text-primary border border-quanteon-border',
                    'hover:bg-quanteon-bg-elevated hover:border-quanteon-primary/40'
                  )}
                >
                  <Home className="w-4 h-4" />
                  <span>Go Home</span>
                </button>
              </div>
            </div>

            <div className="border-t border-quanteon-border p-4 text-center">
              <p className="text-[11px] text-quanteon-text-secondary font-mono">
                QUANTEON v0.1.0
              </p>
            </div>
          </div>
        </div>
      )
    }

    return this.props.children
  }
}

export default ErrorBoundary