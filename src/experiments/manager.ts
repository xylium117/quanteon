/**
 * Experiment Manager - Handles experiment lifecycle, auto-save, version history, export/import
 */

import { experimentDB, ExperimentDB } from './store';
import type {
  ExperimentModel,
  StoredExperiment,
  ExperimentComparison,
} from '../types';

export interface ExperimentManagerEvents {
  'experiment-changed': (experiment: StoredExperiment | null) => void;
  'experiment-saved': (experiment: StoredExperiment) => void;
  'experiment-deleted': (id: string) => void;
  'auto-save': (experiment: StoredExperiment) => void;
  'version-restored': (experiment: StoredExperiment) => void;
  'error': (error: Error) => void;
}

type EventCallback<T extends keyof ExperimentManagerEvents> = ExperimentManagerEvents[T];
type EventMap = { [K in keyof ExperimentManagerEvents]?: Set<EventCallback<K>> };

export class ExperimentManager {
  private db: ExperimentDB;
  private currentExperiment: StoredExperiment | null = null;
  private autoSaveTimer: ReturnType<typeof setTimeout> | null = null;
  private autoSaveDelay = 2000; // 2 seconds
  private isAutoSaveEnabled = true;
  private listeners: EventMap = {};
  private pendingChanges = false;
  private lastSavedModel: ExperimentModel | null = null;

  constructor(db?: ExperimentDB) {
    this.db = db || experimentDB;
  }

  // Event emitter methods
  on<K extends keyof ExperimentManagerEvents>(event: K, callback: EventCallback<K>): () => void {
    if (!this.listeners[event]) {
      this.listeners[event] = new Set() as EventMap[K];
    }
    this.listeners[event]!.add(callback);
    return () => this.off(event, callback);
  }

  off<K extends keyof ExperimentManagerEvents>(event: K, callback: EventCallback<K>): void {
    this.listeners[event]?.delete(callback);
  }

  private emit<K extends keyof ExperimentManagerEvents>(event: K, ...args: Parameters<EventCallback<K>>): void {
    this.listeners[event]?.forEach((callback) => {
      try {
        (callback as (...a: Parameters<EventCallback<K>>) => void)(...args);
      } catch (e) {
        console.error(`Error in ${event} listener:`, e);
      }
    });
  }

  // Current experiment management
  getCurrentExperiment(): StoredExperiment | null {
    return this.currentExperiment;
  }

  getCurrentModel(): ExperimentModel | null {
    return this.currentExperiment?.model || null;
  }

  hasUnsavedChanges(): boolean {
    if (!this.currentExperiment || !this.lastSavedModel) return false;
    return JSON.stringify(this.currentExperiment.model) !== JSON.stringify(this.lastSavedModel);
  }

  // Create new experiment
  async createExperiment(
    name: string,
    description = '',
    baseModel?: Partial<ExperimentModel>
  ): Promise<StoredExperiment> {
    const now = Date.now();
    const id = `exp-${now}-${Math.random().toString(36).slice(2, 9)}`;

    const model: ExperimentModel = {
      id,
      name,
      description,
      variables: [],
      parameters: [],
      expressions: [],
      outputVariables: [],
      createdAt: now,
      updatedAt: now,
      version: 1,
      ...baseModel,
    };

    const experiment: StoredExperiment = {
      id,
      model,
      tags: [],
      isFavorite: false,
    };

    await this.setCurrentExperiment(experiment);
    await this.saveExperiment();
    return experiment;
  }

  // Load experiment
  async loadExperiment(id: string): Promise<StoredExperiment | null> {
    const experiment = await this.db.loadExperiment(id);
    if (experiment) {
      await this.setCurrentExperiment(experiment);
    }
    return experiment;
  }

  // Set current experiment
  private async setCurrentExperiment(experiment: StoredExperiment | null): Promise<void> {
    this.currentExperiment = experiment;
    this.lastSavedModel = experiment ? { ...experiment.model } : null;
    this.pendingChanges = false;
    this.emit('experiment-changed', experiment);
  }

  // Update current experiment model
  updateModel(updater: (model: ExperimentModel) => ExperimentModel): void {
    if (!this.currentExperiment) return;

    const newModel = updater(this.currentExperiment.model);
    this.currentExperiment = {
      ...this.currentExperiment,
      model: newModel,
    };
    this.pendingChanges = true;
    this.scheduleAutoSave();
  }

  // Replace entire model
  setModel(model: ExperimentModel): void {
    if (!this.currentExperiment) return;

    this.currentExperiment = {
      ...this.currentExperiment,
      model,
    };
    this.pendingChanges = true;
    this.scheduleAutoSave();
  }

  // Save current experiment
  async saveExperiment(_changeDescription?: string): Promise<string | null> {
    if (!this.currentExperiment) return null;

    try {
      const id = await this.db.saveExperiment(this.currentExperiment);
      this.lastSavedModel = { ...this.currentExperiment.model };
      this.pendingChanges = false;
      this.emit('experiment-saved', this.currentExperiment);
      return id;
    } catch (e) {
      this.emit('error', e as Error);
      throw e;
    }
  }

  // Auto-save scheduling
  private scheduleAutoSave(): void {
    if (!this.isAutoSaveEnabled) return;

    if (this.autoSaveTimer) {
      clearTimeout(this.autoSaveTimer);
    }

    this.autoSaveTimer = setTimeout(async () => {
      if (this.pendingChanges && this.currentExperiment) {
        try {
          await this.saveExperiment('Auto-save');
          this.emit('auto-save', this.currentExperiment);
        } catch (e) {
          this.emit('error', e as Error);
        }
      }
    }, this.autoSaveDelay);
  }

  // Configure auto-save
  setAutoSaveEnabled(enabled: boolean): void {
    this.isAutoSaveEnabled = enabled;
    if (!enabled && this.autoSaveTimer) {
      clearTimeout(this.autoSaveTimer);
      this.autoSaveTimer = null;
    } else if (enabled && this.pendingChanges) {
      this.scheduleAutoSave();
    }
  }

  setAutoSaveDelay(delayMs: number): void {
    this.autoSaveDelay = delayMs;
  }

  // Force save now
  async flushAutoSave(): Promise<void> {
    if (this.autoSaveTimer) {
      clearTimeout(this.autoSaveTimer);
      this.autoSaveTimer = null;
    }
    if (this.pendingChanges) {
      await this.saveExperiment('Manual flush');
    }
  }

  // Delete current experiment
  async deleteCurrentExperiment(): Promise<void> {
    if (!this.currentExperiment) return;

    const id = this.currentExperiment.id;
    await this.db.deleteExperiment(id);
    await this.setCurrentExperiment(null);
    this.emit('experiment-deleted', id);
  }

  // Duplicate current experiment
  async duplicateExperiment(newName: string): Promise<StoredExperiment | null> {
    if (!this.currentExperiment) return null;

    const newId = await this.db.duplicateExperiment(this.currentExperiment.id, newName);
    const duplicated = await this.db.loadExperiment(newId);
    if (duplicated) {
      await this.setCurrentExperiment(duplicated);
      await this.saveExperiment();
    }
    return duplicated;
  }

  // Version history
  async getVersionHistory(): Promise<Array<{
    experimentId: string;
    version: number;
    model: ExperimentModel;
    timestamp: number;
    changeDescription?: string;
  }>> {
    if (!this.currentExperiment) return [];
    return this.db.getVersions(this.currentExperiment.id);
  }

  async restoreVersion(version: number): Promise<StoredExperiment | null> {
    if (!this.currentExperiment) return null;

    const restored = await this.db.restoreVersion(this.currentExperiment.id, version);
    if (restored) {
      await this.setCurrentExperiment(restored);
      this.emit('version-restored', restored);
    }
    return restored;
  }

  // Tags and favorites
  async addTag(tag: string): Promise<void> {
    if (!this.currentExperiment) return;
    const tags = [...new Set([...this.currentExperiment.tags, tag])];
    await this.db.updateExperiment(this.currentExperiment.id, { tags });
    this.currentExperiment.tags = tags;
    this.emit('experiment-changed', this.currentExperiment);
  }

  async removeTag(tag: string): Promise<void> {
    if (!this.currentExperiment) return;
    const tags = this.currentExperiment.tags.filter((t) => t !== tag);
    await this.db.updateExperiment(this.currentExperiment.id, { tags });
    this.currentExperiment.tags = tags;
    this.emit('experiment-changed', this.currentExperiment);
  }

  async setFavorite(favorite: boolean): Promise<void> {
    if (!this.currentExperiment) return;
    await this.db.updateExperiment(this.currentExperiment.id, { isFavorite: favorite });
    this.currentExperiment.isFavorite = favorite;
    this.emit('experiment-changed', this.currentExperiment);
  }

  // List experiments
  async listExperiments(filter?: Parameters<ExperimentDB['listExperiments']>[0]): Promise<StoredExperiment[]> {
    return this.db.listExperiments(filter);
  }

  async searchExperiments(query: string): Promise<StoredExperiment[]> {
    return this.db.searchExperiments(query);
  }

  // Export/Import
  async exportExperiment(format: 'json' | 'yaml' = 'json'): Promise<string> {
    if (!this.currentExperiment) {
      throw new Error('No experiment loaded');
    }

    const data = {
      experiment: this.currentExperiment,
      exportedAt: Date.now(),
      version: '1.0',
    };

    if (format === 'json') {
      return JSON.stringify(data, null, 2);
    }

    // Simple YAML-like format (for readability)
    return this.toYAML(data);
  }

  async exportAllExperiments(format: 'json' | 'yaml' = 'json'): Promise<string> {
    const data = await this.db.exportAll();
    const exportData = {
      ...data,
      exportedAt: Date.now(),
      version: '1.0',
    };

    if (format === 'json') {
      return JSON.stringify(exportData, null, 2);
    }

    return this.toYAML(exportData);
  }

  async importExperiment(json: string, options: { overwrite?: boolean; prefix?: string } = {}): Promise<StoredExperiment> {
    const data = JSON.parse(json);
    const experiment = data.experiment || data;

    // Validate required fields
    if (!experiment.id || !experiment.model) {
      throw new Error('Invalid experiment format');
    }

    // Import via DB
    const result = await this.db.importAll(
      {
        experiments: [experiment],
        comparisons: [],
        versions: [],
      },
      options
    );

    if (result.errors.length > 0) {
      throw new Error(result.errors.join('; '));
    }

    const imported = await this.db.loadExperiment(
      options.prefix ? `${options.prefix}-${experiment.id}` : experiment.id
    );

    if (!imported) {
      throw new Error('Failed to load imported experiment');
    }

    await this.setCurrentExperiment(imported);
    return imported;
  }

  async importAllExperiments(json: string, options: { overwrite?: boolean; prefix?: string } = {}): Promise<{
    imported: number;
    skipped: number;
    errors: string[];
  }> {
    const data = JSON.parse(json);
    return this.db.importAll(data, options);
  }

  // Comparison
  async saveComparison(comparison: ExperimentComparison): Promise<void> {
    await this.db.saveComparison(comparison);
  }

  async loadComparison(id: string): Promise<ExperimentComparison | null> {
    return this.db.loadComparison(id);
  }

  async listComparisons(): Promise<ExperimentComparison[]> {
    return this.db.listComparisons();
  }

  // Utility
  private toYAML(obj: unknown, indent = 0): string {
    const spaces = '  '.repeat(indent);
    if (obj === null) return `${spaces}null`;
    if (obj === undefined) return `${spaces}undefined`;
    if (typeof obj === 'string') return `${spaces}"${obj}"`;
    if (typeof obj === 'number' || typeof obj === 'boolean') return `${spaces}${obj}`;
    if (Array.isArray(obj)) {
      if (obj.length === 0) return `${spaces}[]`;
      return obj.map((item) => `${spaces}- ${this.toYAML(item, 0).trim()}`).join('\n');
    }
    if (typeof obj === 'object') {
      const entries = Object.entries(obj);
      if (entries.length === 0) return `${spaces}{}`;
      return entries
        .map(([key, value]) => `${spaces}${key}: ${this.toYAML(value, indent + 1).trimStart()}`)
        .join('\n');
    }
    return `${spaces}${obj}`;
  }

  // Cleanup
  destroy(): void {
    if (this.autoSaveTimer) {
      clearTimeout(this.autoSaveTimer);
      this.autoSaveTimer = null;
    }
    this.listeners = {};
    this.currentExperiment = null;
    this.lastSavedModel = null;
  }
}

// Singleton instance
export const experimentManager = new ExperimentManager();

// Convenience functions
export async function createExperiment(
  name: string,
  description?: string,
  baseModel?: Partial<ExperimentModel>
): Promise<StoredExperiment> {
  return experimentManager.createExperiment(name, description, baseModel);
}

export async function loadExperiment(id: string): Promise<StoredExperiment | null> {
  return experimentManager.loadExperiment(id);
}

export function getCurrentExperiment(): StoredExperiment | null {
  return experimentManager.getCurrentExperiment();
}

export function getCurrentModel(): ExperimentModel | null {
  return experimentManager.getCurrentModel();
}

export function updateModel(updater: (model: ExperimentModel) => ExperimentModel): void {
  experimentManager.updateModel(updater);
}

export async function saveExperiment(changeDescription?: string): Promise<string | null> {
  return experimentManager.saveExperiment(changeDescription);
}

export async function deleteCurrentExperiment(): Promise<void> {
  return experimentManager.deleteCurrentExperiment();
}

export async function listExperiments(filter?: Parameters<ExperimentDB['listExperiments']>[0]): Promise<StoredExperiment[]> {
  return experimentManager.listExperiments(filter);
}

export async function exportExperiment(format?: 'json' | 'yaml'): Promise<string> {
  return experimentManager.exportExperiment(format);
}

export async function importExperiment(json: string, options?: { overwrite?: boolean; prefix?: string }): Promise<StoredExperiment> {
  return experimentManager.importExperiment(json, options);
}

export function onExperimentChanged(callback: (experiment: StoredExperiment | null) => void): () => void {
  return experimentManager.on('experiment-changed', callback);
}

export function onExperimentSaved(callback: (experiment: StoredExperiment) => void): () => void {
  return experimentManager.on('experiment-saved', callback);
}

export function onAutoSave(callback: (experiment: StoredExperiment) => void): () => void {
  return experimentManager.on('auto-save', callback);
}

export function onError(callback: (error: Error) => void): () => void {
  return experimentManager.on('error', callback);
}