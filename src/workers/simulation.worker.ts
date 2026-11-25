/**
 * Web Worker for running heavy Monte Carlo simulations off the main thread.
 */

import { SimulationExecutor } from '../engine/executor';
import type { ExperimentModel, SimulationConfig } from '../types';

let currentExecutor: SimulationExecutor | null = null;

self.onmessage = async (event: MessageEvent) => {
  const { type, payload } = event.data;

  switch (type) {
    case 'START': {
      const { model, config }: { model: ExperimentModel; config: SimulationConfig } = payload;
      currentExecutor = new SimulationExecutor();

      try {
        const results = await currentExecutor.execute(model, config, (progress) => {
          self.postMessage({ type: 'PROGRESS', payload: progress });
        });

        self.postMessage({ type: 'COMPLETED', payload: results });
      } catch (err: unknown) {
        self.postMessage({
          type: 'ERROR',
          payload: (err as Error).message || 'Simulation execution failed',
        });
      } finally {
        currentExecutor = null;
      }
      break;
    }

    case 'PAUSE': {
      currentExecutor?.pause();
      self.postMessage({ type: 'PAUSED' });
      break;
    }

    case 'RESUME': {
      currentExecutor?.resume();
      self.postMessage({ type: 'RESUMED' });
      break;
    }

    case 'CANCEL': {
      currentExecutor?.cancel();
      self.postMessage({ type: 'CANCELLED' });
      break;
    }
  }
};
