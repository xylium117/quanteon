/**
 * Bridge between UI and Web Worker / Main Thread Simulation Executor
 */

import type { ExperimentModel, SimulationConfig, SimulationResults } from '../types';
import { SimulationExecutor, type ProgressCallback } from './executor';

export class SimulationRunner {
  private worker: Worker | null = null;
  private executor: SimulationExecutor | null = null;
  private isRunning: boolean = false;

  public async run(
    model: ExperimentModel,
    config: SimulationConfig,
    onProgress?: ProgressCallback
  ): Promise<SimulationResults> {
    this.isRunning = true;

    // Use Web Worker if selected and supported
    if (config.executionMode === 'worker' && typeof Worker !== 'undefined') {
      return new Promise<SimulationResults>((resolve, reject) => {
        try {
          this.worker = new Worker(
            new URL('../workers/simulation.worker.ts', import.meta.url),
            { type: 'module' }
          );

          this.worker.onmessage = (e: MessageEvent) => {
            const { type, payload } = e.data;
            if (type === 'PROGRESS') {
              onProgress?.(payload);
            } else if (type === 'COMPLETED') {
              this.cleanupWorker();
              resolve(payload);
            } else if (type === 'ERROR') {
              this.cleanupWorker();
              reject(new Error(payload));
            } else if (type === 'CANCELLED') {
              this.cleanupWorker();
              reject(new Error('Simulation cancelled'));
            }
          };

          this.worker.onerror = (err) => {
            console.warn('Worker error, falling back to main-thread execution:', err);
            this.cleanupWorker();
            this.runOnMainThread(model, config, onProgress).then(resolve).catch(reject);
          };

          this.worker.postMessage({
            type: 'START',
            payload: { model, config },
          });
        } catch (err) {
          console.warn('Failed to start worker, using main-thread fallback:', err);
          this.runOnMainThread(model, config, onProgress).then(resolve).catch(reject);
        }
      });
    }

    return this.runOnMainThread(model, config, onProgress);
  }

  private async runOnMainThread(
    model: ExperimentModel,
    config: SimulationConfig,
    onProgress?: ProgressCallback
  ): Promise<SimulationResults> {
    this.executor = new SimulationExecutor();
    try {
      return await this.executor.execute(model, config, onProgress);
    } finally {
      this.executor = null;
      this.isRunning = false;
    }
  }

  public pause(): void {
    if (this.worker) {
      this.worker.postMessage({ type: 'PAUSE' });
    } else if (this.executor) {
      this.executor.pause();
    }
  }

  public resume(): void {
    if (this.worker) {
      this.worker.postMessage({ type: 'RESUME' });
    } else if (this.executor) {
      this.executor.resume();
    }
  }

  public cancel(): void {
    if (this.worker) {
      this.worker.postMessage({ type: 'CANCEL' });
      this.cleanupWorker();
    } else if (this.executor) {
      this.executor.cancel();
    }
    this.isRunning = false;
  }

  private cleanupWorker(): void {
    if (this.worker) {
      this.worker.terminate();
      this.worker = null;
    }
    this.isRunning = false;
  }
}
