/**
 * Experiments Module - Storage, Management, and Comparison
 */

// Store - IndexedDB persistence
export * from './store';

// Manager - Experiment lifecycle, auto-save, version history, export/import
export {
  ExperimentManager,
  experimentManager,
  getCurrentExperiment,
  deleteCurrentExperiment,
  exportExperiment,
  importExperiment,
  onExperimentChanged,
  onExperimentSaved,
  onAutoSave,
  onError,
  type ExperimentManagerEvents,
} from './manager';

// Comparison - Statistical comparison and distribution overlays
export * from './comparison';

// Examples - Built-in example experiments
export * from './examples';