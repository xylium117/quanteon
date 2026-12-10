/**
 * Experiment Storage using IndexedDB via idb
 */

import { openDB, DBSchema, IDBPDatabase } from 'idb';
import type {
  ExperimentModel,
  StoredExperiment,
  ExperimentComparison,
} from '../types';

interface ExperimentDBSchema extends DBSchema {
  experiments: {
    key: string;
    value: StoredExperiment;
    indexes: { 'by-name': string; 'by-updated': number; 'by-tag': string; 'by-favorite': number };
  };
  comparisons: {
    key: string;
    value: ExperimentComparison;
    indexes: { 'by-experiment': string };
  };
  versions: {
    key: [string, number]; // [experimentId, version]
    value: {
      experimentId: string;
      version: number;
      model: ExperimentModel;
      timestamp: number;
      changeDescription?: string;
    };
    indexes: { 'by-experiment': string; 'by-timestamp': number };
  };
  metadata: {
    key: string;
    value: {
      key: string;
      value: unknown;
      updatedAt: number;
    };
  };
}

const DB_NAME = 'quanteon-experiments';
const DB_VERSION = 1;

let dbPromise: Promise<IDBPDatabase<ExperimentDBSchema>> | null = null;

function getDB(): Promise<IDBPDatabase<ExperimentDBSchema>> {
  if (!dbPromise) {
    dbPromise = openDB<ExperimentDBSchema>(DB_NAME, DB_VERSION, {
      upgrade(db) {
        // Experiments store
        const expStore = db.createObjectStore('experiments', { keyPath: 'id' });
        expStore.createIndex('by-name', 'model.name');
        expStore.createIndex('by-updated', 'model.updatedAt');
        expStore.createIndex('by-tag', 'tags', { multiEntry: true });
        expStore.createIndex('by-favorite', 'isFavorite');

        // Comparisons store
        const compStore = db.createObjectStore('comparisons', { keyPath: 'id' });
        compStore.createIndex('by-experiment', 'experimentIds', { multiEntry: true });

        // Versions store
        const verStore = db.createObjectStore('versions', { keyPath: ['experimentId', 'version'] });
        verStore.createIndex('by-experiment', 'experimentId');
        verStore.createIndex('by-timestamp', 'timestamp');

        // Metadata store
        db.createObjectStore('metadata', { keyPath: 'key' });
      },
    });
  }
  return dbPromise;
}

export class ExperimentDB {
  private db: IDBPDatabase<ExperimentDBSchema> | null = null;

  private async ensureDB(): Promise<IDBPDatabase<ExperimentDBSchema>> {
    if (!this.db) {
      this.db = await getDB();
    }
    return this.db;
  }

  /**
   * Save an experiment. Accepts either a full StoredExperiment or just the ExperimentModel.
   * If ExperimentModel is provided, creates a new StoredExperiment with default tags/favorite.
   */
  async saveExperiment(experiment: StoredExperiment | ExperimentModel): Promise<string> {
    const db = await this.ensureDB();
    const now = Date.now();

    // Normalize to StoredExperiment
    const toSave: StoredExperiment = 'model' in experiment
      ? {
          ...experiment,
          model: {
            ...experiment.model,
            updatedAt: now,
            version: experiment.model.version + 1,
          },
        }
      : {
          id: experiment.id,
          model: {
            ...experiment,
            updatedAt: now,
            version: experiment.version + 1,
          },
          tags: [],
          isFavorite: false,
        };

    // Save current version to history before updating
    await this.saveVersion(toSave.model);

    await db.put('experiments', toSave);
    return toSave.id;
  }

  async loadExperiment(id: string): Promise<StoredExperiment | null> {
    const db = await this.ensureDB();
    return (await db.get('experiments', id)) ?? null;
  }

  async listExperiments(filter?: {
    name?: string;
    tags?: string[];
    isFavorite?: boolean;
    limit?: number;
    offset?: number;
    sortBy?: 'name' | 'updatedAt' | 'createdAt';
    sortOrder?: 'asc' | 'desc';
  }): Promise<StoredExperiment[]> {
    const db = await this.ensureDB();

    let results: StoredExperiment[];

    if (filter?.isFavorite) {
      results = await db.getAllFromIndex('experiments', 'by-favorite', true as unknown as number);
    } else if (filter?.tags && filter.tags.length > 0) {
      // Get experiments matching any of the tags
      const allResults: StoredExperiment[] = [];
      for (const tag of filter.tags) {
        const tagged = await db.getAllFromIndex('experiments', 'by-tag', tag);
        allResults.push(...tagged);
      }
      // Deduplicate by ID
      const seen = new Set<string>();
      results = allResults.filter((exp) => {
        if (seen.has(exp.id)) return false;
        seen.add(exp.id);
        return true;
      });
    } else {
      results = await db.getAll('experiments');
    }

    // Apply name filter
    if (filter?.name) {
      const searchTerm = filter.name.toLowerCase();
      results = results.filter((exp) =>
        exp.model.name.toLowerCase().includes(searchTerm) ||
        exp.model.description.toLowerCase().includes(searchTerm)
      );
    }

    // Sort
    const sortBy = filter?.sortBy || 'updatedAt';
    const sortOrder = filter?.sortOrder || 'desc';
    results.sort((a, b) => {
      let aVal: string | number;
      let bVal: string | number;
      if (sortBy === 'name') {
        aVal = a.model.name.toLowerCase();
        bVal = b.model.name.toLowerCase();
      } else if (sortBy === 'createdAt') {
        aVal = a.model.createdAt;
        bVal = b.model.createdAt;
      } else {
        aVal = a.model.updatedAt;
        bVal = b.model.updatedAt;
      }
      if (aVal < bVal) return sortOrder === 'asc' ? -1 : 1;
      if (aVal > bVal) return sortOrder === 'asc' ? 1 : -1;
      return 0;
    });

    // Pagination
    const offset = filter?.offset || 0;
    const limit = filter?.limit || results.length;
    return results.slice(offset, offset + limit);
  }

  async deleteExperiment(id: string): Promise<void> {
    const db = await this.ensureDB();
    const tx = db.transaction(['experiments', 'versions', 'comparisons'], 'readwrite');
    await tx.objectStore('experiments').delete(id);
    // Delete associated versions
    const versions = await tx.objectStore('versions').index('by-experiment').getAllKeys(id);
    for (const key of versions) {
      await tx.objectStore('versions').delete(key);
    }
    // Delete associated comparisons
    const comparisons = await tx.objectStore('comparisons').index('by-experiment').getAllKeys(id);
    for (const key of comparisons) {
      await tx.objectStore('comparisons').delete(key);
    }
    await tx.done;
  }

  async updateExperiment(id: string, patch: Partial<StoredExperiment>): Promise<void> {
    const db = await this.ensureDB();
    const existing = await db.get('experiments', id);
    if (!existing) {
      throw new Error(`Experiment ${id} not found`);
    }

    const now = Date.now();
    const updated: StoredExperiment = {
      ...existing,
      ...patch,
      model: {
        ...existing.model,
        ...(patch.model || {}),
        updatedAt: now,
        version: existing.model.version + 1,
      },
    };

    // Save current version to history
    await this.saveVersion(existing.model);

    await db.put('experiments', updated);
  }

  async duplicateExperiment(id: string, newName: string): Promise<string> {
    const db = await this.ensureDB();
    const existing = await db.get('experiments', id);
    if (!existing) {
      throw new Error(`Experiment ${id} not found`);
    }

    const newId = `exp-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;
    const now = Date.now();

    const duplicated: StoredExperiment = {
      id: newId,
      model: {
        ...existing.model,
        id: newId,
        name: newName,
        createdAt: now,
        updatedAt: now,
        version: 1,
      },
      tags: [...existing.tags],
      isFavorite: false,
    };

    await db.put('experiments', duplicated);
    return newId;
  }

  async searchExperiments(query: string): Promise<StoredExperiment[]> {
    const db = await this.ensureDB();
    const allExperiments = await db.getAll('experiments');
    const searchTerm = query.toLowerCase();

    return allExperiments.filter((exp) =>
      exp.model.name.toLowerCase().includes(searchTerm) ||
      exp.model.description.toLowerCase().includes(searchTerm) ||
      exp.tags.some((tag) => tag.toLowerCase().includes(searchTerm)) ||
      exp.model.variables.some((v) => v.name.toLowerCase().includes(searchTerm) || v.symbol.toLowerCase().includes(searchTerm)) ||
      exp.model.expressions.some((e) => e.name.toLowerCase().includes(searchTerm) || e.formula.toLowerCase().includes(searchTerm))
    );
  }

  // Version history methods
  async saveVersion(model: ExperimentModel, changeDescription?: string): Promise<void> {
    const db = await this.ensureDB();
    await db.put('versions', {
      experimentId: model.id,
      version: model.version,
      model: { ...model },
      timestamp: Date.now(),
      changeDescription,
    });
  }

  async getVersions(experimentId: string): Promise<Array<{
    experimentId: string;
    version: number;
    model: ExperimentModel;
    timestamp: number;
    changeDescription?: string;
  }>> {
    const db = await this.ensureDB();
    return db.getAllFromIndex('versions', 'by-experiment', experimentId);
  }

  async restoreVersion(experimentId: string, version: number): Promise<StoredExperiment | null> {
    const db = await this.ensureDB();
    const versionData = await db.get('versions', [experimentId, version]);
    if (!versionData) return null;

    const current = await db.get('experiments', experimentId);
    if (!current) return null;

    const restored: StoredExperiment = {
      ...current,
      model: {
        ...versionData.model,
        version: current.model.version + 1,
        updatedAt: Date.now(),
      },
    };

    await this.saveVersion(current.model);
    await db.put('experiments', restored);
    return restored;
  }

  // Comparison methods
  async saveComparison(comparison: ExperimentComparison): Promise<void> {
    const db = await this.ensureDB();
    await db.put('comparisons', comparison);
  }

  async loadComparison(id: string): Promise<ExperimentComparison | null> {
    const db = await this.ensureDB();
    return (await db.get('comparisons', id)) ?? null;
  }

  async listComparisons(): Promise<ExperimentComparison[]> {
    const db = await this.ensureDB();
    return db.getAll('comparisons');
  }

  async deleteComparison(id: string): Promise<void> {
    const db = await this.ensureDB();
    await db.delete('comparisons', id);
  }

  // Metadata methods
  async setMetadata(key: string, value: unknown): Promise<void> {
    const db = await this.ensureDB();
    await db.put('metadata', { key, value, updatedAt: Date.now() });
  }

  async getMetadata<T>(key: string): Promise<T | null> {
    const db = await this.ensureDB();
    const result = await db.get('metadata', key);
    return (result?.value as T) || null;
  }

  async clearAll(): Promise<void> {
    const db = await this.ensureDB();
    const tx = db.transaction(['experiments', 'versions', 'comparisons', 'metadata'], 'readwrite');
    await Promise.all([
      tx.objectStore('experiments').clear(),
      tx.objectStore('versions').clear(),
      tx.objectStore('comparisons').clear(),
      tx.objectStore('metadata').clear(),
    ]);
    await tx.done;
  }

  // Export/Import
  async exportAll(): Promise<{
    experiments: StoredExperiment[];
    comparisons: ExperimentComparison[];
    versions: Array<{
      experimentId: string;
      version: number;
      model: ExperimentModel;
      timestamp: number;
      changeDescription?: string;
    }>;
    exportedAt: number;
  }> {
    const db = await this.ensureDB();
    const [experiments, comparisons, versions] = await Promise.all([
      db.getAll('experiments'),
      db.getAll('comparisons'),
      db.getAll('versions'),
    ]);

    return {
      experiments,
      comparisons,
      versions,
      exportedAt: Date.now(),
    };
  }

  async importAll(data: {
    experiments: StoredExperiment[];
    comparisons: ExperimentComparison[];
    versions: Array<{
      experimentId: string;
      version: number;
      model: ExperimentModel;
      timestamp: number;
      changeDescription?: string;
    }>;
  }, options: { overwrite?: boolean; prefix?: string } = {}): Promise<{ imported: number; skipped: number; errors: string[] }> {
    const db = await this.ensureDB();
    const { overwrite = false, prefix = '' } = options;
    let imported = 0;
    let skipped = 0;
    const errors: string[] = [];

    const tx = db.transaction(['experiments', 'versions', 'comparisons'], 'readwrite');

    // Import experiments
    for (const exp of data.experiments) {
      try {
        const newId = prefix ? `${prefix}-${exp.id}` : exp.id;
        const existing = await tx.objectStore('experiments').get(newId);

        if (existing && !overwrite) {
          skipped++;
          continue;
        }

        const toImport: StoredExperiment = {
          ...exp,
          id: newId,
          model: {
            ...exp.model,
            id: newId,
          },
        };

        await tx.objectStore('experiments').put(toImport);
        imported++;
      } catch (e) {
        errors.push(`Failed to import experiment ${exp.id}: ${e}`);
      }
    }

    // Import versions
    for (const ver of data.versions) {
      try {
        const newExperimentId = prefix ? `${prefix}-${ver.experimentId}` : ver.experimentId;
        await tx.objectStore('versions').put({
          ...ver,
          experimentId: newExperimentId,
        });
      } catch (e) {
        errors.push(`Failed to import version ${ver.experimentId}@${ver.version}: ${e}`);
      }
    }

    // Import comparisons
    for (const comp of data.comparisons) {
      try {
        const newExperimentIds = comp.experimentIds.map((id) => (prefix ? `${prefix}-${id}` : id));
        await tx.objectStore('comparisons').put({
          ...comp,
          experimentIds: newExperimentIds,
        });
        imported++;
      } catch (e) {
        errors.push(`Failed to import comparison ${(comp as { id?: string }).id ?? comp.experimentIds.join(',')}: ${e}`);
      }
    }

    await tx.done;
    return { imported, skipped, errors };
  }
}

// Singleton instance
export const experimentDB = new ExperimentDB();

// Convenience functions
export async function saveExperiment(experiment: StoredExperiment): Promise<string> {
  return experimentDB.saveExperiment(experiment);
}

export async function loadExperiment(id: string): Promise<StoredExperiment | null> {
  return experimentDB.loadExperiment(id);
}

export async function listExperiments(filter?: Parameters<ExperimentDB['listExperiments']>[0]): Promise<StoredExperiment[]> {
  return experimentDB.listExperiments(filter);
}

export async function deleteExperiment(id: string): Promise<void> {
  return experimentDB.deleteExperiment(id);
}

export async function updateExperiment(id: string, patch: Partial<StoredExperiment>): Promise<void> {
  return experimentDB.updateExperiment(id, patch);
}

export async function duplicateExperiment(id: string, newName: string): Promise<string> {
  return experimentDB.duplicateExperiment(id, newName);
}

export async function searchExperiments(query: string): Promise<StoredExperiment[]> {
  return experimentDB.searchExperiments(query);
}