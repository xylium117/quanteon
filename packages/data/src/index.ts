/**
 * @quanteon/data - Data Ingestion & Market Data Fabric (Phase 3)
 */

export * from "./types";

export {
  RawNormalizers,
  InMemoryDataSource,
  MarketDataUnifier,
} from "./unification";
export type {
  DataQuery,
  DataSourceAdapter,
  SymbolMap,
} from "./unification";

export {
  MicrostructureCleaner,
  DEFAULT_TICK_CLEANING_CONFIG,
  DEFAULT_QUOTE_CLEANING_CONFIG,
} from "./cleaning";
export type {
  TickCleaningConfig,
  QuoteCleaningConfig,
} from "./cleaning";

export {
  AlternativeDataFusion,
  DEFAULT_FUSION_CONFIG,
} from "./altData";
export type { FusedBar, FusionConfig } from "./altData";

export {
  SeededPRNG,
  SyntheticDataGenerator,
} from "./synthetic";
export type {
  SyntheticBarParams,
  HestonSyntheticParams,
  MertonJumpParams,
  HawkesTickParams,
} from "./synthetic";

export {
  BuiltinFeatures,
  FeatureStore,
} from "./featureStore";
export type {
  FeatureDefinition,
  FeatureRecord,
} from "./featureStore";

export {
  loadDotEnv,
  resolveProviderApiKey,
  RateLimiter,
  YahooFinanceProvider,
  BinanceProvider,
  CoinbaseProvider,
  AlphaVantageProvider,
  PolygonProvider,
  TwelveDataProvider,
  MockProvider,
  ProviderFactory,
} from "./providers";
export type {
  ProviderType,
  ProviderConfig,
  FetchLike,
} from "./providers";

export {
  MemoryStorage,
  ParquetStorage,
  DuckDBStorage,
  StorageFactory,
} from "./storage";
export type {
  StorageType,
  StorageQuery,
  StorageStats,
  StorageConfig,
  TimeSeriesStorage,
} from "./storage";

export const VERSION = "0.1.0";
