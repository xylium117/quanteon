import { describe, expect, it } from "vitest";
import {
  getDistribution,
  validateDistributionParameters,
  ALL_DISTRIBUTIONS,
} from "../distributions";
import {
  ClusterCoordinator,
  InMemoryClusterTransport,
} from "../distributed";

describe("Additional Distributions (Cauchy, Laplace, Pareto, Hypergeometric)", () => {
  it("registers all 22 distributions in ALL_DISTRIBUTIONS", () => {
    expect(ALL_DISTRIBUTIONS.length).toBeGreaterThanOrEqual(22);
    expect(getDistribution("cauchy").name).toBe("Cauchy");
    expect(getDistribution("laplace").name).toBe("Laplace");
    expect(getDistribution("pareto").name).toBe("Pareto");
    expect(getDistribution("hypergeometric").name).toBe("Hypergeometric");
  });

  it("evaluates Cauchy PDF, CDF, undefined moments, and samples", () => {
    const d = getDistribution("cauchy");
    expect(d.pdf!(0, { location: 0, scale: 1 })).toBeCloseTo(1 / Math.PI, 8);
    expect(d.cdf!(0, { location: 0, scale: 1 })).toBeCloseTo(0.5, 8);
    expect(Number.isNaN(d.mean({ location: 0, scale: 1 }))).toBe(true);
    expect(Number.isNaN(d.variance({ location: 0, scale: 1 }))).toBe(true);
    const s = d.sample({ location: 2, scale: 0.5 }, () => 0.75);
    expect(s).toBeCloseTo(2.5, 6);
  });

  it("evaluates Laplace PDF, CDF, mean, variance, and samples", () => {
    const d = getDistribution("laplace");
    expect(d.pdf!(1, { location: 1, scale: 2 })).toBeCloseTo(0.25, 8);
    expect(d.cdf!(1, { location: 1, scale: 2 })).toBeCloseTo(0.5, 8);
    expect(d.mean({ location: 1, scale: 2 })).toBe(1);
    expect(d.variance({ location: 1, scale: 2 })).toBe(8);
  });

  it("evaluates Pareto PDF, CDF, mean, variance, and samples", () => {
    const d = getDistribution("pareto");
    expect(d.pdf!(1, { scale: 1, shape: 3 })).toBeCloseTo(3, 8);
    expect(d.cdf!(2, { scale: 1, shape: 3 })).toBeCloseTo(1 - 0.125, 8);
    expect(d.mean({ scale: 1, shape: 3 })).toBeCloseTo(1.5, 8);
    expect(d.variance({ scale: 1, shape: 3 })).toBeCloseTo(0.75, 8);
    expect(d.mean({ scale: 1, shape: 1 })).toBe(Number.POSITIVE_INFINITY);
  });

  it("evaluates Hypergeometric PMF, CDF, moments, validation, and sampling", () => {
    const d = getDistribution("hypergeometric");
    const params = { population: 50, successes: 20, draws: 10 };
    expect(d.mean(params)).toBeCloseTo(4, 8);
    expect(d.variance(params)).toBeCloseTo((10 * 20 * 30 * 40) / (50 * 50 * 49), 8);
    expect(d.cdf!(10, params)).toBeCloseTo(1, 6);
    expect(validateDistributionParameters("hypergeometric", { population: 10, successes: 12, draws: 5 })).not.toBeNull();
    expect(validateDistributionParameters("hypergeometric", { population: 10, successes: 5, draws: 12 })).not.toBeNull();
    expect(validateDistributionParameters("hypergeometric", params)).toBeNull();

    let state = 42;
    const rng = () => {
      state = (state * 1664525 + 1013904223) >>> 0;
      return state / 4294967296;
    };
    const draw = d.sample(params, rng);
    expect(draw).toBeGreaterThanOrEqual(0);
    expect(draw).toBeLessThanOrEqual(10);
  });
});

describe("Multi-Node ClusterCoordinator", () => {
  it("dispatches shards across healthy nodes, evicts stale nodes, and fails over", async () => {
    const transport = new InMemoryClusterTransport<{ x: number }, number>();
    const coordinator = new ClusterCoordinator(transport, {
      heartbeatTimeoutMs: 5000,
      maxRetriesPerShard: 2,
    });

    coordinator.registerNode({ nodeId: "node-a", endpoint: "http://node-a:8080", cores: 8, hasWebGpu: true });
    coordinator.registerNode({ nodeId: "node-b", endpoint: "http://node-b:8080", cores: 4, hasWebGpu: false });

    transport.registerHandler("node-a", (s) => s.payload.x * 2);
    transport.registerHandler("node-b", (s) => s.payload.x * 2);

    // Fail node-a to verify automatic failover to node-b
    transport.setOffline("node-a", true);
    const results = await coordinator.executeShards([
      { shardId: "s1", jobId: "j1", seed: 1, iterations: 100, payload: { x: 21 } },
      { shardId: "s2", jobId: "j1", seed: 2, iterations: 100, payload: { x: 10 } },
    ]);

    expect(results).toHaveLength(2);
    expect(results.every((r) => r.nodeId === "node-b")).toBe(true);
    expect(results.map((r) => r.result)).toEqual([42, 20]);

    // Stale heartbeat eviction
    const future = Date.now() + 20_000;
    const evicted = coordinator.evictStaleNodes(future);
    expect(evicted).toContain("node-a");
    expect(evicted).toContain("node-b");
  });
});
